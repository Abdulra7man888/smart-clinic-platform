//! Appointment Query & Lifecycle FSM Service (Reschedule, Cancel, Check-In, No-Show, Room Assign/Checkout)
//! (`SCR-014`, `SCR-044`, `SCR-046`).

use crate::{
    middleware::guards::require_roles,
    services::{booking::enrich_slot_conflict, realtime_events},
    state::AppState,
};
use chrono::{DateTime, Utc};
use clinic_domain::scheduling::{
    fsm::{AppointmentStatus, VisitType},
    models::{
        AppointmentCancellationResult, AppointmentView, AssignRoomRequest,
        CancelAppointmentRequest, CheckInRequest, MarkNoShowRequest, RescheduleAppointmentRequest,
        WaitingRoomEntryView,
    },
};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
    outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
    pagination::CursorPageMeta,
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::{admission_repo, appointment_repo, checkout_repo, slot_cache, triage_repo},
};
use serde_json::json;
use uuid::Uuid;

pub async fn list_appointments(
    state: &AppState,
    ctx: &RequestContext,
    status: Option<AppointmentStatus>,
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<AppointmentView>, CursorPageMeta), DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Doctor,
            ActorRole::Nurse,
            ActorRole::Receptionist,
            ActorRole::BillingSpecialist,
            ActorRole::Admin,
        ],
    )?;

    let (clinic_scope, patient_scope, doctor_scope) = match role {
        ActorRole::Patient => {
            let pid = ctx.patient_id.ok_or_else(|| {
                DomainError::Validation("Active patient profile required".to_string())
            })?;
            (None, Some(pid), None)
        }
        ActorRole::Doctor => (Some(ctx.require_clinic_id()?), None, ctx.doctor_id),
        _ => (Some(ctx.require_clinic_id()?), None, None),
    };

    let mut tx = state.db.begin_tx(ctx).await?;
    let res = appointment_repo::list_appointments(
        &mut tx,
        clinic_scope,
        patient_scope,
        doctor_scope,
        status,
        from,
        to,
        cursor,
        limit,
    )
    .await?;
    let _ = tx.rollback().await;
    Ok(res)
}

pub async fn get_appointment(
    state: &AppState,
    ctx: &RequestContext,
    appointment_id: Uuid,
) -> Result<AppointmentView, DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Doctor,
            ActorRole::Nurse,
            ActorRole::Receptionist,
            ActorRole::BillingSpecialist,
            ActorRole::Admin,
        ],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let mut appt = appointment_repo::get_appointment_raw(&mut tx, appointment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Appointment not found".to_string()))?;
    ensure_appointment_access(ctx, role, &appt)?;

    let (policy, currency) =
        appointment_repo::resolve_clinic_policy(&mut tx, appt.clinic_id).await?;
    let paid_amount = checkout_repo::get_appointment_paid_amount(&mut tx, appt.id).await?;
    let _ = tx.rollback().await;

    appt.cancellation_policy_preview = Some(policy.evaluate_cancellation(
        appt.scheduled_start_at,
        Utc::now(),
        paid_amount,
        currency,
    ));
    Ok(appt)
}

pub async fn reschedule_appointment(
    state: &AppState,
    ctx: &RequestContext,
    appointment_id: Uuid,
    req: RescheduleAppointmentRequest,
) -> Result<AppointmentView, DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Doctor,
            ActorRole::Receptionist,
            ActorRole::Admin,
        ],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let existing = appointment_repo::lock_appointment_for_update(&mut tx, appointment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Appointment not found".to_string()))?;
    ensure_appointment_access(ctx, role, &existing)?;

    if !existing.status.can_reschedule() {
        let _ = tx.rollback().await;
        return Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Cannot reschedule an appointment in {} status",
                existing.status.as_pg_str()
            ),
            internal_detail: "reschedule invalid status".to_string(),
        });
    }
    if existing.visit_type != VisitType::InPerson && req.new_room_id.is_some() {
        let _ = tx.rollback().await;
        return Err(DomainError::validation_field(
            "new_room_id",
            "VIRTUAL_NO_ROOM",
            "Physical room cannot be assigned to a virtual appointment",
        ));
    }

    let slot_dur = existing.scheduled_end_at - existing.scheduled_start_at;
    let buf_dur = existing.buffer_end_at - existing.scheduled_end_at;
    let new_end = req.new_scheduled_start_at + slot_dur;
    let new_buf_end = new_end + buf_dur;

    let updated = match appointment_repo::reschedule_appointment(
        &mut tx,
        appointment_id,
        req.new_scheduled_start_at,
        new_end,
        new_buf_end,
        req.new_room_id,
    )
    .await
    {
        Ok(a) => a,
        Err(err) => {
            let _ = tx.rollback().await;
            return Err(enrich_slot_conflict(
                state,
                err,
                existing.doctor_id,
                existing.branch_id,
                existing.visit_type,
                req.new_scheduled_start_at,
            )
            .await);
        }
    };

    if existing.scheduled_start_at > Utc::now() {
        enqueue_slot_released_event(&mut tx, ctx, &existing, "rescheduled").await?;
    }

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    slot_cache::invalidate_doctor_slots_cache(state.cache.as_ref(), updated.doctor_id).await;
    Ok(updated)
}

