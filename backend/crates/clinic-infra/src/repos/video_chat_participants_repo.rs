//! Focused SQL-Only Repository for `session_participants` (authenticated + guest invites)
//! and AEAD-Encrypted In-Call `chat_messages` (`M2-S3`).

use crate::db::map_sqlx_error;
use chrono::{DateTime, Utc};
use clinic_domain::consultations_media::{
    video::{ChatMessageType, ConnectionMode, ParticipantRole, SessionParticipantView},
    waiting_room::VideoSessionStatus,
};
use clinic_domain::shared::{error::DomainError, pagination::CursorPageMeta};
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};
use std::str::FromStr;
use uuid::Uuid;

const PARTICIPANT_COLS: &str = r#"
    id, video_session_id, user_id, participant_role::TEXT AS participant_role,
    display_name, livekit_identity, connection_mode, joined_at, left_at
"#;

/// Raw encrypted chat row returned from PostgreSQL for service-layer AEAD decryption.
#[derive(Debug, Clone)]
pub struct EncryptedChatRow {
    pub id: Uuid,
    pub video_session_id: Uuid,
    pub sender_user_id: Option<Uuid>,
    pub sender_participant_id: Option<Uuid>,
    pub message_type: ChatMessageType,
    pub body_encrypted: Option<Vec<u8>>,
    pub encryption_key_version: i16,
    pub attachment_storage_key: Option<String>,
    pub attachment_filename: Option<String>,
    pub attachment_mime_type: Option<String>,
    pub attachment_size_bytes: Option<i64>,
    pub sent_at: DateTime<Utc>,
}

/// Non-PHI row returned by `SECURITY DEFINER` function `resolve_guest_invite(token_hash)`.
#[derive(Debug, Clone)]
pub struct ResolvedGuestInviteRow {
    pub participant_id: Uuid,
    pub clinic_id: Uuid,
    pub video_session_id: Uuid,
    pub participant_role: ParticipantRole,
    pub display_name: String,
    pub invite_expires_at: Option<DateTime<Utc>>,
    pub session_status: VideoSessionStatus,
    pub clinic_name: String,
    pub doctor_display_name: String,
}

