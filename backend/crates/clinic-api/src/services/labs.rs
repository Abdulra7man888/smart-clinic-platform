//! Application services for Lab & Imaging Orders lifecycle: Ordering, Clinic/Doctor Queue,
//! Patient Listing, Specimen Collection, Doctor Sign-Off Review & Cancellation (`FR-5.4`, `SCR-023`, `SCR-034`).

use crate::{
    middleware::guards::{enforce_patient_rebac, require_mandatory_consents, require_roles},
    state::AppState,
};
use chrono::Utc;
use clinic_domain::{
    ehr_clinical::{chart::LabOrderView, notes_encounters::EncounterStatus},
    prescriptions_labs::labs::{
        CancelLabOrderInput, LabOrderInput, LabOrderStatus, ReviewLabOrderInput,
        SampleCollectedInput,
    },
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
        outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
        pagination::CursorPageMeta,
    },
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::{encounter_notes_repo, lab_order_repo},
};
use serde_json::json;
use uuid::Uuid;

pub async fn list_doctor_lab_orders(
    state: &AppState,
    ctx: &RequestContext,
    status_raw: Option<&str>,
    abnormal_only: bool,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<LabOrderView>, CursorPageMeta), DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Doctor,
            ActorRole::Nurse,
            ActorRole::Admin,
            ActorRole::Receptionist,
        ],
    )?;
    let clinic_id = ctx.clinic_id.ok_or_else(|| {
        DomainError::Validation("X-Clinic-Id header is required for diagnostic queue".to_string())
    })?;
    let status_filter = status_raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(LabOrderStatus::parse_filter)
        .transpose()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let (items, meta) = lab_order_repo::list_doctor_lab_orders(
        &mut tx,
        clinic_id,
        None,
        status_filter,
        abnormal_only,
        cursor,
        limit,
    )
    .await?;
    let _ = tx.rollback().await;
    Ok((items, meta))
}

