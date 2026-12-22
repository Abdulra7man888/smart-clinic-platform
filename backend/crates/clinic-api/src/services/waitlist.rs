//! Waitlist Queue Service (`SCR-012`, `SCR-047`).

use crate::{
    middleware::guards::{require_mandatory_consents, require_roles},
    services::{booking, realtime_events},
    state::AppState,
};
use chrono::Utc;
use clinic_domain::scheduling::{
    fsm::{BookingChannel, WaitlistStatus},
    models::{
        AppointmentCheckoutRequest, AppointmentCheckoutResponse, CreateWaitlistRequest,
        OfferWaitlistSlotRequest, WaitlistEntryView,
    },
};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
    pagination::CursorPageMeta,
};
use clinic_infra::repos::waitlist_repo;
use uuid::Uuid;

pub async fn list_waitlist_entries(
    state: &AppState,
    ctx: &RequestContext,
    doctor_id: Option<Uuid>,
    status: Option<WaitlistStatus>,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<WaitlistEntryView>, CursorPageMeta, String), DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Receptionist,
            ActorRole::Doctor,
            ActorRole::Admin,
        ],
    )?;

    let (clinic_scope, patient_scope) = match role {
        ActorRole::Patient => {
            let pid = ctx.patient_id.ok_or_else(|| {
                DomainError::Validation("Active patient profile required".to_string())
            })?;
            (None, Some(pid))
        }
        _ => (Some(ctx.require_clinic_id()?), None),
    };

    let mut tx = state.db.begin_tx(ctx).await?;
    let res = waitlist_repo::list_waitlist_entries(
        &mut tx,
        clinic_scope,
        patient_scope,
        doctor_id,
        status,
        cursor,
        limit,
    )
    .await?;
    let _ = tx.rollback().await;
    Ok(res)
}

pub async fn join_waitlist(
    state: &AppState,
    ctx: &RequestContext,
    req: CreateWaitlistRequest,
) -> Result<WaitlistEntryView, DomainError> {
    require_roles(ctx, &[ActorRole::Patient])?;
    req.validate()?;
    let patient_id = ctx.patient_id.ok_or_else(|| {
        DomainError::Validation("Active patient profile required to join waitlist".to_string())
    })?;

    let mut tx = state.db.begin_tx(ctx).await?;
    require_mandatory_consents(&mut tx, ctx).await?;
    let entry = waitlist_repo::join_waitlist(&mut tx, patient_id, &req).await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    realtime_events::publish_waitlist_updated(&state.realtime, &entry, Some(ctx.request_id)).await;
    Ok(entry)
}

pub async fn offer_waitlist_slot(
    state: &AppState,
    ctx: &RequestContext,
    id: Uuid,
    req: OfferWaitlistSlotRequest,
    if_match: Option<&str>,
) -> Result<(WaitlistEntryView, String), DomainError> {
    require_roles(ctx, &[ActorRole::Receptionist, ActorRole::Admin])?;
    req.validate()?;
    let clinic_id = ctx.require_clinic_id()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let entry = waitlist_repo::offer_waitlist_slot(
        &mut tx,
        id,
        req.offered_slot_start_at,
        req.offer_ttl_minutes,
        if_match,
    )
    .await?;

    if entry.clinic_id != clinic_id && !ctx.is_platform_admin {
        let _ = tx.rollback().await;
        return Err(DomainError::NotFound(
            "Waitlist entry not found".to_string(),
        ));
    }

    // Notify patient in-app if they have a linked user account
    let _ = sqlx::query(
        r#"
        INSERT INTO notifications (
            clinic_id, user_id, channel, category, priority,
            title, title_ar, body, body_ar, deep_link_path,
            reference_entity_type, reference_entity_id, delivery_status, sent_at
        )
        SELECT $1, p.user_id, 'InApp'::notification_channel, 'WaitlistOffer'::notification_category,
               'High'::notification_priority,
               'Earlier Appointment Slot Available',
               'يتوفر موعد مبكر في قائمة الانتظار',
               'An appointment slot opened up and is reserved for you until ' || $3 || '. Accept now to confirm.',
               'توفر موعد مبكر وتم حجز العرض لك حتى ' || $3 || '. يرجى التأكيد الآن.',
               '/patient/appointments', 'WaitlistEntry', $2, 'Sent'::notification_delivery_status, now()
        FROM patients p
        WHERE p.id = $4 AND p.user_id IS NOT NULL
        "#,
    )
    .bind(entry.clinic_id)
    .bind(entry.id)
    .bind(
        entry
            .offer_expires_at
            .map(|t| t.to_rfc3339())
            .unwrap_or_default(),
    )
    .bind(entry.patient_id)
    .execute(&mut *tx)
    .await;

    let etag = waitlist_repo::waitlist_etag(entry.updated_at, entry.id);
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    realtime_events::publish_waitlist_updated(&state.realtime, &entry, Some(ctx.request_id)).await;
    Ok((entry, etag))
}

