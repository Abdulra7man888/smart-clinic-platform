//! Application services for E-Prescription Fulfillment: Pharmacy Selection, Dispensing,
//! Patient Listing, Short-Lived PDF URL Minting, Public QR Verification & Signed Pharmacy Webhooks
//! (`FR-5.3`, `SCR-005`, `SCR-022`, `SCR-033`).

use crate::{
    middleware::guards::{enforce_patient_rebac, require_mandatory_consents, require_roles},
    state::AppState,
};
use chrono::{Duration, Utc};
use clinic_domain::{
    ehr_clinical::{attachments::PresignedDownloadResponse, chart::PrescriptionView},
    prescriptions_labs::prescriptions::{
        DispensePrescriptionInput, PharmacyDispenseWebhookInput, PrescriptionStatus,
        PublicPrescriptionVerificationView, SelectPharmacyInput, PRESCRIPTION_PDF_URL_TTL_SECONDS,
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
    repos::prescription_repo,
};
use serde_json::json;
use uuid::Uuid;

pub async fn select_prescription_pharmacy(
    state: &AppState,
    ctx: &RequestContext,
    rx_id: Uuid,
    input: SelectPharmacyInput,
) -> Result<PrescriptionView, DomainError> {
    require_roles(
        ctx,
        &[ActorRole::Patient, ActorRole::Doctor, ActorRole::Nurse],
    )?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    require_mandatory_consents(&mut tx, ctx).await?;

    let locked = prescription_repo::lock_prescription_for_update(&mut tx, rx_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Prescription not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, locked.patient_id, false).await?;
    locked
        .status
        .require_signed_for_fulfillment("routed to a pharmacy")?;
    require_not_expired(locked.expires_at, rx_id)?;

    let updated = prescription_repo::select_pharmacy(
        &mut tx,
        rx_id,
        &input.selected_pharmacy_name,
        input.selected_pharmacy_external_id.as_deref(),
    )
    .await?;

    if input.dispatch_e_dispensing {
        let payload = OutboxPayloadEnvelope::v1(
            Some(ctx.request_id),
            json!({
                "prescription_id": updated.id,
                "prescription_number": updated.prescription_number,
                "selected_pharmacy_name": updated.selected_pharmacy_name,
                "patient_id": locked.patient_id,
                "category": "Clinical",
            }),
        );
        enqueue_outbox(
            &mut tx,
            &NewOutboxEvent {
                clinic_id: Some(locked.clinic_id),
                topic: topics::NOTIFICATION_DISPATCH.to_string(),
                payload: serde_json::to_value(payload)
                    .map_err(|e| DomainError::Internal(e.to_string()))?,
                idempotency_key: Some(format!("rx_pharmacy:{rx_id}:{}", Uuid::now_v7())),
            },
        )
        .await?;
    }

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "Prescription",
        Some(updated.id),
        Some(locked.patient_id),
        "Success",
        json!({
            "action": "select_pharmacy",
            "selected_pharmacy_name": updated.selected_pharmacy_name,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(updated)
}

pub async fn mark_prescription_dispensed(
    state: &AppState,
    ctx: &RequestContext,
    rx_id: Uuid,
    input: DispensePrescriptionInput,
) -> Result<PrescriptionView, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Doctor,
            ActorRole::Nurse,
            ActorRole::Admin,
            ActorRole::Receptionist,
        ],
    )?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let locked = prescription_repo::lock_prescription_for_update(&mut tx, rx_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Prescription not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, locked.patient_id, false).await?;
    locked.status.require_signed_for_fulfillment("dispensed")?;
    require_not_expired(locked.expires_at, rx_id)?;

    let dispensed = prescription_repo::mark_dispensed(
        &mut tx,
        rx_id,
        &input.dispensed_by_pharmacy_ref,
        Utc::now(),
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "Prescription",
        Some(dispensed.id),
        Some(locked.patient_id),
        "Success",
        json!({
            "action": "prescription_dispensed",
            "dispensed_by_pharmacy_ref": input.dispensed_by_pharmacy_ref.trim(),
        }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(dispensed)
}

pub async fn list_patient_prescriptions(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<PrescriptionView>, CursorPageMeta), DomainError> {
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
        prescription_repo::list_patient_prescriptions(&mut tx, patient_id, cursor, limit).await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIRead",
        "Info",
        "Prescription",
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

pub async fn get_prescription_pdf_url(
    state: &AppState,
    ctx: &RequestContext,
    rx_id: Uuid,
) -> Result<PresignedDownloadResponse, DomainError> {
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

    let locked = prescription_repo::get_prescription_meta(&mut tx, rx_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Prescription not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, locked.patient_id, true).await?;
    if locked.status == PrescriptionStatus::Draft {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Signed PDF is only available after the prescription has been signed"
                .to_string(),
            internal_detail: format!("pdf-url requested for Draft prescription {rx_id}"),
        });
    }

    let storage_key = locked
        .pdf_storage_key
        .unwrap_or_else(|| format!("clinical/{}/prescriptions/{}.pdf", locked.clinic_id, rx_id));
    let download_url = state
        .adapters
        .storage
        .presign_get(&storage_key, PRESCRIPTION_PDF_URL_TTL_SECONDS)
        .await?;
    let expires_at = Utc::now() + Duration::seconds(PRESCRIPTION_PDF_URL_TTL_SECONDS as i64);

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIRead",
        "Info",
        "Prescription",
        Some(rx_id),
        Some(locked.patient_id),
        "Success",
        json!({ "action": "download_signed_pdf" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(PresignedDownloadResponse {
        download_url,
        expires_at,
        content_type: Some("application/pdf".to_string()),
    })
}

/// `GET /public/prescriptions/verify/{qrHash}` — Unauthenticated minimal non-PHI verification (`SCR-005`).
pub async fn public_verify_prescription_by_qr(
    state: &AppState,
    ctx: &RequestContext,
    qr_hash: &str,
) -> Result<PublicPrescriptionVerificationView, DomainError> {
    let trimmed = qr_hash.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(DomainError::NotFound(
            "Prescription verification code not found".to_string(),
        ));
    }
    let mut tx = state.db.begin_tx(ctx).await?;
    let verified = prescription_repo::verify_prescription_by_qr(&mut tx, trimmed)
        .await?
        .ok_or_else(|| {
            DomainError::NotFound("Prescription verification code not found".to_string())
        })?;
    let _ = tx.rollback().await;
    Ok(verified)
}

/// `POST /webhooks/pharmacy/dispensed/{clinicId}` — Signed & idempotent external pharmacy dispense webhook.
pub async fn ingest_pharmacy_dispense_webhook(
    state: &AppState,
    ctx: &RequestContext,
    clinic_id: Uuid,
    signature_header: Option<&str>,
    raw_body: &[u8],
) -> Result<PrescriptionView, DomainError> {
    let provided_sig = signature_header
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            DomainError::Unauthorized(
                "Missing X-Pharmacy-Signature header on pharmacy dispense webhook".to_string(),
            )
        })?;

    let body_str = std::str::from_utf8(raw_body).map_err(|_| {
        DomainError::Validation("Pharmacy webhook payload must be valid UTF-8 JSON".to_string())
    })?;
    let expected_sig = state
        .adapters
        .cipher
        .blind_index_hmac(&format!("pharmacy_wh:{clinic_id}:{body_str}"))?;

    if !constant_time_eq(provided_sig.as_bytes(), expected_sig.as_bytes()) {
        return Err(DomainError::Unauthorized(
            "Invalid pharmacy webhook signature".to_string(),
        ));
    }

    let input: PharmacyDispenseWebhookInput = serde_json::from_slice(raw_body)
        .map_err(|_| DomainError::Validation("Malformed pharmacy webhook JSON payload".into()))?;
    input.validate()?;

    let tenant_ctx = RequestContext {
        request_id: ctx.request_id,
        clinic_id: Some(clinic_id),
        clinic_ids: vec![clinic_id],
        role: Some(ActorRole::Admin),
        ..Default::default()
    };

    let mut tx = state.db.begin_tx(&tenant_ctx).await?;
    let locked = prescription_repo::find_prescription_by_number_for_update(
        &mut tx,
        clinic_id,
        &input.prescription_number,
    )
    .await?
    .ok_or_else(|| DomainError::NotFound("Prescription not found in target clinic".to_string()))?;

    // Idempotent webhook replay if already Dispensed with the same pharmacy ref
    if locked.status == PrescriptionStatus::Dispensed
        && locked.dispensed_by_pharmacy_ref.as_deref()
            == Some(input.dispensed_by_pharmacy_ref.trim())
    {
        let existing = prescription_repo::get_prescription_by_id(&mut tx, locked.id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Prescription not found".to_string()))?;
        let _ = tx.rollback().await;
        return Ok(existing);
    }

    locked.status.require_signed_for_fulfillment("dispensed")?;
    require_not_expired(locked.expires_at, locked.id)?;

    let dispensed = prescription_repo::mark_dispensed(
        &mut tx,
        locked.id,
        &input.dispensed_by_pharmacy_ref,
        input.dispensed_at,
    )
    .await?;

    emit_audit_log(
        &mut tx,
        &tenant_ctx,
        "PHIUpdate",
        "Info",
        "Prescription",
        Some(dispensed.id),
        Some(locked.patient_id),
        "Success",
        json!({
            "action": "pharmacy_webhook_dispensed",
            "dispensed_by_pharmacy_ref": input.dispensed_by_pharmacy_ref.trim(),
        }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(dispensed)
}

fn require_not_expired(
    expires_at: Option<chrono::NaiveDate>,
    rx_id: Uuid,
) -> Result<(), DomainError> {
    if let Some(exp) = expires_at {
        if exp < Utc::now().date_naive() {
            return Err(DomainError::StateMachineViolation {
                public_detail:
                    "Prescription has expired and cannot be routed to a pharmacy or dispensed"
                        .to_string(),
                internal_detail: format!("prescription {rx_id} expired on {exp}"),
            });
        }
    }
    Ok(())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
