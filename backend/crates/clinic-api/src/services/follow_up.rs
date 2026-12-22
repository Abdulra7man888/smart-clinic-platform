//! Post-Visit Follow-Up Thread & AEAD-Encrypted Messaging Service (`SCR-019`, `SCR-038`, `FR-7.2`).
//!
//! Enforces strict RBAC/ReBAC, canonical `encounters FOR UPDATE` lock ordering, pure domain
//! time-window & message-count quota policy (mirrored by DB trigger `trg_01_follow_up_messages_limits`),
//! AES-256-GCM PHI encryption via `FieldCipher`, short-lived presigned attachment downloads,
//! and live WebSocket fan-out on `follow_up.{encounterId}`.

use crate::{middleware::guards::require_roles, services::realtime_events, state::AppState};
use chrono::Utc;
use clinic_domain::consultations_media::{
    follow_up::{
        compute_remaining_patient_messages, evaluate_follow_up_send_policy, FollowUpMessageView,
        FollowUpMessagesListResponse, FollowUpThreadSummaryView, SendFollowUpMessageRequest,
    },
    video::validate_chat_attachment_storage_key,
};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
    pagination::CursorPageMeta,
};
use clinic_infra::{
    db::emit_audit_log,
    repos::{
        follow_up_repo::{self, EncounterFollowUpScope, EncryptedFollowUpRow},
        rebac_repo,
    },
};
use serde_json::json;
use uuid::Uuid;

const FOLLOW_UP_ATTACHMENT_URL_TTL_SECONDS: u64 = 300;

/// `GET /doctors/me/follow-up-threads` — Doctor post-visit follow-up inbox (`SCR-038`).
pub async fn list_doctor_follow_up_threads(
    state: &AppState,
    ctx: &RequestContext,
    cursor: Option<Uuid>,
    limit: Option<i64>,
) -> Result<(Vec<FollowUpThreadSummaryView>, CursorPageMeta), DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let clinic_id = ctx.require_clinic_id()?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| DomainError::RebacForbidden {
        detail: "Doctor profile required to view follow-up inbox".to_string(),
        break_glass_eligible: false,
        target_patient_id: None,
    })?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let res = follow_up_repo::list_doctor_follow_up_threads_keyset(
        &mut tx,
        clinic_id,
        doctor_id,
        cursor,
        limit.unwrap_or(20),
    )
    .await?;
    let _ = tx.rollback().await;
    Ok(res)
}