pub async fn cancel_appointment(
    state: &AppState,
    ctx: &RequestContext,
    appointment_id: Uuid,
    req: CancelAppointmentRequest,
) -> Result<AppointmentCancellationResult, DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Doctor,
            ActorRole::Receptionist,
            ActorRole::Admin,
        ],
    )?;
    req.validate()?;
    let user_id = ctx.require_user_id()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let existing = appointment_repo::lock_appointment_for_update(&mut tx, appointment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Appointment not found".to_string()))?;
    ensure_appointment_access(ctx, role, &existing)?;
    existing
        .status
        .transition_to(AppointmentStatus::Cancelled)?;

    let (policy, currency) =
        appointment_repo::resolve_clinic_policy(&mut tx, existing.clinic_id).await?;
    let paid_amount = checkout_repo::get_appointment_paid_amount(&mut tx, existing.id).await?;
    let preview = policy.evaluate_cancellation(
        existing.scheduled_start_at,
        Utc::now(),
        paid_amount,
        currency,
    );
    let is_late = !preview.is_free_cancellation;

    let mut cancelled = appointment_repo::cancel_appointment_row(
        &mut tx,
        existing.id,
        user_id,
        req.cancellation_reason.trim(),
        is_late,
    )
    .await?;
    cancelled.cancellation_policy_preview = Some(preview.clone());

    if existing.scheduled_start_at > Utc::now() {
        enqueue_slot_released_event(&mut tx, ctx, &existing, "cancelled").await?;
    }

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "Appointment",
        Some(existing.id),
        Some(existing.patient_id),
        "Success",
        json!({
            "action": "cancel_appointment",
            "is_late_cancellation": is_late,
            "late_fee_amount": preview.estimated_late_fee,
            "refund_amount": preview.estimated_refund,
        }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    slot_cache::invalidate_doctor_slots_cache(state.cache.as_ref(), existing.doctor_id).await;

    let corr = Some(ctx.request_id);
    if existing.status == AppointmentStatus::CheckedIn {
        realtime_events::publish_entry_closed(
            &state.realtime,
            existing.id,
            "Cancelled",
            Some(req.cancellation_reason.trim()),
            corr,
        )
        .await;
    }
    realtime_events::publish_appointment_room_updated(
        &state.realtime,
        &cancelled,
        "Cancelled",
        corr,
    )
    .await;

    Ok(AppointmentCancellationResult {
        appointment: cancelled,
        is_late_cancellation: is_late,
        late_fee_amount: preview.estimated_late_fee,
        refund_amount: preview.estimated_refund,
    })
}

pub async fn check_in_appointment(
    state: &AppState,
    ctx: &RequestContext,
    appointment_id: Uuid,
    req: CheckInRequest,
) -> Result<WaitingRoomEntryView, DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Receptionist,
            ActorRole::Nurse,
            ActorRole::Admin,
        ],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let existing = appointment_repo::lock_appointment_for_update(&mut tx, appointment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Appointment not found".to_string()))?;
    ensure_appointment_access(ctx, role, &existing)?;

    let entry = appointment_repo::check_in_appointment(
        &mut tx,
        &existing,
        req.device_check_passed,
        &req.device_check_details,
    )
    .await?;
    let triage = triage_repo::get_triage_by_appointment(&mut tx, existing.id).await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    let corr = Some(ctx.request_id);
    realtime_events::on_appointment_checked_in(
        &state.realtime,
        &existing,
        &entry,
        triage.as_ref().map(|t| t.symptom_severity.as_pg_str()),
        triage.as_ref().is_some_and(|t| t.urgent_flag),
        corr,
    )
    .await;
    Ok(entry)
}

