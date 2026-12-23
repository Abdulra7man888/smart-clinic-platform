//! Atomic GiST-Guarded Appointment Booking Service (Checkout, Assisted, Follow-Up, Waitlist Backfill)
//! (`SCR-013`, `SCR-036`, `SCR-045`, `SCR-047`).

use crate::{
    middleware::guards::{require_mandatory_consents, require_roles},
    services::{checkout_payments::require_idempotency_key, discovery},
    state::AppState,
};
use chrono::{DateTime, Duration, Utc};
use clinic_domain::scheduling::{
    fsm::{BookingChannel, VisitType},
    models::{
        AppointmentCheckoutRequest, AppointmentCheckoutResponse, AppointmentView,
        AssistedBookingRequest, FollowUpBookingRequest,
    },
    slot_engine::resolve_slot_durations_for_booking,
};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
    outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::{
        appointment_repo,
        checkout_repo::{self, CreateBookingParams},
        discovery_repo, payment_repo, slot_cache, waitlist_repo,
    },
};
use rust_decimal::Decimal;
use serde_json::json;
use uuid::Uuid;

pub async fn checkout_appointment(
    state: &AppState,
    ctx: &RequestContext,
    req: AppointmentCheckoutRequest,
) -> Result<AppointmentCheckoutResponse, DomainError> {
    require_roles(ctx, &[ActorRole::Patient])?;
    req.validate()?;
    let patient_id = ctx.patient_id.ok_or_else(|| {
        DomainError::Validation("Active patient profile required for booking".to_string())
    })?;
    book_appointment_internal(
        state,
        ctx,
        patient_id,
        BookingChannel::PatientPortal,
        req,
        None,
    )
    .await
}

