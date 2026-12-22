//! AEAD-Encrypted In-Call Chat Service (`GET/POST /video-sessions/{id}/chat`, `M2-S3`).
//! Encrypts PHI chat bodies with `FieldCipher` before persistence and decrypts on read,
//! supports keyset UUIDv7 cursor pagination (`O(log N + k)`), presigns file attachments,
//! and broadcasts real-time `video_session.chat_message` events over `/ws/v1`.

use crate::{
    middleware::guards::require_roles,
    services::{
        realtime_events,
        video_sessions::{
            ensure_guest_session_match, ensure_session_not_terminal, load_and_authorize_scope,
            resolve_or_ensure_user_participant,
        },
    },
    state::AppState,
};
use clinic_domain::consultations_media::video::{
    validate_chat_attachment_storage_key, ChatMessageView, SendChatMessageRequest,
};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
    pagination::CursorPageMeta,
};
use clinic_infra::repos::{
    video_chat_participants_repo::{self, EncryptedChatRow},
    video_session_repo,
};
use uuid::Uuid;

const CHAT_ATTACHMENT_URL_TTL_SECONDS: u64 = 300;

/// `GET /video-sessions/{id}/chat` — Fetch AEAD-decrypted in-call chat & shared file history.
pub async fn list_chat_messages(
    state: &AppState,
    ctx: &RequestContext,
    session_id: Uuid,
    cursor: Option<Uuid>,
    limit: Option<i64>,
) -> Result<(Vec<ChatMessageView>, CursorPageMeta), DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Doctor,
            ActorRole::Admin,
            ActorRole::Guest,
        ],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    if role == ActorRole::Guest {
        ensure_guest_session_match(ctx, session_id)?;
        let _ = video_session_repo::get_video_session_raw(&mut tx, session_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Video session not found".to_string()))?;
    } else {
        let _ = load_and_authorize_scope(&mut tx, ctx, role, session_id, false).await?;
    }

    let (rows, meta) = video_chat_participants_repo::list_chat_messages_keyset(
        &mut tx,
        session_id,
        cursor,
        limit.unwrap_or(50),
    )
    .await?;
    let _ = tx.rollback().await;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(decrypt_chat_row(state, row).await?);
    }
    Ok((out, meta))
}

/// `POST /video-sessions/{id}/chat` — Encrypt & persist in-call text/file message and broadcast via `/ws/v1`.
pub async fn send_chat_message(
    state: &AppState,
    ctx: &RequestContext,
    session_id: Uuid,
    req: SendChatMessageRequest,
) -> Result<ChatMessageView, DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Doctor,
            ActorRole::Admin,
            ActorRole::Guest,
        ],
    )?;
    let (clean_body, clean_key) = req.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let (clinic_id, sender_participant) = if role == ActorRole::Guest {
        ensure_guest_session_match(ctx, session_id)?;
        let session = video_session_repo::get_video_session_raw(&mut tx, session_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Video session not found".to_string()))?;
        ensure_session_not_terminal(&session)?;
        let pid = ctx.participant_id.ok_or_else(|| {
            DomainError::Unauthorized("Guest token missing participant identity".to_string())
        })?;
        let part = video_chat_participants_repo::find_participant_by_id(&mut tx, session_id, pid)
            .await?
            .ok_or_else(|| DomainError::NotFound("Guest participant not found".to_string()))?;
        (session.clinic_id, part)
    } else {
        let scope = load_and_authorize_scope(&mut tx, ctx, role, session_id, false).await?;
        ensure_session_not_terminal(&scope.session)?;
        let user_id = ctx.require_user_id()?;
        let part = resolve_or_ensure_user_participant(&mut tx, &scope, role, user_id).await?;
        (scope.session.clinic_id, part)
    };

    if let Some(ref storage_key) = clean_key {
        validate_chat_attachment_storage_key(storage_key, clinic_id)?;
    }

    let encrypted = match clean_body.as_deref() {
        Some(text) => Some(state.adapters.cipher.encrypt(text.as_bytes(), 1)?),
        None => None,
    };

    let inserted = video_chat_participants_repo::insert_chat_message(
        &mut tx,
        clinic_id,
        session_id,
        ctx.user_id,
        Some(sender_participant.id),
        req.message_type,
        encrypted.as_deref(),
        1,
        clean_key.as_deref(),
        req.attachment_filename.as_deref(),
        req.attachment_mime_type.as_deref(),
        req.attachment_size_bytes,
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
                .presign_get(key, CHAT_ATTACHMENT_URL_TTL_SECONDS)
                .await?,
        ),
        None => None,
    };

    let view = ChatMessageView {
        id: inserted.id,
        video_session_id: inserted.video_session_id,
        sender_user_id: inserted.sender_user_id,
        sender_participant_id: inserted.sender_participant_id,
        message_type: inserted.message_type,
        body: clean_body,
        attachment_filename: inserted.attachment_filename,
        attachment_mime_type: inserted.attachment_mime_type,
        attachment_size_bytes: inserted.attachment_size_bytes,
        attachment_download_url: download_url,
        sent_at: inserted.sent_at,
    };

    realtime_events::publish_in_call_chat_message(
        &state.realtime,
        &view,
        &sender_participant.display_name,
        sender_participant.participant_role,
        Some(ctx.request_id),
    )
    .await;

    Ok(view)
}

async fn decrypt_chat_row(
    state: &AppState,
    row: EncryptedChatRow,
) -> Result<ChatMessageView, DomainError> {
    let body = match row.body_encrypted.as_deref() {
        Some(ct) => {
            let pt = state
                .adapters
                .cipher
                .decrypt(ct, row.encryption_key_version)?;
            Some(
                String::from_utf8(pt)
                    .map_err(|e| DomainError::Internal(format!("chat utf8 decode failed: {e}")))?,
            )
        }
        None => None,
    };
    let download_url = match row.attachment_storage_key.as_deref() {
        Some(key) => Some(
            state
                .adapters
                .storage
                .presign_get(key, CHAT_ATTACHMENT_URL_TTL_SECONDS)
                .await?,
        ),
        None => None,
    };
    Ok(ChatMessageView {
        id: row.id,
        video_session_id: row.video_session_id,
        sender_user_id: row.sender_user_id,
        sender_participant_id: row.sender_participant_id,
        message_type: row.message_type,
        body,
        attachment_filename: row.attachment_filename,
        attachment_mime_type: row.attachment_mime_type,
        attachment_size_bytes: row.attachment_size_bytes,
        attachment_download_url: download_url,
        sent_at: row.sent_at,
    })
}
