//! Quarantined Medical Attachments Service: Presigned Upload, Confirm & Outbox Dispatch,
//! Scan Status Polling & Malware-Gated Presigned Downloads (`SCR-015`, `SCR-042`, `SCR-020`, `SCR-023`).

use crate::{
    middleware::guards::{enforce_patient_rebac, require_mandatory_consents, require_roles},
    state::AppState,
};
use chrono::{Duration, Utc};
use clinic_domain::{
    ehr_clinical::attachments::{
        build_quarantine_storage_key, AttachmentCategory, AttachmentScanStatus,
        MedicalAttachmentView, PresignAttachmentUploadRequest, PresignAttachmentUploadResponse,
        PresignedDownloadResponse, PRESIGN_DOWNLOAD_TTL_SECONDS, PRESIGN_UPLOAD_TTL_SECONDS,
    },
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
        outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
    },
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::attachment_repo::{self, NewQuarantinedAttachment, StoredAttachmentRow},
};
use serde_json::json;
use std::collections::BTreeMap;
use uuid::Uuid;

pub async fn presign_attachment_upload(
    state: &AppState,
    ctx: &RequestContext,
    req: PresignAttachmentUploadRequest,
) -> Result<PresignAttachmentUploadResponse, DomainError> {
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
    req.validate()?;
    let user_id = ctx.require_user_id()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let (clinic_id, patient_id, doctor_id) =
        resolve_upload_ownership(state, &mut tx, ctx, role, &req).await?;

    if patient_id.is_none() && doctor_id.is_none() && req.video_session_id.is_none() {
        let _ = tx.rollback().await;
        return Err(DomainError::validation_field(
            "patient_id",
            "MISSING_OWNER",
            "At least one of patient_id, doctor_id, or video_session_id is required",
        ));
    }

    attachment_repo::verify_linked_references(
        &mut tx,
        clinic_id,
        req.encounter_id,
        req.video_session_id,
        doctor_id,
    )
    .await?;

    let attachment_id = Uuid::now_v7();
    let storage_key = build_quarantine_storage_key(clinic_id, attachment_id, &req.file_name);
    let normalized_mime = req.mime_type.trim().to_ascii_lowercase();
    let normalized_sha = req.sha256_checksum.trim().to_ascii_lowercase();

    let new_row = NewQuarantinedAttachment {
        id: attachment_id,
        clinic_id,
        patient_id,
        doctor_id,
        video_session_id: req.video_session_id,
        encounter_id: req.encounter_id,
        uploaded_by_user_id: Some(user_id),
        category: req.category,
        file_name: req.file_name.trim().to_string(),
        mime_type: normalized_mime.clone(),
        file_size_bytes: req.file_size_bytes,
        storage_key: storage_key.clone(),
        sha256_checksum: normalized_sha.clone(),
        ocr_status: req.category.initial_ocr_status(),
    };

    attachment_repo::insert_quarantined_attachment(&mut tx, &new_row).await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    // Mint presigned PUT outside any open DB transaction (AD-10)
    let upload_url = state
        .adapters
        .storage
        .presign_put(&storage_key, &normalized_mime, PRESIGN_UPLOAD_TTL_SECONDS)
        .await?;

    let mut required_headers = BTreeMap::new();
    required_headers.insert("Content-Type".to_string(), normalized_mime);
    required_headers.insert("x-amz-meta-sha256".to_string(), normalized_sha);

    Ok(PresignAttachmentUploadResponse {
        attachment_id,
        storage_key,
        upload_url,
        expires_at: Utc::now() + Duration::seconds(PRESIGN_UPLOAD_TTL_SECONDS as i64),
        required_headers,
    })
}

