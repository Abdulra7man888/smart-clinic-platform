//! Virtual Waiting Room Queue, Nurse Readiness & Atomic Patient Admission Service
//! (`SCR-016`, `SCR-030`, `SCR-041`, `SCR-042`).

use crate::{middleware::guards::require_roles, services::realtime_events, state::AppState};
use chrono::Utc;
use clinic_domain::consultations_media::waiting_room::{
    rank_waiting_room_queue, UpdateWaitingRoomStatusRequest, WaitingRoomQueueItemView,
    WaitingRoomStatus, WaitingRoomViewKind,
};
use clinic_domain::scheduling::{fsm::AppointmentStatus, models::WaitingRoomEntryView};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
    outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::{appointment_repo, slot_cache, triage_repo, waiting_room_repo},
};
use serde_json::json;
use std::str::FromStr;
use uuid::Uuid;

/// `GET /waiting-room` — Unified role-aware Waiting Room feed (`doctor_queue` or `nurse_board`).
pub async fn list_waiting_room(
    state: &AppState,
    ctx: &RequestContext,
    view: Option<WaitingRoomViewKind>,
    branch_id: Option<Uuid>,
) -> Result<Vec<WaitingRoomQueueItemView>, DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Doctor,
            ActorRole::Nurse,
            ActorRole::Receptionist,
            ActorRole::Admin,
        ],
    )?;
    let clinic_id = ctx.require_clinic_id()?;

    let effective_view = view.unwrap_or(match role {
        ActorRole::Doctor => WaitingRoomViewKind::DoctorQueue,
        _ => WaitingRoomViewKind::NurseBoard,
    });

    let doctor_scope = if role == ActorRole::Doctor && !ctx.is_platform_admin {
        Some(ctx.doctor_id.ok_or_else(|| DomainError::RebacForbidden {
            detail: "Doctor profile required to view doctor waiting room queue".to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        })?)
    } else {
        None
    };

    let mut tx = state.db.begin_tx(ctx).await?;
    let entries =
        waiting_room_repo::list_active_entries(&mut tx, clinic_id, doctor_scope, branch_id).await?;
    let mut items = waiting_room_repo::hydrate_queue_items(&mut tx, entries).await?;
    let _ = tx.rollback().await;

    rank_waiting_room_queue(&mut items, effective_view);
    Ok(items)
}

/// `GET /appointments/{id}/waiting-room` — Patient/clinician view of a single waiting room entry.
pub async fn get_patient_waiting_room_state(
    state: &AppState,
    ctx: &RequestContext,
    appointment_id: Uuid,
) -> Result<WaitingRoomEntryView, DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Doctor,
            ActorRole::Nurse,
            ActorRole::Receptionist,
            ActorRole::Admin,
        ],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let entry = waiting_room_repo::get_entry_by_appointment(&mut tx, appointment_id)
        .await?
        .ok_or_else(|| {
            DomainError::NotFound("Waiting room entry not found for this appointment".to_string())
        })?;
    let _ = tx.rollback().await;

    ensure_entry_access(ctx, role, &entry)?;
    Ok(entry)
}

/// `POST /appointments/{id}/waiting-room/leave` — Patient leaves waiting room queue
/// (`Appointment: CheckedIn -> Cancelled`, `WaitingRoomEntry -> LeftQueue`).
pub async fn leave_waiting_room(
    state: &AppState,
    ctx: &RequestContext,
    appointment_id: Uuid,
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
    let user_id = ctx.require_user_id()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    // Canonical lock order: appointments -> waiting_room_entries
    let appt = appointment_repo::lock_appointment_for_update(&mut tx, appointment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Appointment not found".to_string()))?;

    let entry = waiting_room_repo::lock_entry_by_appointment_for_update(&mut tx, appointment_id)
        .await?
        .ok_or_else(|| {
            DomainError::NotFound("Waiting room entry not found for this appointment".to_string())
        })?;
    ensure_entry_access(ctx, role, &entry)?;

    let current_wr = WaitingRoomStatus::from_str(&entry.status)?;
    current_wr.transition_to(WaitingRoomStatus::LeftQueue)?;
    appt.status.transition_to(AppointmentStatus::Cancelled)?;

    let previous_status = entry.status.clone();
    appointment_repo::cancel_appointment_row(
        &mut tx,
        appt.id,
        user_id,
        "Patient left virtual waiting room queue",
        false,
    )
    .await?;

    let updated = waiting_room_repo::update_entry_status(
        &mut tx,
        entry.id,
        WaitingRoomStatus::LeftQueue,
        None,
        false,
    )
    .await?;
    let remaining =
        waiting_room_repo::recompute_doctor_queue_positions(&mut tx, appt.doctor_id).await?;

    if appt.scheduled_start_at > Utc::now() {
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
                "reason": "left_waiting_room",
            }),
        ))
        .map_err(|e| DomainError::Internal(e.to_string()))?;

        enqueue_outbox(
            &mut tx,
            &NewOutboxEvent {
                clinic_id: Some(appt.clinic_id),
                topic: topics::SCHEDULING_SLOT_RELEASED.to_string(),
                payload,
                idempotency_key: Some(format!("slot-released:{}:left-queue", appt.id)),
            },
        )
        .await?;
    }

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "WaitingRoomEntry",
        Some(updated.id),
        Some(updated.patient_id),
        "Success",
        json!({ "action": "leave_waiting_room", "appointment_id": appt.id }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    slot_cache::invalidate_doctor_slots_cache(state.cache.as_ref(), appt.doctor_id).await;
    let corr = Some(ctx.request_id);
    realtime_events::publish_entry_closed(
        &state.realtime,
        appt.id,
        "LeftQueue",
        Some("Patient left waiting room"),
        corr,
    )
    .await;
    realtime_events::publish_triage_board_card_updated(
        &state.realtime,
        &updated,
        &previous_status,
        false,
        corr,
    )
    .await;
    realtime_events::publish_doctor_queue_reordered(
        &state.realtime,
        appt.doctor_id,
        &remaining,
        corr,
    )
    .await;
    realtime_events::publish_appointment_room_updated(&state.realtime, &appt, "Cancelled", corr)
        .await;

    Ok(updated)
}