pub async fn find_participant_by_user(
    tx: &mut Transaction<'_, Postgres>,
    video_session_id: Uuid,
    user_id: Uuid,
) -> Result<Option<SessionParticipantView>, DomainError> {
    let sql = format!(
        "SELECT {PARTICIPANT_COLS} FROM session_participants WHERE video_session_id = $1 AND user_id = $2 ORDER BY created_at ASC LIMIT 1"
    );
    let row = sqlx::query(&sql)
        .bind(video_session_id)
        .bind(user_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.map(row_to_participant).transpose()
}

pub async fn find_participant_by_id(
    tx: &mut Transaction<'_, Postgres>,
    video_session_id: Uuid,
    participant_id: Uuid,
) -> Result<Option<SessionParticipantView>, DomainError> {
    let sql = format!(
        "SELECT {PARTICIPANT_COLS} FROM session_participants WHERE video_session_id = $1 AND id = $2"
    );
    let row = sqlx::query(&sql)
        .bind(video_session_id)
        .bind(participant_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.map(row_to_participant).transpose()
}

pub async fn upsert_authenticated_participant(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    video_session_id: Uuid,
    user_id: Uuid,
    role: ParticipantRole,
    display_name: &str,
    livekit_identity: &str,
) -> Result<SessionParticipantView, DomainError> {
    let sql = format!(
        r#"
        INSERT INTO session_participants (
            clinic_id, video_session_id, user_id, participant_role,
            display_name, livekit_identity, connection_mode, joined_at
        )
        VALUES ($1, $2, $3, $4::participant_role, $5, $6, 'Video', now())
        ON CONFLICT (video_session_id, livekit_identity) DO UPDATE
        SET display_name = EXCLUDED.display_name,
            joined_at = COALESCE(session_participants.joined_at, now()),
            left_at = NULL
        RETURNING {PARTICIPANT_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(video_session_id)
        .bind(user_id)
        .bind(role.as_pg_str())
        .bind(display_name)
        .bind(livekit_identity)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row_to_participant(row)
}

pub async fn mark_participant_joined(
    tx: &mut Transaction<'_, Postgres>,
    participant_id: Uuid,
) -> Result<SessionParticipantView, DomainError> {
    let sql = format!(
        "UPDATE session_participants SET joined_at = COALESCE(joined_at, now()), left_at = NULL WHERE id = $1 RETURNING {PARTICIPANT_COLS}"
    );
    let row = sqlx::query(&sql)
        .bind(participant_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row_to_participant(row)
}

pub async fn update_participant_mode(
    tx: &mut Transaction<'_, Postgres>,
    participant_id: Uuid,
    mode: ConnectionMode,
) -> Result<SessionParticipantView, DomainError> {
    let sql = format!(
        "UPDATE session_participants SET connection_mode = $2 WHERE id = $1 RETURNING {PARTICIPANT_COLS}"
    );
    let row = sqlx::query(&sql)
        .bind(participant_id)
        .bind(mode.as_pg_str())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row_to_participant(row)
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_guest_invite_participant(
    tx: &mut Transaction<'_, Postgres>,
    participant_id: Uuid,
    clinic_id: Uuid,
    video_session_id: Uuid,
    role: ParticipantRole,
    display_name: &str,
    invite_token_hash: &str,
    invite_expires_at: DateTime<Utc>,
    invited_by_user_id: Uuid,
) -> Result<SessionParticipantView, DomainError> {
    let livekit_identity = format!("guest:{participant_id}");
    let sql = format!(
        r#"
        INSERT INTO session_participants (
            id, clinic_id, video_session_id, user_id, participant_role,
            display_name, invite_token_hash, invite_expires_at,
            invited_by_user_id, livekit_identity, connection_mode
        )
        VALUES ($1, $2, $3, NULL, $4::participant_role, $5, $6, $7, $8, $9, 'Video')
        RETURNING {PARTICIPANT_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(participant_id)
        .bind(clinic_id)
        .bind(video_session_id)
        .bind(role.as_pg_str())
        .bind(display_name)
        .bind(invite_token_hash)
        .bind(invite_expires_at)
        .bind(invited_by_user_id)
        .bind(&livekit_identity)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row_to_participant(row)
}

pub async fn resolve_guest_invite_by_hash(
    tx: &mut Transaction<'_, Postgres>,
    invite_token_hash: &str,
) -> Result<Option<ResolvedGuestInviteRow>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT participant_id, clinic_id, video_session_id,
               participant_role::TEXT AS participant_role,
               display_name, invite_expires_at,
               session_status::TEXT AS session_status,
               clinic_name, doctor_display_name
        FROM resolve_guest_invite($1)
        "#,
    )
    .bind(invite_token_hash)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    match row {
        None => Ok(None),
        Some(r) => {
            let role_raw: String = r.get("participant_role");
            let status_raw: String = r.get("session_status");
            Ok(Some(ResolvedGuestInviteRow {
                participant_id: r.get("participant_id"),
                clinic_id: r.get("clinic_id"),
                video_session_id: r.get("video_session_id"),
                participant_role: ParticipantRole::from_str(&role_raw)?,
                display_name: r.get("display_name"),
                invite_expires_at: r.get("invite_expires_at"),
                session_status: VideoSessionStatus::from_str(&status_raw)?,
                clinic_name: r.get("clinic_name"),
                doctor_display_name: r.get("doctor_display_name"),
            }))
        }
    }
}

pub async fn mark_guest_joined(
    tx: &mut Transaction<'_, Postgres>,
    participant_id: Uuid,
    display_name: &str,
    mode: ConnectionMode,
) -> Result<SessionParticipantView, DomainError> {
    let sql = format!(
        r#"
        UPDATE session_participants
        SET display_name = $2,
            connection_mode = $3,
            guest_privacy_consent_accepted_at = COALESCE(guest_privacy_consent_accepted_at, now()),
            joined_at = COALESCE(joined_at, now()),
            left_at = NULL
        WHERE id = $1
        RETURNING {PARTICIPANT_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(participant_id)
        .bind(display_name)
        .bind(mode.as_pg_str())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row_to_participant(row)
}

pub async fn apply_webhook_participant_presence(
    tx: &mut Transaction<'_, Postgres>,
    video_session_id: Uuid,
    livekit_identity: &str,
    joined: bool,
) -> Result<Option<SessionParticipantView>, DomainError> {
    let sql = if joined {
        format!(
            "UPDATE session_participants SET joined_at = COALESCE(joined_at, now()), left_at = NULL WHERE video_session_id = $1 AND livekit_identity = $2 RETURNING {PARTICIPANT_COLS}"
        )
    } else {
        format!(
            "UPDATE session_participants SET left_at = now() WHERE video_session_id = $1 AND livekit_identity = $2 RETURNING {PARTICIPANT_COLS}"
        )
    };
    let row = sqlx::query(&sql)
        .bind(video_session_id)
        .bind(livekit_identity)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.map(row_to_participant).transpose()
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_chat_message(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    video_session_id: Uuid,
    sender_user_id: Option<Uuid>,
    sender_participant_id: Option<Uuid>,
    message_type: ChatMessageType,
    body_encrypted: Option<&[u8]>,
    encryption_key_version: i16,
    attachment_storage_key: Option<&str>,
    attachment_filename: Option<&str>,
    attachment_mime_type: Option<&str>,
    attachment_size_bytes: Option<i64>,
) -> Result<EncryptedChatRow, DomainError> {
    let row = sqlx::query(
        r#"
        INSERT INTO chat_messages (
            clinic_id, video_session_id, sender_user_id, sender_participant_id,
            message_type, body_encrypted, encryption_key_version,
            attachment_storage_key, attachment_filename, attachment_mime_type,
            attachment_size_bytes
        )
        VALUES ($1, $2, $3, $4, $5::chat_message_type, $6, $7, $8, $9, $10, $11)
        RETURNING id, video_session_id, sender_user_id, sender_participant_id,
                  message_type::TEXT AS message_type, body_encrypted, encryption_key_version,
                  attachment_storage_key, attachment_filename, attachment_mime_type,
                  attachment_size_bytes, sent_at
        "#,
    )
    .bind(clinic_id)
    .bind(video_session_id)
    .bind(sender_user_id)
    .bind(sender_participant_id)
    .bind(message_type.as_pg_str())
    .bind(body_encrypted)
    .bind(encryption_key_version)
    .bind(attachment_storage_key)
    .bind(attachment_filename)
    .bind(attachment_mime_type)
    .bind(attachment_size_bytes)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    row_to_encrypted_chat(row)
}

/// Keyset cursor pagination on time-ordered UUIDv7 `chat_messages.id` (`O(log N + k)` time, `O(k)` space).
pub async fn list_chat_messages_keyset(
    tx: &mut Transaction<'_, Postgres>,
    video_session_id: Uuid,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<EncryptedChatRow>, CursorPageMeta), DomainError> {
    let clamped = limit.clamp(1, 100);
    let fetch_limit = clamped + 1;
    let rows = sqlx::query(
        r#"
        SELECT id, video_session_id, sender_user_id, sender_participant_id,
               message_type::TEXT AS message_type, body_encrypted, encryption_key_version,
               attachment_storage_key, attachment_filename, attachment_mime_type,
               attachment_size_bytes, sent_at
        FROM chat_messages
        WHERE video_session_id = $1
          AND ($2::uuid IS NULL OR id < $2)
        ORDER BY id DESC
        LIMIT $3
        "#,
    )
    .bind(video_session_id)
    .bind(cursor)
    .bind(fetch_limit)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let mut items = Vec::with_capacity(rows.len());
    for r in rows {
        items.push(row_to_encrypted_chat(r)?);
    }
    let meta = CursorPageMeta::from_items(&mut items, clamped, |r| r.id);
    Ok((items, meta))
}

fn row_to_participant(r: PgRow) -> Result<SessionParticipantView, DomainError> {
    let role_raw: String = r.get("participant_role");
    let mode_raw: String = r.get("connection_mode");
    Ok(SessionParticipantView {
        id: r.get("id"),
        video_session_id: r.get("video_session_id"),
        user_id: r.get("user_id"),
        participant_role: ParticipantRole::from_str(&role_raw)?,
        display_name: r.get("display_name"),
        livekit_identity: r.get("livekit_identity"),
        connection_mode: ConnectionMode::from_str(&mode_raw)?,
        joined_at: r.get("joined_at"),
        left_at: r.get("left_at"),
    })
}

fn row_to_encrypted_chat(r: PgRow) -> Result<EncryptedChatRow, DomainError> {
    let msg_raw: String = r.get("message_type");
    Ok(EncryptedChatRow {
        id: r.get("id"),
        video_session_id: r.get("video_session_id"),
        sender_user_id: r.get("sender_user_id"),
        sender_participant_id: r.get("sender_participant_id"),
        message_type: ChatMessageType::from_str(&msg_raw)?,
        body_encrypted: r.get("body_encrypted"),
        encryption_key_version: r.get("encryption_key_version"),
        attachment_storage_key: r.get("attachment_storage_key"),
        attachment_filename: r.get("attachment_filename"),
        attachment_mime_type: r.get("attachment_mime_type"),
        attachment_size_bytes: r.get("attachment_size_bytes"),
        sent_at: r.get("sent_at"),
    })
}