pub async fn book_waitlist_offer(
    state: &AppState,
    ctx: &RequestContext,
    id: Uuid,
) -> Result<AppointmentCheckoutResponse, DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Receptionist,
            ActorRole::Admin,
        ],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let entry = waitlist_repo::get_waitlist_entry_by_id(&mut tx, id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Waitlist entry not found".to_string()))?;
    let _ = tx.rollback().await;

    if role == ActorRole::Patient && ctx.patient_id != Some(entry.patient_id) {
        return Err(DomainError::RebacForbidden {
            detail: "Cannot accept another patient's waitlist offer".to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }

    if entry.status != WaitlistStatus::Notified {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Only a Notified waitlist offer can be booked".to_string(),
            internal_detail: format!("waitlist status was {}", entry.status.as_pg_str()),
        });
    }
    if entry.offer_expires_at.is_some_and(|exp| exp <= Utc::now()) {
        return Err(DomainError::HoldExpired {
            detail: "This waitlist offer has expired. Please request a new slot.".to_string(),
        });
    }
    let Some(offered_start) = entry.offered_slot_start_at else {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Waitlist offer is missing an offered slot timestamp".to_string(),
            internal_detail: "offered_slot_start_at is NULL".to_string(),
        });
    };

    let checkout_req = AppointmentCheckoutRequest {
        clinic_id: entry.clinic_id,
        branch_id: entry.branch_id,
        department_id: None,
        doctor_id: entry.doctor_id,
        visit_type: entry.preferred_visit_type,
        scheduled_start_at: offered_start,
        room_id: None,
        parent_appointment_id: None,
        insurance_policy_id: None,
        patient_subscription_id: None,
        promo_code: None,
        patient_notes: Some("Booked from waitlist offer".to_string()),
    };

    booking::book_appointment_internal(
        state,
        ctx,
        entry.patient_id,
        BookingChannel::WaitlistAutoFill,
        checkout_req,
        Some(entry.id),
    )
    .await
}

pub async fn cancel_waitlist_entry(
    state: &AppState,
    ctx: &RequestContext,
    id: Uuid,
) -> Result<WaitlistEntryView, DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Receptionist,
            ActorRole::Admin,
        ],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let existing = waitlist_repo::get_waitlist_entry_by_id(&mut tx, id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Waitlist entry not found".to_string()))?;

    if role == ActorRole::Patient && ctx.patient_id != Some(existing.patient_id) {
        let _ = tx.rollback().await;
        return Err(DomainError::RebacForbidden {
            detail: "Cannot cancel another patient's waitlist entry".to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }

    let cancelled = waitlist_repo::cancel_waitlist_entry(&mut tx, id).await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    realtime_events::publish_waitlist_updated(&state.realtime, &cancelled, Some(ctx.request_id))
        .await;
    Ok(cancelled)
}