/// `PATCH /waiting-room/{entryId}/status` — Nurse updates Kanban column status (`SCR-041`).
pub async fn update_waiting_room_status(
    state: &AppState,
    ctx: &RequestContext,
    entry_id: Uuid,
    req: UpdateWaitingRoomStatusRequest,
) -> Result<WaitingRoomEntryView, DomainError> {
    let role = require_roles(
        ctx,
        &[ActorRole::Nurse, ActorRole::Doctor, ActorRole::Admin],
    )?;
    let user_id = ctx.require_user_id()?;

    if !req.status.allowed_via_nurse_patch() {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Only active Kanban statuses (Waiting, TriageInProgress, DeviceIssue, ReadyForDoctor) can be updated here; use the appointment admit, leave, or no-show endpoints for terminal states".to_string(),
            internal_detail: format!(
                "PATCH /waiting-room/{{entryId}}/status rejected terminal status {}",
                req.status.as_pg_str()
            ),
        });
    }

    let mut tx = state.db.begin_tx(ctx).await?;
    let existing = waiting_room_repo::lock_entry_by_id_for_update(&mut tx, entry_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Waiting room entry not found".to_string()))?;
    ensure_entry_access(ctx, role, &existing)?;

    let current_status = WaitingRoomStatus::from_str(&existing.status)?;
    current_status.transition_to(req.status)?;

    let set_ready = req.status == WaitingRoomStatus::ReadyForDoctor;
    let staff_id = if set_ready {
        triage_repo::resolve_staff_member_id(&mut tx, existing.clinic_id, user_id).await?
    } else {
        None
    };

    let updated = waiting_room_repo::update_entry_status(
        &mut tx,
        existing.id,
        req.status,
        staff_id,
        set_ready,
    )
    .await?;

    let remaining = if req.status.is_terminal() || set_ready {
        Some(
            waiting_room_repo::recompute_doctor_queue_positions(&mut tx, existing.doctor_id)
                .await?,
        )
    } else {
        None
    };

    let triage = triage_repo::get_triage_by_appointment(&mut tx, existing.appointment_id).await?;
    let urgent_flag = triage.as_ref().is_some_and(|t| t.urgent_flag);
    let summary_ready = triage
        .as_ref()
        .and_then(|t| t.ai_intake_summary.as_ref())
        .is_some();

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "WaitingRoomEntry",
        Some(updated.id),
        Some(updated.patient_id),
        "Success",
        json!({
            "action": "update_waiting_room_status",
            "previous_status": existing.status,
            "new_status": updated.status,
        }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    let corr = Some(ctx.request_id);
    realtime_events::publish_triage_board_card_updated(
        &state.realtime,
        &updated,
        &existing.status,
        urgent_flag,
        corr,
    )
    .await;
    realtime_events::publish_queue_updated(&state.realtime, &updated, corr).await;

    if matches!(
        req.status,
        WaitingRoomStatus::TriageInProgress
            | WaitingRoomStatus::DeviceIssue
            | WaitingRoomStatus::ReadyForDoctor
    ) {
        realtime_events::publish_triage_readiness_updated(
            &state.realtime,
            &updated,
            urgent_flag,
            summary_ready,
            corr,
        )
        .await;
    } else if req.status.is_terminal() {
        realtime_events::publish_entry_closed(
            &state.realtime,
            updated.appointment_id,
            req.status.as_pg_str(),
            None,
            corr,
        )
        .await;
    }

    if let Some(rem) = remaining {
        realtime_events::publish_doctor_queue_reordered(
            &state.realtime,
            existing.doctor_id,
            &rem,
            corr,
        )
        .await;
    }

    Ok(updated)
}

/// `POST /waiting-room/{entryId}/mark-ready` — Nurse marks patient `ReadyForDoctor` and notifies
/// Doctor, Patient, and Nurse Kanban board over `/ws/v1` (`SCR-042`).
pub async fn mark_waiting_room_triage_ready(
    state: &AppState,
    ctx: &RequestContext,
    entry_id: Uuid,
) -> Result<WaitingRoomEntryView, DomainError> {
    update_waiting_room_status(
        state,
        ctx,
        entry_id,
        UpdateWaitingRoomStatusRequest {
            status: WaitingRoomStatus::ReadyForDoctor,
        },
    )
    .await
}

fn ensure_entry_access(
    ctx: &RequestContext,
    role: ActorRole,
    entry: &WaitingRoomEntryView,
) -> Result<(), DomainError> {
    if ctx.is_platform_admin {
        return Ok(());
    }
    let allowed = match role {
        ActorRole::Patient => ctx.patient_id == Some(entry.patient_id),
        ActorRole::Doctor => {
            ctx.clinic_id == Some(entry.clinic_id) && ctx.doctor_id == Some(entry.doctor_id)
        }
        ActorRole::Nurse | ActorRole::Receptionist | ActorRole::Admin => {
            ctx.clinic_id == Some(entry.clinic_id)
        }
        ActorRole::BillingSpecialist | ActorRole::Guest => false,
    };
    if allowed {
        return Ok(());
    }
    Err(DomainError::RebacForbidden {
        detail: "You are not authorized to access this waiting room entry".to_string(),
        break_glass_eligible: false,
        target_patient_id: None,
    })
}