/// `GET /encounters/{id}/follow-up-messages` — List AEAD-decrypted messages + quota & expiry.
pub async fn list_follow_up_messages(
    state: &AppState,
    ctx: &RequestContext,
    encounter_id: Uuid,
    cursor: Option<Uuid>,
    limit: Option<i64>,
) -> Result<FollowUpMessagesListResponse, DomainError> {
    let role = require_roles(
        ctx,
        &[ActorRole::Patient, ActorRole::Doctor, ActorRole::Admin],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let scope = follow_up_repo::get_encounter_follow_up_scope(&mut tx, encounter_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Encounter not found".to_string()))?;
    authorize_encounter_access(&mut tx, ctx, role, &scope).await?;

    let patient_sent = follow_up_repo::count_patient_messages(&mut tx, encounter_id).await?;
    let (rows, meta) = follow_up_repo::list_follow_up_messages_keyset(
        &mut tx,
        encounter_id,
        cursor,
        limit.unwrap_or(50),
    )
    .await?;
    let _ = tx.rollback().await;

    let mut data = Vec::with_capacity(rows.len());
    for row in rows {
        data.push(decrypt_follow_up_row(state, row).await?);
    }

    Ok(FollowUpMessagesListResponse {
        data,
        remaining_patient_messages: compute_remaining_patient_messages(
            scope.follow_up_message_limit,
            patient_sent,
        ),
        expires_at: scope.follow_up_chat_expires_at,
        meta,
    })
}

/// `POST /encounters/{id}/follow-up-messages` — Encrypt, enforce quota/window, persist & push WS.
pub async fn send_follow_up_message(
    state: &AppState,
    ctx: &RequestContext,
    encounter_id: Uuid,
    req: SendFollowUpMessageRequest,
) -> Result<FollowUpMessageView, DomainError> {
    let role = require_roles(ctx, &[ActorRole::Patient, ActorRole::Doctor])?;
    let sender_user_id = ctx.require_user_id()?;
    let (clean_body, clean_key) = req.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    // Canonical lock order: lock `encounters FOR UPDATE` before counting & inserting message.
    let scope = follow_up_repo::lock_encounter_for_follow_up(&mut tx, encounter_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Encounter not found".to_string()))?;
    authorize_encounter_access(&mut tx, ctx, role, &scope).await?;

    if let Some(ref storage_key) = clean_key {
        validate_chat_attachment_storage_key(storage_key, scope.clinic_id)?;
    }

    let patient_sent = follow_up_repo::count_patient_messages(&mut tx, encounter_id).await?;
    let remaining_after = evaluate_follow_up_send_policy(
        role,
        scope.follow_up_chat_expires_at,
        scope.follow_up_message_limit,
        patient_sent,
        Utc::now(),
    )
    .map_err(|v| v.into_domain_error())?;

    let encrypted = state.adapters.cipher.encrypt(clean_body.as_bytes(), 1)?;
    let inserted = follow_up_repo::insert_follow_up_message(
        &mut tx,
        scope.clinic_id,
        encounter_id,
        scope.patient_id,
        sender_user_id,
        role,
        &encrypted,
        1,
        clean_key.as_deref(),
    )
    .await?;

    let mut audit_ctx = ctx.clone();
    if audit_ctx.clinic_id.is_none() {
        audit_ctx.clinic_id = Some(scope.clinic_id);
    }
    emit_audit_log(
        &mut tx,
        &audit_ctx,
        "PHICreate",
        "Info",
        "FollowUpMessage",
        Some(inserted.id),
        Some(scope.patient_id),
        "Success",
        json!({
            "encounter_id": encounter_id,
            "has_attachment": clean_key.is_some(),
        }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    let download_url = match clean_key.as_deref() {
        Some(key) => Some(
            state
                .adapters
                .storage
                .presign_get(key, FOLLOW_UP_ATTACHMENT_URL_TTL_SECONDS)
                .await?,
        ),
        None => None,
    };

    let view = FollowUpMessageView {
        id: inserted.id,
        encounter_id: inserted.encounter_id,
        sender_user_id: inserted.sender_user_id,
        sender_role: inserted.sender_role,
        body: clean_body,
        attachment_download_url: download_url,
        read_at: inserted.read_at,
        sent_at: inserted.sent_at,
    };

    realtime_events::publish_follow_up_message(
        &state.realtime,
        &view,
        remaining_after,
        scope.follow_up_chat_expires_at,
        Some(ctx.request_id),
    )
    .await;

    Ok(view)
}

/// `POST /encounters/{id}/follow-up-messages/read` — Mark unread counterpart messages read & push WS.
pub async fn mark_follow_up_messages_read(
    state: &AppState,
    ctx: &RequestContext,
    encounter_id: Uuid,
) -> Result<(), DomainError> {
    let role = require_roles(ctx, &[ActorRole::Patient, ActorRole::Doctor])?;
    let reader_user_id = ctx.require_user_id()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let scope = follow_up_repo::get_encounter_follow_up_scope(&mut tx, encounter_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Encounter not found".to_string()))?;
    authorize_encounter_access(&mut tx, ctx, role, &scope).await?;

    let updated =
        follow_up_repo::mark_unread_messages_read(&mut tx, encounter_id, reader_user_id).await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    if updated > 0 {
        realtime_events::publish_follow_up_read_receipt(
            &state.realtime,
            encounter_id,
            reader_user_id,
            Utc::now(),
            Some(ctx.request_id),
        )
        .await;
    }

    Ok(())
}

async fn authorize_encounter_access(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ctx: &RequestContext,
    role: ActorRole,
    scope: &EncounterFollowUpScope,
) -> Result<(), DomainError> {
    if ctx.is_platform_admin {
        return Ok(());
    }
    let allowed = match role {
        ActorRole::Patient => match ctx.patient_id {
            Some(pid) if pid == scope.patient_id => true,
            Some(pid) => rebac_repo::patient_can_access_target(tx, pid, scope.patient_id)
                .await
                .unwrap_or(false),
            None => false,
        },
        ActorRole::Doctor => {
            ctx.clinic_ids.contains(&scope.clinic_id)
                && ctx.clinic_id.is_none_or(|cid| cid == scope.clinic_id)
                && ctx.doctor_id == Some(scope.doctor_id)
        }
        ActorRole::Admin => {
            ctx.clinic_ids.contains(&scope.clinic_id)
                && ctx.clinic_id.is_none_or(|cid| cid == scope.clinic_id)
        }
        _ => false,
    };
    if allowed {
        Ok(())
    } else {
        Err(DomainError::RebacForbidden {
            detail: "Not authorized to access this encounter follow-up thread".to_string(),
            break_glass_eligible: false,
            target_patient_id: Some(scope.patient_id),
        })
    }
}

async fn decrypt_follow_up_row(
    state: &AppState,
    row: EncryptedFollowUpRow,
) -> Result<FollowUpMessageView, DomainError> {
    let pt = state
        .adapters
        .cipher
        .decrypt(&row.body_encrypted, row.encryption_key_version)?;
    let body = String::from_utf8(pt)
        .map_err(|e| DomainError::Internal(format!("follow-up utf8 decode failed: {e}")))?;

    let attachment_download_url = match row.attachment_storage_key.as_deref() {
        Some(key) => Some(
            state
                .adapters
                .storage
                .presign_get(key, FOLLOW_UP_ATTACHMENT_URL_TTL_SECONDS)
                .await?,
        ),
        None => None,
    };

    Ok(FollowUpMessageView {
        id: row.id,
        encounter_id: row.encounter_id,
        sender_user_id: row.sender_user_id,
        sender_role: row.sender_role,
        body,
        attachment_download_url,
        read_at: row.read_at,
        sent_at: row.sent_at,
    })
}