pub async fn list_encounter_lab_orders(
    state: &AppState,
    ctx: &RequestContext,
    encounter_id: Uuid,
) -> Result<Vec<LabOrderView>, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Doctor,
            ActorRole::Nurse,
            ActorRole::Admin,
            ActorRole::Patient,
        ],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    require_mandatory_consents(&mut tx, ctx).await?;

    let header = encounter_notes_repo::get_encounter_header(&mut tx, encounter_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Encounter not found".to_string()))?;
    enforce_patient_rebac(state, &mut tx, ctx, header.patient_id, true).await?;

    let items = lab_order_repo::list_encounter_lab_orders(&mut tx, encounter_id).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "PHIRead",
        "Info",
        "LabOrder",
        Some(encounter_id),
        Some(header.patient_id),
        "Success",
        json!({ "encounter_id": encounter_id, "count": items.len() }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(items)
}

pub async fn create_lab_order(
    state: &AppState,
    ctx: &RequestContext,
    encounter_id: Uuid,
    input: LabOrderInput,
) -> Result<LabOrderView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| {
        DomainError::Validation("Doctor profile context is required to place lab orders".into())
    })?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let header = encounter_notes_repo::lock_encounter_for_update(&mut tx, encounter_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Encounter not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, header.patient_id, false).await?;
    if header.status == EncounterStatus::Cancelled {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Cannot place a diagnostic order on a cancelled encounter".to_string(),
            internal_detail: format!("lab order blocked on Cancelled encounter {encounter_id}"),
        });
    }

    let order_number = generate_lab_order_number();
    let order = lab_order_repo::insert_lab_order(
        &mut tx,
        header.clinic_id,
        encounter_id,
        header.patient_id,
        doctor_id,
        &order_number,
        &input,
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHICreate",
        "Info",
        "LabOrder",
        Some(order.id),
        Some(header.patient_id),
        "Success",
        json!({
            "encounter_id": encounter_id,
            "order_number": order.order_number,
            "test_code": order.test_code,
            "priority": order.priority,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(order)
}

pub async fn list_patient_lab_orders(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<LabOrderView>, CursorPageMeta), DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Doctor,
            ActorRole::Nurse,
            ActorRole::Admin,
        ],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    require_mandatory_consents(&mut tx, ctx).await?;
    enforce_patient_rebac(state, &mut tx, ctx, patient_id, true).await?;

    let (items, meta) =
        lab_order_repo::list_patient_lab_orders(&mut tx, patient_id, cursor, limit).await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIRead",
        "Info",
        "LabOrder",
        Some(patient_id),
        Some(patient_id),
        "Success",
        json!({ "count": items.len() }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok((items, meta))
}

pub async fn mark_sample_collected(
    state: &AppState,
    ctx: &RequestContext,
    order_id: Uuid,
    input: SampleCollectedInput,
) -> Result<LabOrderView, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Doctor,
            ActorRole::Nurse,
            ActorRole::Admin,
            ActorRole::Receptionist,
        ],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let locked = lab_order_repo::lock_lab_order_for_update(&mut tx, order_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Lab order not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, locked.patient_id, false).await?;
    locked.status.require_sample_collectable()?;

    let updated = lab_order_repo::mark_sample_collected(&mut tx, order_id, &input).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "LabOrder",
        Some(updated.id),
        Some(locked.patient_id),
        "Success",
        json!({
            "action": "sample_collected",
            "order_number": updated.order_number,
            "external_lab_name": updated.external_lab_name,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(updated)
}

pub async fn mark_lab_order_reviewed(
    state: &AppState,
    ctx: &RequestContext,
    order_id: Uuid,
    input: ReviewLabOrderInput,
) -> Result<LabOrderView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| {
        DomainError::Validation("Doctor profile context is required to sign off lab results".into())
    })?;
    if let Some(comment) = &input.doctor_comment {
        if comment.trim().chars().count() > 2000 {
            return Err(DomainError::validation_field(
                "doctor_comment",
                "TOO_LONG",
                "doctor_comment must not exceed 2000 characters",
            ));
        }
    }

    let mut tx = state.db.begin_tx(ctx).await?;
    let locked = lab_order_repo::lock_lab_order_for_update(&mut tx, order_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Lab order not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, locked.patient_id, false).await?;
    locked.status.require_reviewable()?;

    let reviewed = lab_order_repo::mark_reviewed(&mut tx, order_id, doctor_id).await?;
    let clean_comment = input
        .doctor_comment
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "High",
        "LabOrder",
        Some(reviewed.id),
        Some(locked.patient_id),
        "Success",
        json!({
            "action": "lab_order_reviewed",
            "order_number": reviewed.order_number,
            "doctor_comment": clean_comment,
        }),
    )
    .await?;

    let payload = OutboxPayloadEnvelope::v1(
        Some(ctx.request_id),
        json!({
            "event": "lab_results_reviewed",
            "lab_order_id": reviewed.id,
            "order_number": reviewed.order_number,
            "test_name": reviewed.test_name,
            "patient_id": locked.patient_id,
            "doctor_comment": clean_comment,
            "category": "LabResultReady",
        }),
    );
    enqueue_outbox(
        &mut tx,
        &NewOutboxEvent {
            clinic_id: Some(locked.clinic_id),
            topic: topics::NOTIFICATION_DISPATCH.to_string(),
            payload: serde_json::to_value(payload)
                .map_err(|e| DomainError::Internal(e.to_string()))?,
            idempotency_key: Some(format!("lab_reviewed:{order_id}")),
        },
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(reviewed)
}

pub async fn cancel_lab_order(
    state: &AppState,
    ctx: &RequestContext,
    order_id: Uuid,
    input: CancelLabOrderInput,
) -> Result<LabOrderView, DomainError> {
    require_roles(
        ctx,
        &[ActorRole::Doctor, ActorRole::Nurse, ActorRole::Admin],
    )?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let locked = lab_order_repo::lock_lab_order_for_update(&mut tx, order_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Lab order not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, locked.patient_id, false).await?;
    locked.status.require_cancellable()?;

    let cancelled =
        lab_order_repo::cancel_lab_order(&mut tx, order_id, &input.cancellation_reason).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "LabOrder",
        Some(cancelled.id),
        Some(locked.patient_id),
        "Success",
        json!({
            "action": "lab_order_cancelled",
            "order_number": cancelled.order_number,
            "cancellation_reason": input.cancellation_reason.trim(),
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(cancelled)
}

fn generate_lab_order_number() -> String {
    let year = Utc::now().format("%Y");
    let raw = Uuid::now_v7().simple().to_string();
    format!("LAB-{year}-{}", raw[raw.len() - 8..].to_ascii_uppercase())
}