pub async fn confirm_attachment_upload(
    state: &AppState,
    ctx: &RequestContext,
    attachment_id: Uuid,
) -> Result<MedicalAttachmentView, DomainError> {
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
    let mut stored = attachment_repo::lock_attachment_for_update(&mut tx, attachment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Attachment not found".to_string()))?;

    enforce_attachment_confirm_access(state, &mut tx, ctx, role, &stored).await?;

    let was_failed = stored.view.scan_status == AttachmentScanStatus::ScanFailed;
    match stored.view.scan_status {
        AttachmentScanStatus::Infected => {
            let _ = tx.rollback().await;
            return Err(DomainError::StateMachineViolation {
                public_detail: "Attachment was rejected as infected and cannot be re-confirmed"
                    .to_string(),
                internal_detail: "confirm_upload rejected on Infected attachment".to_string(),
            });
        }
        AttachmentScanStatus::Clean => {
            let _ = tx.rollback().await;
            return Ok(stored.view);
        }
        AttachmentScanStatus::ScanFailed => {
            stored = attachment_repo::reset_failed_scan_to_pending(&mut tx, attachment_id).await?;
        }
        AttachmentScanStatus::PendingScan => {}
    }

    let idempotency_key = if was_failed {
        format!(
            "attachment-scan:{}:retry:{}",
            stored.view.id,
            Uuid::now_v7()
        )
    } else {
        format!("attachment-scan:{}", stored.view.id)
    };

    let payload = serde_json::to_value(OutboxPayloadEnvelope::v1(
        Some(ctx.request_id),
        json!({
            "attachment_id": stored.view.id,
            "clinic_id": stored.clinic_id,
            "storage_key": stored.storage_key,
            "file_name": stored.view.file_name,
            "mime_type": stored.view.mime_type,
            "sha256_checksum": stored.sha256_checksum,
            "category": stored.view.category.as_pg_str(),
            "ocr_status": stored.view.ocr_status.as_pg_str(),
        }),
    ))
    .map_err(|e| DomainError::Internal(e.to_string()))?;

    enqueue_outbox(
        &mut tx,
        &NewOutboxEvent {
            clinic_id: stored.clinic_id,
            topic: topics::ATTACHMENT_UPLOAD_CONFIRMED.to_string(),
            payload,
            idempotency_key: Some(idempotency_key),
        },
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(stored.view)
}

pub async fn get_attachment_status(
    state: &AppState,
    ctx: &RequestContext,
    attachment_id: Uuid,
) -> Result<MedicalAttachmentView, DomainError> {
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
    let stored = attachment_repo::get_attachment_by_id(&mut tx, attachment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Attachment not found".to_string()))?;

    enforce_attachment_read_access(state, &mut tx, ctx, role, &stored).await?;

    if ctx.break_glass_event_id.is_some() {
        emit_audit_log(
            &mut tx,
            ctx,
            "PHIRead",
            "High",
            "MedicalAttachment",
            Some(stored.view.id),
            stored.view.patient_id,
            "Success",
            json!({
                "action": "get_attachment_status",
                "break_glass_event_id": ctx.break_glass_event_id,
            }),
        )
        .await?;
        tx.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
    } else {
        let _ = tx.rollback().await;
    }

    Ok(stored.view)
}

pub async fn get_attachment_download_url(
    state: &AppState,
    ctx: &RequestContext,
    attachment_id: Uuid,
) -> Result<PresignedDownloadResponse, DomainError> {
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
    let stored = attachment_repo::get_attachment_by_id(&mut tx, attachment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Attachment not found".to_string()))?;

    enforce_attachment_read_access(state, &mut tx, ctx, role, &stored).await?;
    stored.view.scan_status.require_downloadable()?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIRead",
        if ctx.break_glass_event_id.is_some() {
            "High"
        } else {
            "Info"
        },
        "MedicalAttachment",
        Some(stored.view.id),
        stored.view.patient_id,
        "Success",
        json!({
            "action": "download_presigned_url",
            "category": stored.view.category.as_pg_str(),
            "file_name": stored.view.file_name,
            "break_glass_event_id": ctx.break_glass_event_id,
        }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    let download_url = state
        .adapters
        .storage
        .presign_get(&stored.storage_key, PRESIGN_DOWNLOAD_TTL_SECONDS)
        .await?;

    Ok(PresignedDownloadResponse {
        download_url,
        expires_at: Utc::now() + Duration::seconds(PRESIGN_DOWNLOAD_TTL_SECONDS as i64),
        content_type: Some(stored.view.mime_type),
    })
}

async fn resolve_upload_ownership(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ctx: &RequestContext,
    role: ActorRole,
    req: &PresignAttachmentUploadRequest,
) -> Result<(Option<Uuid>, Option<Uuid>, Option<Uuid>), DomainError> {
    match role {
        ActorRole::Patient => {
            require_mandatory_consents(tx, ctx).await?;
            let target_pid = req.patient_id.or(ctx.patient_id).ok_or_else(|| {
                DomainError::Validation("Active patient profile required".to_string())
            })?;
            enforce_patient_rebac(state, tx, ctx, target_pid, false).await?;
            Ok((ctx.clinic_id, Some(target_pid), None))
        }
        ActorRole::Doctor => {
            let is_credential = matches!(
                req.category,
                AttachmentCategory::DoctorLicense | AttachmentCategory::DigitalSignature
            );
            if is_credential && req.patient_id.is_none() {
                let doc_id = req.doctor_id.or(ctx.doctor_id).ok_or_else(|| {
                    DomainError::Validation("Doctor profile required for credential upload".into())
                })?;
                if !ctx.is_platform_admin && ctx.doctor_id != Some(doc_id) {
                    return Err(DomainError::RebacForbidden {
                        detail: "Cannot upload credentials on behalf of another doctor".to_string(),
                        break_glass_eligible: false,
                        target_patient_id: None,
                    });
                }
                return Ok((ctx.clinic_id, None, Some(doc_id)));
            }
            let clinic_id = ctx.require_clinic_id()?;
            if let Some(pid) = req.patient_id {
                enforce_patient_rebac(state, tx, ctx, pid, false).await?;
            }
            Ok((Some(clinic_id), req.patient_id, req.doctor_id))
        }
        _ => {
            let clinic_id = ctx.require_clinic_id()?;
            if let Some(pid) = req.patient_id {
                enforce_patient_rebac(state, tx, ctx, pid, false).await?;
            }
            Ok((Some(clinic_id), req.patient_id, req.doctor_id))
        }
    }
}

async fn enforce_attachment_confirm_access(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ctx: &RequestContext,
    role: ActorRole,
    stored: &StoredAttachmentRow,
) -> Result<(), DomainError> {
    if ctx.is_platform_admin || stored.uploaded_by_user_id == ctx.user_id {
        return Ok(());
    }
    if role == ActorRole::Patient {
        if let Some(pid) = stored.view.patient_id {
            return enforce_patient_rebac(state, tx, ctx, pid, false).await;
        }
    }
    if role.is_clinic_staff_or_doctor()
        && stored.clinic_id.is_some()
        && stored.clinic_id == ctx.clinic_id
    {
        return Ok(());
    }
    Err(DomainError::RebacForbidden {
        detail: "You are not authorized to confirm this attachment upload".to_string(),
        break_glass_eligible: false,
        target_patient_id: None,
    })
}

async fn enforce_attachment_read_access(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ctx: &RequestContext,
    role: ActorRole,
    stored: &StoredAttachmentRow,
) -> Result<(), DomainError> {
    if ctx.is_platform_admin {
        return Ok(());
    }
    if let Some(pid) = stored.view.patient_id {
        return enforce_patient_rebac(state, tx, ctx, pid, true).await;
    }
    if stored.uploaded_by_user_id == ctx.user_id {
        return Ok(());
    }
    if stored.view.doctor_id.is_some() {
        if role == ActorRole::Admin
            && stored.clinic_id.is_some()
            && stored.clinic_id == ctx.clinic_id
        {
            return Ok(());
        }
        return Err(DomainError::RebacForbidden {
            detail: "Only the owning clinician or clinic administrator may access this credential attachment"
                .to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }
    if role.is_clinic_staff_or_doctor()
        && stored.clinic_id.is_some()
        && stored.clinic_id == ctx.clinic_id
    {
        return Ok(());
    }
    Err(DomainError::RebacForbidden {
        detail: "You are not authorized to access this attachment".to_string(),
        break_glass_eligible: false,
        target_patient_id: None,
    })
}