pub async fn mark_appointment_no_show(
    state: &AppState,
    ctx: &RequestContext,
    appointment_id: Uuid,
    req: MarkNoShowRequest,
) -> Result<AppointmentView, DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Doctor,
            ActorRole::Receptionist,
            ActorRole::Nurse,
            ActorRole::Admin,
        ],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let existing = appointment_repo::lock_appointment_for_update(&mut tx, appointment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Appointment not found".to_string()))?;
    ensure_appointment_access(ctx, role, &existing)?;

    let updated = appointment_repo::mark_appointment_no_show(&mut tx, &existing).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "Appointment",
        Some(existing.id),
        Some(existing.patient_id),
        "Success",
        json!({ "action": "mark_no_show", "notes": req.notes }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    slot_cache::invalidate_doctor_slots_cache(state.cache.as_ref(), existing.doctor_id).await;
    let corr = Some(ctx.request_id);
    realtime_events::publish_entry_closed(
        &state.realtime,
        existing.id,
        "NoShow",
        req.notes.as_deref(),
        corr,
    )
    .await;
    realtime_events::publish_appointment_room_updated(&state.realtime, &updated, "NoShow", corr)
        .await;
    Ok(updated)
}

pub async fn assign_appointment_room(
    state: &AppState,
    ctx: &RequestContext,
    appointment_id: Uuid,
    req: AssignRoomRequest,
) -> Result<AppointmentView, DomainError> {
    let role = require_roles(
        ctx,
        &[ActorRole::Receptionist, ActorRole::Nurse, ActorRole::Admin],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let existing = appointment_repo::lock_appointment_for_update(&mut tx, appointment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Appointment not found".to_string()))?;
    ensure_appointment_access(ctx, role, &existing)?;

    let updated =
        match appointment_repo::assign_appointment_room(&mut tx, &existing, req.room_id).await {
            Ok(a) => a,
            Err(DomainError::SlotConflict(detail)) => {
                let _ = tx.rollback().await;
                return Err(DomainError::SlotConflictDetailed {
                    detail,
                    conflict_type: "ROOM_SLOT".to_string(),
                    suggested_slots: Vec::new(),
                    waitlist_eligible: false,
                });
            }
            Err(e) => {
                let _ = tx.rollback().await;
                return Err(e);
            }
        };

    let room_num = admission_repo::lookup_room_number(&mut tx, req.room_id).await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    realtime_events::on_room_transition(
        &state.realtime,
        &updated,
        Some(req.room_id),
        room_num.as_deref(),
        "RoomAssigned",
        "Occupied",
        Some(ctx.request_id),
    )
    .await;
    Ok(updated)
}

pub async fn checkout_appointment_room(
    state: &AppState,
    ctx: &RequestContext,
    appointment_id: Uuid,
) -> Result<AppointmentView, DomainError> {
    let role = require_roles(
        ctx,
        &[ActorRole::Receptionist, ActorRole::Nurse, ActorRole::Admin],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let existing = appointment_repo::lock_appointment_for_update(&mut tx, appointment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Appointment not found".to_string()))?;
    ensure_appointment_access(ctx, role, &existing)?;

    let updated = appointment_repo::checkout_appointment_room(&mut tx, &existing).await?;
    let room_num = match existing.room_id {
        Some(rid) => admission_repo::lookup_room_number(&mut tx, rid).await?,
        None => None,
    };
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    realtime_events::on_room_transition(
        &state.realtime,
        &updated,
        existing.room_id,
        room_num.as_deref(),
        "RoomCheckedOut",
        "Cleaning",
        Some(ctx.request_id),
    )
    .await;
    Ok(updated)
}

fn ensure_appointment_access(
    ctx: &RequestContext,
    role: ActorRole,
    appt: &AppointmentView,
) -> Result<(), DomainError> {
    if ctx.is_platform_admin {
        return Ok(());
    }
    let allowed = match role {
        ActorRole::Patient => ctx.patient_id == Some(appt.patient_id),
        ActorRole::Doctor => {
            ctx.clinic_id == Some(appt.clinic_id)
                && (ctx.doctor_id == Some(appt.doctor_id)
                    || ctx.break_glass_patient_id == Some(appt.patient_id))
        }
        ActorRole::Nurse => {
            ctx.clinic_id == Some(appt.clinic_id)
                || ctx.break_glass_patient_id == Some(appt.patient_id)
        }
        ActorRole::Receptionist | ActorRole::BillingSpecialist | ActorRole::Admin => {
            ctx.clinic_id == Some(appt.clinic_id)
        }
        ActorRole::Guest => false,
    };
    if allowed {
        return Ok(());
    }
    Err(DomainError::RebacForbidden {
        detail: "You are not authorized to access this appointment".to_string(),
        break_glass_eligible: false,
        target_patient_id: None,
    })
}

async fn enqueue_slot_released_event(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ctx: &RequestContext,
    appt: &AppointmentView,
    reason: &str,
) -> Result<(), DomainError> {
    let payload = serde_json::to_value(OutboxPayloadEnvelope::v1(
        Some(ctx.request_id),
        json!({
            "clinic_id": appt.clinic_id,
            "branch_id": appt.branch_id,
            "doctor_id": appt.doctor_id,
            "visit_type": appt.visit_type.as_pg_str(),
            "released_start_at": appt.scheduled_start_at.to_rfc3339(),
            "released_end_at": appt.scheduled_end_at.to_rfc3339(),
            "appointment_id": appt.id,
            "reason": reason,
        }),
    ))
    .map_err(|e| DomainError::Internal(e.to_string()))?;

    enqueue_outbox(
        tx,
        &NewOutboxEvent {
            clinic_id: Some(appt.clinic_id),
            topic: topics::SCHEDULING_SLOT_RELEASED.to_string(),
            payload,
            idempotency_key: Some(format!(
                "slot-released:{}:{}:{}",
                appt.id,
                reason,
                appt.scheduled_start_at.timestamp()
            )),
        },
    )
    .await
}
