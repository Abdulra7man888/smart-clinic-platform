//! Application Services for GDPR / Saudi PDPL Data Privacy Rights (`SCR-008`, `NFR-2.3`).

use crate::{middleware::guards::enforce_patient_rebac, state::AppState};
use chrono::{Duration, Utc};
use clinic_domain::{
    ehr_clinical::attachments::PresignedDownloadResponse,
    engagement_compliance::privacy::{
        CreatePrivacyRequest, PrivacyRequestListResponse, PrivacyRequestView,
    },
    shared::{auth::RequestContext, error::DomainError},
};
use clinic_infra::{db::emit_audit_log, repos::privacy_repo};
use serde_json::json;
use uuid::Uuid;

const PRIVACY_EXPORT_PRESIGN_TTL_SECS: u64 = 300;

pub async fn list_privacy_requests(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<PrivacyRequestListResponse, DomainError> {
    let user_id = ctx.require_user_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let data = privacy_repo::list_user_privacy_requests(&mut tx, user_id).await?;
    let _ = tx.rollback().await;
    Ok(PrivacyRequestListResponse { data })
}

pub async fn create_privacy_request(
    state: &AppState,
    ctx: &RequestContext,
    req: CreatePrivacyRequest,
) -> Result<PrivacyRequestView, DomainError> {
    let user_id = ctx.require_user_id()?;
    let req_type = req.validate()?;

    // Verify re-auth password outside DB lock when provided
    let password_hash = if req
        .reauth_password_or_otp
        .as_deref()
        .map(str::trim)
        .is_some_and(|s| !s.is_empty())
    {
        let mut rtx = state.db.begin_tx(ctx).await?;
        let hash = privacy_repo::fetch_user_password_hash(&mut rtx, user_id).await?;
        let _ = rtx.rollback().await;
        hash
    } else {
        None
    };

    if let Some(secret) = req
        .reauth_password_or_otp
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Some(ref hash) = password_hash {
            let ok = state
                .passwords
                .verify_password(secret, hash)
                .await
                .unwrap_or(false);
            if !ok {
                return Err(DomainError::Unauthorized(
                    "Invalid re-authentication password".to_string(),
                ));
            }
        }
    }

    let mut tx = state.db.begin_tx(ctx).await?;
    let target_patient_id = match req.patient_id {
        Some(pid) => {
            enforce_patient_rebac(state, &mut tx, ctx, pid, true).await?;
            Some(pid)
        }
        None => ctx.patient_id,
    };

    let created =
        privacy_repo::create_privacy_request(&mut tx, user_id, target_patient_id, req_type).await?;

    let audit_action = if created.request_type == "RightToErasure" {
        "ErasureRequested"
    } else {
        "PHIExport"
    };
    emit_audit_log(
        &mut tx,
        ctx,
        audit_action,
        "High",
        "DataPrivacyRequest",
        Some(created.id),
        created.patient_id,
        "Success",
        json!({ "request_type": created.request_type, "status": created.status }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(created)
}

pub async fn get_privacy_export_download_url(
    state: &AppState,
    ctx: &RequestContext,
    request_id: Uuid,
) -> Result<PresignedDownloadResponse, DomainError> {
    let user_id = ctx.require_user_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let meta = privacy_repo::get_privacy_export_meta(&mut tx, request_id, user_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Privacy request not found".to_string()))?;

    if meta.request_type != "DataExport" {
        let _ = tx.rollback().await;
        return Err(DomainError::StateMachineViolation {
            public_detail: "Only DataExport requests provide a downloadable archive".to_string(),
            internal_detail: format!("request {request_id} is {}", meta.request_type),
        });
    }
    if meta.status != "Completed" {
        let _ = tx.rollback().await;
        return Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Data export archive is not ready yet (status: {})",
                meta.status
            ),
            internal_detail: format!("request {request_id} in {}", meta.status),
        });
    }
    if let Some(exp) = meta.export_expires_at {
        if exp < Utc::now() {
            let _ = tx.rollback().await;
            return Err(DomainError::StateMachineViolation {
                public_detail:
                    "Data export archive link has expired; please submit a new export request"
                        .to_string(),
                internal_detail: format!("request {request_id} expired at {exp}"),
            });
        }
    }

    let storage_key = meta
        .export_file_storage_key
        .unwrap_or_else(|| format!("privacy-exports/{user_id}/{request_id}.zip"));
    let download_url = state
        .adapters
        .storage
        .presign_get(&storage_key, PRIVACY_EXPORT_PRESIGN_TTL_SECS)
        .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIExport",
        "High",
        "DataPrivacyRequest",
        Some(meta.id),
        meta.patient_id,
        "Success",
        json!({ "request_type": "DataExport" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(PresignedDownloadResponse {
        download_url,
        expires_at: Utc::now() + Duration::seconds(PRIVACY_EXPORT_PRESIGN_TTL_SECS as i64),
        content_type: Some("application/zip".to_string()),
    })
}
