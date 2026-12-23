//! Application services for Lab Biomarker Results, External Lab PDF OCR Registration,
//! and Signed External Lab Webhook Ingestion (`FR-5.4`, `SCR-023`, `SCR-034`).

use crate::{
    middleware::guards::{enforce_patient_rebac, require_mandatory_consents, require_roles},
    state::AppState,
};
use clinic_domain::{
    ehr_clinical::{attachments::MedicalAttachmentView, chart::LabOrderView},
    prescriptions_labs::labs::{
        IngestLabResultsInput, IngestLabResultsResponse, LabOrderStatus, LabResultView,
        LabWebhookInput, RegisterExternalLabUploadInput, SampleCollectedInput,
    },
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
        outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
    },
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::lab_order_repo,
};
use serde_json::json;
use uuid::Uuid;

/// `GET /lab-orders/{id}/results` — Break-Glass read-safe (pure SELECT, zero FOR UPDATE).
pub async fn list_lab_order_results(
    state: &AppState,
    ctx: &RequestContext,
    order_id: Uuid,
) -> Result<Vec<LabResultView>, DomainError> {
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

    let meta = lab_order_repo::get_lab_order_meta(&mut tx, order_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Lab order not found".to_string()))?;
    enforce_patient_rebac(state, &mut tx, ctx, meta.patient_id, true).await?;

    let results = lab_order_repo::list_lab_order_results(&mut tx, order_id).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "PHIRead",
        "Info",
        "LabResult",
        Some(order_id),
        Some(meta.patient_id),
        "Success",
        json!({ "lab_order_id": order_id, "count": results.len() }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(results)
}

/// `POST /lab-orders/{id}/results` — Ingest structured biomarkers & transition `SampleCollected -> ResultReceived`.
pub async fn ingest_lab_order_results(
    state: &AppState,
    ctx: &RequestContext,
    order_id: Uuid,
    input: IngestLabResultsInput,
) -> Result<IngestLabResultsResponse, DomainError> {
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
    locked.status.require_results_ingestable()?;

    let att_ids: Vec<Uuid> = input
        .results
        .iter()
        .filter_map(|r| r.attachment_id)
        .collect();
    lab_order_repo::verify_clean_attachments_batch(&mut tx, locked.patient_id, &att_ids).await?;

    let (lab_order, results) = lab_order_repo::insert_lab_results_and_receive(
        &mut tx,
        locked.clinic_id,
        order_id,
        locked.patient_id,
        None,
        &input.results,
        false,
        None,
    )
    .await?;

    let abnormal_count = results.iter().filter(|r| r.is_abnormal).count();
    enqueue_results_notification(
        &mut tx,
        ctx,
        locked.clinic_id,
        order_id,
        &locked.order_number,
        locked.patient_id,
        locked.doctor_id,
        abnormal_count,
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHICreate",
        if abnormal_count > 0 { "High" } else { "Info" },
        "LabResult",
        Some(order_id),
        Some(locked.patient_id),
        "Success",
        json!({
            "order_number": locked.order_number,
            "result_count": results.len(),
            "abnormal_count": abnormal_count,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(IngestLabResultsResponse { lab_order, results })
}

/// `POST /patients/{patientId}/external-lab-uploads` — Links a Clean PDF attachment and enqueues AI OCR extraction.
pub async fn register_external_lab_upload(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
    input: RegisterExternalLabUploadInput,
) -> Result<MedicalAttachmentView, DomainError> {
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
    enforce_patient_rebac(state, &mut tx, ctx, patient_id, false).await?;

    let mut target_clinic_id = ctx.clinic_id;
    if let Some(order_id) = input.lab_order_id {
        let meta = lab_order_repo::get_lab_order_meta(&mut tx, order_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Linked lab order not found".to_string()))?;
        if meta.patient_id != patient_id {
            return Err(DomainError::validation_field(
                "lab_order_id",
                "PATIENT_MISMATCH",
                "Linked lab order does not belong to this patient",
            ));
        }
        if meta.status == LabOrderStatus::Cancelled {
            return Err(DomainError::StateMachineViolation {
                public_detail: "Cannot link an external lab report to a cancelled lab order"
                    .to_string(),
                internal_detail: format!(
                    "external lab upload rejected on Cancelled order {order_id}"
                ),
            });
        }
        target_clinic_id = Some(meta.clinic_id);
    }

    let stored = lab_order_repo::verify_patient_clean_attachment(
        &mut tx,
        patient_id,
        input.attachment_id,
        input.trigger_ai_ocr,
        ctx.role == Some(ActorRole::Patient),
        ctx.clinic_id,
    )
    .await?;
    let attachment = stored.view;
    let outbox_clinic_id = target_clinic_id.or(stored.clinic_id);

    if input.trigger_ai_ocr {
        let ocr_payload = OutboxPayloadEnvelope::v1(
            Some(ctx.request_id),
            json!({
                "attachment_id": attachment.id,
                "patient_id": patient_id,
                "lab_order_id": input.lab_order_id,
                "clinic_id": outbox_clinic_id,
                "file_name": attachment.file_name,
                "mime_type": attachment.mime_type,
            }),
        );
        enqueue_outbox(
            &mut tx,
            &NewOutboxEvent {
                clinic_id: outbox_clinic_id,
                topic: topics::LAB_OCR_EXTRACT.to_string(),
                payload: serde_json::to_value(ocr_payload)
                    .map_err(|e| DomainError::Internal(e.to_string()))?,
                idempotency_key: Some(format!("lab_ocr:{}:{}", attachment.id, Uuid::now_v7())),
            },
        )
        .await?;
    }

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "MedicalAttachment",
        Some(attachment.id),
        Some(patient_id),
        "Success",
        json!({
            "action": "external_lab_upload_registered",
            "lab_order_id": input.lab_order_id,
            "trigger_ai_ocr": input.trigger_ai_ocr,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(attachment)
}

/// `POST /webhooks/labs/{provider}/{clinicId}` — Signed external lab webhook ingesting structured LabResults.
pub async fn ingest_lab_results_webhook(
    state: &AppState,
    ctx: &RequestContext,
    provider: &str,
    clinic_id: Uuid,
    signature_header: Option<&str>,
    raw_body: &[u8],
) -> Result<LabOrderView, DomainError> {
    let clean_provider = provider.trim();
    if clean_provider.is_empty() || clean_provider.len() > 64 {
        return Err(DomainError::Validation(
            "Invalid lab provider path parameter".into(),
        ));
    }

    let provided_sig = signature_header
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            DomainError::Unauthorized(
                "Missing X-Webhook-Signature header on lab results webhook".to_string(),
            )
        })?;

    let body_str = std::str::from_utf8(raw_body).map_err(|_| {
        DomainError::Validation("Lab webhook payload must be valid UTF-8 JSON".to_string())
    })?;
    let expected_sig = state
        .adapters
        .cipher
        .blind_index_hmac(&format!("lab_wh:{clean_provider}:{clinic_id}:{body_str}"))?;

    if !constant_time_eq(provided_sig.as_bytes(), expected_sig.as_bytes()) {
        return Err(DomainError::Unauthorized(
            "Invalid lab webhook signature".to_string(),
        ));
    }

    let input: LabWebhookInput = serde_json::from_slice(raw_body)
        .map_err(|_| DomainError::Validation("Malformed lab webhook JSON payload".into()))?;
    input.validate()?;

    let tenant_ctx = RequestContext {
        request_id: ctx.request_id,
        clinic_id: Some(clinic_id),
        clinic_ids: vec![clinic_id],
        role: Some(ActorRole::Admin),
        ..Default::default()
    };

    let mut tx = state.db.begin_tx(&tenant_ctx).await?;
    let locked = lab_order_repo::find_lab_order_by_number_for_update(
        &mut tx,
        clinic_id,
        &input.order_number,
    )
    .await?
    .ok_or_else(|| DomainError::NotFound("Lab order not found in target clinic".to_string()))?;

    // Honor trg_01_lab_orders_state_machine strictly: Ordered -> SampleCollected -> ResultReceived.
    if locked.status == LabOrderStatus::Ordered {
        lab_order_repo::mark_sample_collected(
            &mut tx,
            locked.id,
            &SampleCollectedInput {
                external_lab_name: Some(clean_provider.to_string()),
                external_order_ref: input.external_order_ref.clone(),
                sample_collected_at: None,
            },
        )
        .await?;
    } else {
        locked.status.require_results_ingestable()?;
    }

    let att_ids: Vec<Uuid> = input
        .results
        .iter()
        .filter_map(|r| r.attachment_id)
        .collect();
    lab_order_repo::verify_clean_attachments_batch(&mut tx, locked.patient_id, &att_ids).await?;

    let (lab_order, results) = lab_order_repo::insert_lab_results_and_receive(
        &mut tx,
        clinic_id,
        locked.id,
        locked.patient_id,
        input.external_order_ref.as_deref(),
        &input.results,
        false,
        None,
    )
    .await?;

    let abnormal_count = results.iter().filter(|r| r.is_abnormal).count();
    enqueue_results_notification(
        &mut tx,
        &tenant_ctx,
        clinic_id,
        locked.id,
        &locked.order_number,
        locked.patient_id,
        locked.doctor_id,
        abnormal_count,
    )
    .await?;

    emit_audit_log(
        &mut tx,
        &tenant_ctx,
        "PHICreate",
        if abnormal_count > 0 { "High" } else { "Info" },
        "LabResult",
        Some(locked.id),
        Some(locked.patient_id),
        "Success",
        json!({
            "action": "lab_webhook_ingested",
            "provider": clean_provider,
            "order_number": locked.order_number,
            "result_count": results.len(),
            "abnormal_count": abnormal_count,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(lab_order)
}

#[allow(clippy::too_many_arguments)]
async fn enqueue_results_notification(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ctx: &RequestContext,
    clinic_id: Uuid,
    order_id: Uuid,
    order_number: &str,
    patient_id: Uuid,
    doctor_id: Uuid,
    abnormal_count: usize,
) -> Result<(), DomainError> {
    let payload = OutboxPayloadEnvelope::v1(
        Some(ctx.request_id),
        json!({
            "event": if abnormal_count > 0 { "lab_abnormal_results" } else { "lab_results_received" },
            "lab_order_id": order_id,
            "order_number": order_number,
            "patient_id": patient_id,
            "doctor_id": doctor_id,
            "urgent": abnormal_count > 0,
            "abnormal_count": abnormal_count,
            "category": if abnormal_count > 0 { "LabResultAbnormal" } else { "LabResultReady" },
        }),
    );
    enqueue_outbox(
        tx,
        &NewOutboxEvent {
            clinic_id: Some(clinic_id),
            topic: topics::NOTIFICATION_DISPATCH.to_string(),
            payload: serde_json::to_value(payload)
                .map_err(|e| DomainError::Internal(e.to_string()))?,
            idempotency_key: Some(format!("lab_results:{order_id}:{}", Uuid::now_v7())),
        },
    )
    .await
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