pub async fn assisted_book_appointment(
    state: &AppState,
    ctx: &RequestContext,
    req: AssistedBookingRequest,
) -> Result<AppointmentCheckoutResponse, DomainError> {
    require_roles(ctx, &[ActorRole::Receptionist, ActorRole::Admin])?;
    req.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    if req.clinic_id != clinic_id && !ctx.is_platform_admin {
        return Err(DomainError::RebacForbidden {
            detail: "Assisted booking must target your active clinic".to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }
    book_appointment_internal(
        state,
        ctx,
        req.patient_id,
        req.booking_channel,
        req.as_checkout_request(),
        None,
    )
    .await
}

pub(crate) async fn book_appointment_internal(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
    booking_channel: BookingChannel,
    req: AppointmentCheckoutRequest,
    waitlist_entry_id: Option<Uuid>,
) -> Result<AppointmentCheckoutResponse, DomainError> {
    let user_id = ctx.require_user_id()?;
    let idempotency_key = require_idempotency_key(ctx)?;

    // Pre-resolve timezone, slot duration/buffer, pricing, and promo outside the write transaction.
    let mut ro_tx = state.db.begin_public_read_only_tx().await?;
    let (branch_clinic_id, branch_tz) =
        discovery_repo::get_active_branch_timezone(&mut ro_tx, req.branch_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Active branch not found".to_string()))?;
    if branch_clinic_id != req.clinic_id {
        let _ = ro_tx.rollback().await;
        return Err(DomainError::validation_field(
            "branch_id",
            "BRANCH_CLINIC_MISMATCH",
            "branch_id does not belong to the specified clinic_id",
        ));
    }

    let (scheduled_end_at, buffer_end_at) = resolve_booking_window(
        &mut ro_tx,
        req.doctor_id,
        req.branch_id,
        &branch_tz,
        req.scheduled_start_at,
        req.visit_type,
    )
    .await?;

    let (_, fallback_currency) =
        appointment_repo::resolve_clinic_policy(&mut ro_tx, req.clinic_id).await?;
    let pricing = checkout_repo::resolve_consultation_pricing(
        &mut ro_tx,
        req.clinic_id,
        req.branch_id,
        req.department_id,
        req.doctor_id,
        req.visit_type,
        &fallback_currency,
    )
    .await?;

    let (promo_code_id, discount_amount) = resolve_optional_promo(
        &mut ro_tx,
        req.clinic_id,
        req.promo_code.as_deref(),
        pricing.unit_price,
    )
    .await?;
    let _ = ro_tx.rollback().await;

    let mut tx = state.db.begin_tx(ctx).await?;
    if ctx.role == Some(ActorRole::Patient) {
        require_mandatory_consents(&mut tx, ctx).await?;
    }
    if let Some((appointment, invoice)) =
        checkout_repo::find_checkout_by_idempotency_key(&mut tx, &idempotency_key).await?
    {
        let _ = tx.rollback().await;
        return Ok(AppointmentCheckoutResponse {
            appointment,
            invoice,
        });
    }

    let is_vat_exempt = checkout_repo::get_patient_vat_exempt(&mut tx, patient_id).await?;
    let params = CreateBookingParams {
        clinic_id: req.clinic_id,
        branch_id: req.branch_id,
        department_id: req.department_id,
        patient_id,
        doctor_id: req.doctor_id,
        room_id: req.room_id,
        parent_appointment_id: req.parent_appointment_id,
        booked_by_user_id: user_id,
        visit_type: req.visit_type,
        booking_channel,
        scheduled_start_at: req.scheduled_start_at,
        scheduled_end_at,
        buffer_end_at,
        patient_notes: req.patient_notes,
        idempotency_key,
        pricing,
        is_vat_exempt,
        promo_code_id,
        discount_amount,
    };

    let (appointment, invoice) =
        match checkout_repo::create_appointment_and_invoice(&mut tx, &params).await {
            Ok(pair) => pair,
            Err(err) => {
                let _ = tx.rollback().await;
                return Err(enrich_slot_conflict(
                    state,
                    err,
                    req.doctor_id,
                    req.branch_id,
                    req.visit_type,
                    req.scheduled_start_at,
                )
                .await);
            }
        };

    if let Some(wl_id) = waitlist_entry_id {
        waitlist_repo::mark_waitlist_booked(&mut tx, wl_id, appointment.id).await?;
    }

    let zatca_payload = OutboxPayloadEnvelope::v1(
        Some(ctx.request_id),
        json!({ "invoice_id": invoice.id, "clinic_id": invoice.clinic_id }),
    );
    enqueue_outbox(
        &mut tx,
        &NewOutboxEvent {
            clinic_id: Some(invoice.clinic_id),
            topic: topics::BILLING_INVOICE_ISSUED.to_string(),
            payload: serde_json::to_value(zatca_payload)
                .map_err(|e| DomainError::Internal(e.to_string()))?,
            idempotency_key: Some(format!("zatca:invoice:{}", invoice.id)),
        },
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "InvoiceIssued",
        "Info",
        "Appointment",
        Some(appointment.id),
        Some(patient_id),
        "Success",
        json!({
            "appointment_number": appointment.appointment_number,
            "invoice_number": invoice.invoice_number,
            "booking_channel": booking_channel.as_pg_str(),
        }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    slot_cache::invalidate_doctor_slots_cache(state.cache.as_ref(), req.doctor_id).await;

    Ok(AppointmentCheckoutResponse {
        appointment,
        invoice,
    })
}

pub async fn create_follow_up_appointment(
    state: &AppState,
    ctx: &RequestContext,
    req: FollowUpBookingRequest,
) -> Result<AppointmentView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    req.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| DomainError::RebacForbidden {
        detail: "Doctor profile required".to_string(),
        break_glass_eligible: false,
        target_patient_id: None,
    })?;
    let user_id = ctx.require_user_id()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let parent = appointment_repo::get_appointment_raw(&mut tx, req.parent_appointment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Parent appointment not found".to_string()))?;

    if parent.clinic_id != clinic_id || parent.doctor_id != doctor_id {
        let _ = tx.rollback().await;
        return Err(DomainError::RebacForbidden {
            detail: "Follow-up can only be scheduled from your own clinic appointment".to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }

    let (_, branch_tz) = discovery_repo::get_active_branch_timezone(&mut tx, req.branch_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Active branch not found".to_string()))?;
    let (end_at, buf_end) = resolve_booking_window(
        &mut tx,
        doctor_id,
        req.branch_id,
        &branch_tz,
        req.scheduled_start_at,
        req.visit_type,
    )
    .await?;

    let appt = match appointment_repo::create_follow_up_appointment(
        &mut tx,
        clinic_id,
        req.branch_id,
        parent.department_id,
        parent.patient_id,
        doctor_id,
        req.room_id,
        parent.id,
        user_id,
        req.visit_type,
        req.scheduled_start_at,
        end_at,
        buf_end,
    )
    .await
    {
        Ok(a) => a,
        Err(err) => {
            let _ = tx.rollback().await;
            return Err(enrich_slot_conflict(
                state,
                err,
                doctor_id,
                req.branch_id,
                req.visit_type,
                req.scheduled_start_at,
            )
            .await);
        }
    };

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    slot_cache::invalidate_doctor_slots_cache(state.cache.as_ref(), doctor_id).await;
    Ok(appt)
}

/// Shared DRY helper mapping PostgreSQL `23P01` GiST conflicts into OpenAPI `SlotConflictProblem`
/// with up to 5 alternative bookable slots and waitlist eligibility.
pub(crate) async fn enrich_slot_conflict(
    state: &AppState,
    err: DomainError,
    doctor_id: Uuid,
    branch_id: Uuid,
    visit_type: VisitType,
    around: DateTime<Utc>,
) -> DomainError {
    match err {
        DomainError::SlotConflict(detail) => {
            let conflict_type = if detail.contains("room") {
                "ROOM_SLOT"
            } else {
                "DOCTOR_SLOT"
            };
            let suggested_slots =
                discovery::compute_suggested_slots(state, doctor_id, branch_id, visit_type, around)
                    .await;
            DomainError::SlotConflictDetailed {
                detail,
                conflict_type: conflict_type.to_string(),
                suggested_slots,
                waitlist_eligible: true,
            }
        }
        other => other,
    }
}

async fn resolve_booking_window(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    doctor_id: Uuid,
    branch_id: Uuid,
    branch_tz: &str,
    scheduled_start_at: DateTime<Utc>,
    visit_type: VisitType,
) -> Result<(DateTime<Utc>, DateTime<Utc>), DomainError> {
    let day = scheduled_start_at.date_naive();
    let (templates, _) = discovery_repo::load_doctor_templates_and_overrides(
        tx,
        doctor_id,
        branch_id,
        day - Duration::days(1),
        day + Duration::days(1),
    )
    .await?;
    let (slot_mins, buf_mins) = resolve_slot_durations_for_booking(
        &templates,
        branch_id,
        branch_tz,
        scheduled_start_at,
        visit_type,
    );
    let end_at = scheduled_start_at + Duration::minutes(i64::from(slot_mins));
    let buffer_end_at = end_at + Duration::minutes(i64::from(buf_mins));
    Ok((end_at, buffer_end_at))
}

async fn resolve_optional_promo(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    clinic_id: Uuid,
    raw_code: Option<&str>,
    unit_price: Decimal,
) -> Result<(Option<Uuid>, Decimal), DomainError> {
    let Some(code) = raw_code.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok((None, Decimal::ZERO));
    };
    let subtotal_f64 = unit_price.to_string().parse::<f64>().unwrap_or(0.0);
    let promo = checkout_repo::lookup_promo_code(tx, clinic_id, code, subtotal_f64).await?;
    if !promo.valid {
        return Err(DomainError::validation_field(
            "promo_code",
            "INVALID_PROMO_CODE",
            promo
                .reason
                .unwrap_or_else(|| "Promo code is not valid".to_string()),
        ));
    }
    Ok((
        promo.promo_code_id,
        payment_repo::f64_to_decimal_2dp(promo.discount_amount)?,
    ))
}
