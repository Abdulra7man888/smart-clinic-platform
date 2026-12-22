//! Focused SQL-Only Repository for `video_sessions` Lifecycle, Two-Party Recording Consents,
//! Clean End / Tech-Fail Abort & LiveKit Webhook Room Sync (`M2-S3`).

use crate::db::map_sqlx_error;
use clinic_domain::consultations_media::{
    video::RecordingConsentType,
    waiting_room::{VideoSessionStatus, VideoSessionView},
};
use clinic_domain::shared::error::DomainError;
use serde_json::Value;
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};
use std::str::FromStr;
use uuid::Uuid;

const VIDEO_SESSION_COLS: &str = r#"
    id, clinic_id, appointment_id, livekit_room_name,
    status::TEXT AS status, recording_enabled,
    patient_recording_consent_id, doctor_recording_consent_id,
    ai_scribe_enabled, started_at, ended_at, duration_seconds, abort_reason
"#;

/// Rich session row with joined appointment ownership for RBAC/ReBAC enforcement.
#[derive(Debug, Clone)]
pub struct VideoSessionScopeRow {
    pub session: VideoSessionView,
    pub patient_id: Uuid,
    pub doctor_id: Uuid,
    pub network_quality_summary: Value,
}

pub async fn get_session_scope(
    tx: &mut Transaction<'_, Postgres>,
    session_id: Uuid,
) -> Result<Option<VideoSessionScopeRow>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT vs.id, vs.clinic_id, vs.appointment_id, vs.livekit_room_name,
               vs.status::TEXT AS status, vs.recording_enabled,
               vs.patient_recording_consent_id, vs.doctor_recording_consent_id,
               vs.ai_scribe_enabled, vs.started_at, vs.ended_at, vs.duration_seconds,
               vs.abort_reason, vs.network_quality_summary,
               a.patient_id, a.doctor_id
        FROM video_sessions vs
        JOIN appointments a ON a.id = vs.appointment_id
        WHERE vs.id = $1
        "#,
    )
    .bind(session_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    row.map(row_to_scope).transpose()
}

pub async fn lock_session_for_update(
    tx: &mut Transaction<'_, Postgres>,
    session_id: Uuid,
) -> Result<Option<VideoSessionScopeRow>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT vs.id, vs.clinic_id, vs.appointment_id, vs.livekit_room_name,
               vs.status::TEXT AS status, vs.recording_enabled,
               vs.patient_recording_consent_id, vs.doctor_recording_consent_id,
               vs.ai_scribe_enabled, vs.started_at, vs.ended_at, vs.duration_seconds,
               vs.abort_reason, vs.network_quality_summary,
               a.patient_id, a.doctor_id
        FROM video_sessions vs
        JOIN appointments a ON a.id = vs.appointment_id
        WHERE vs.id = $1
        FOR UPDATE OF vs
        "#,
    )
    .bind(session_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    row.map(row_to_scope).transpose()
}

/// Guest-only lightweight session lookup (guests cannot SELECT `appointments` under RLS).
pub async fn get_video_session_raw(
    tx: &mut Transaction<'_, Postgres>,
    session_id: Uuid,
) -> Result<Option<VideoSessionView>, DomainError> {
    let sql = format!("SELECT {VIDEO_SESSION_COLS} FROM video_sessions WHERE id = $1");
    let row = sqlx::query(&sql)
        .bind(session_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.map(row_to_video_session).transpose()
}

pub async fn lookup_appointment_id_for_session(
    tx: &mut Transaction<'_, Postgres>,
    session_id: Uuid,
) -> Result<Option<Uuid>, DomainError> {
    sqlx::query_scalar::<_, Uuid>("SELECT appointment_id FROM video_sessions WHERE id = $1")
        .bind(session_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)
}

pub async fn update_video_session_status(
    tx: &mut Transaction<'_, Postgres>,
    session_id: Uuid,
    new_status: VideoSessionStatus,
) -> Result<VideoSessionView, DomainError> {
    let sql = format!(
        r#"
        UPDATE video_sessions
        SET status = $2::video_session_status,
            started_at = CASE
                WHEN $2 IN ('Active', 'AudioOnlyFallback') THEN COALESCE(started_at, now())
                ELSE started_at
            END
        WHERE id = $1
        RETURNING {VIDEO_SESSION_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(session_id)
        .bind(new_status.as_pg_str())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row_to_video_session(row)
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_session_consent_record(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    patient_id: Uuid,
    signed_by_user_id: Uuid,
    consent_type: RecordingConsentType,
    accepted: bool,
    ip_address: Option<&str>,
    user_agent: Option<&str>,
    fallback_doc_hash: &str,
) -> Result<Uuid, DomainError> {
    let tpl = sqlx::query(
        r#"
        SELECT id, version, document_hash
        FROM consent_templates
        WHERE consent_type = $1::consent_type
          AND is_active = TRUE
          AND (clinic_id = $2 OR clinic_id IS NULL)
        ORDER BY (clinic_id IS NULL) ASC, effective_from DESC
        LIMIT 1
        "#,
    )
    .bind(consent_type.as_pg_str())
    .bind(clinic_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let (template_id, version, doc_hash) = match tpl {
        Some(r) => (
            Some(r.get::<Uuid, _>("id")),
            r.get::<String, _>("version"),
            r.get::<String, _>("document_hash"),
        ),
        None => (None, "1.0".to_string(), fallback_doc_hash.to_string()),
    };

    sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO consent_records (
            clinic_id, patient_id, signed_by_user_id, consent_template_id,
            consent_type, policy_version, accepted, ip_address, user_agent, document_hash
        )
        VALUES ($1, $2, $3, $4, $5::consent_type, $6, $7, NULLIF($8, '')::inet, $9, $10)
        RETURNING id
        "#,
    )
    .bind(clinic_id)
    .bind(patient_id)
    .bind(signed_by_user_id)
    .bind(template_id)
    .bind(consent_type.as_pg_str())
    .bind(version)
    .bind(accepted)
    .bind(ip_address)
    .bind(user_agent)
    .bind(doc_hash)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

pub async fn revoke_session_consent_record(
    tx: &mut Transaction<'_, Postgres>,
    consent_id: Uuid,
) -> Result<(), DomainError> {
    sqlx::query(
        "UPDATE consent_records SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL",
    )
    .bind(consent_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn update_recording_and_scribe_consent(
    tx: &mut Transaction<'_, Postgres>,
    session_id: Uuid,
    recording_enabled: bool,
    patient_recording_consent_id: Option<Uuid>,
    doctor_recording_consent_id: Option<Uuid>,
    ai_scribe_enabled: bool,
    network_quality_summary: &Value,
) -> Result<VideoSessionView, DomainError> {
    let sql = format!(
        r#"
        UPDATE video_sessions
        SET recording_enabled = $2,
            patient_recording_consent_id = $3,
            doctor_recording_consent_id = $4,
            ai_scribe_enabled = $5,
            network_quality_summary = $6
        WHERE id = $1
        RETURNING {VIDEO_SESSION_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(session_id)
        .bind(recording_enabled)
        .bind(patient_recording_consent_id)
        .bind(doctor_recording_consent_id)
        .bind(ai_scribe_enabled)
        .bind(network_quality_summary)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row_to_video_session(row)
}

pub async fn end_video_session(
    tx: &mut Transaction<'_, Postgres>,
    session_id: Uuid,
) -> Result<VideoSessionView, DomainError> {
    let sql = format!(
        r#"
        UPDATE video_sessions
        SET status = 'Ended'::video_session_status,
            ended_at = COALESCE(ended_at, now()),
            duration_seconds = COALESCE(
                duration_seconds,
                GREATEST(0, EXTRACT(EPOCH FROM (now() - COALESCE(started_at, created_at)))::INT)
            )
        WHERE id = $1
        RETURNING {VIDEO_SESSION_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(session_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    sqlx::query(
        "UPDATE session_participants SET left_at = COALESCE(left_at, now()) WHERE video_session_id = $1 AND left_at IS NULL",
    )
    .bind(session_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let session = row_to_video_session(row)?;

    // Open the 7-day post-visit follow-up chat window once the live consultation finishes.
    sqlx::query(
        r#"
        UPDATE encounters
        SET follow_up_chat_expires_at = COALESCE(follow_up_chat_expires_at, now() + INTERVAL '7 days')
        WHERE appointment_id = $1
        "#,
    )
    .bind(session.appointment_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(session)
}

pub async fn abort_video_session(
    tx: &mut Transaction<'_, Postgres>,
    session_id: Uuid,
    appointment_id: Uuid,
    cancelled_by_user_id: Uuid,
    abort_reason: &str,
    network_quality_summary: &Value,
) -> Result<VideoSessionView, DomainError> {
    sqlx::query(
        r#"
        UPDATE appointments
        SET status = 'Cancelled'::appointment_status,
            cancelled_at = COALESCE(cancelled_at, now()),
            cancelled_by_user_id = COALESCE(cancelled_by_user_id, $3),
            cancellation_reason = $2,
            is_late_cancellation = FALSE
        WHERE id = $1 AND status = 'InProgress'::appointment_status
        "#,
    )
    .bind(appointment_id)
    .bind(abort_reason)
    .bind(cancelled_by_user_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    sqlx::query(
        r#"
        UPDATE encounters
        SET status = 'Cancelled'::encounter_status,
            ended_at = COALESCE(ended_at, now())
        WHERE appointment_id = $1 AND status = 'Open'::encounter_status
        "#,
    )
    .bind(appointment_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let sql = format!(
        r#"
        UPDATE video_sessions
        SET status = 'AbortedTechFail'::video_session_status,
            ended_at = COALESCE(ended_at, now()),
            duration_seconds = COALESCE(
                duration_seconds,
                GREATEST(0, EXTRACT(EPOCH FROM (now() - COALESCE(started_at, created_at)))::INT)
            ),
            abort_reason = $2,
            network_quality_summary = $3
        WHERE id = $1
        RETURNING {VIDEO_SESSION_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(session_id)
        .bind(abort_reason)
        .bind(network_quality_summary)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    sqlx::query(
        "UPDATE session_participants SET left_at = COALESCE(left_at, now()) WHERE video_session_id = $1 AND left_at IS NULL",
    )
    .bind(session_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let session = row_to_video_session(row)?;
    Ok(session)
}

pub async fn find_session_by_room_name_for_update(
    tx: &mut Transaction<'_, Postgres>,
    livekit_room_name: &str,
) -> Result<Option<VideoSessionView>, DomainError> {
    let sql = format!(
        "SELECT {VIDEO_SESSION_COLS} FROM video_sessions WHERE livekit_room_name = $1 FOR UPDATE"
    );
    let row = sqlx::query(&sql)
        .bind(livekit_room_name)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.map(row_to_video_session).transpose()
}

pub async fn apply_webhook_room_started(
    tx: &mut Transaction<'_, Postgres>,
    session_id: Uuid,
    room_sid: Option<&str>,
) -> Result<VideoSessionView, DomainError> {
    let sql = format!(
        r#"
        UPDATE video_sessions
        SET livekit_room_sid = COALESCE($2, livekit_room_sid),
            status = CASE
                WHEN status = 'Initializing'::video_session_status THEN 'Active'::video_session_status
                ELSE status
            END,
            started_at = COALESCE(started_at, now())
        WHERE id = $1
        RETURNING {VIDEO_SESSION_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(session_id)
        .bind(room_sid)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row_to_video_session(row)
}

pub async fn apply_webhook_egress_storage_key(
    tx: &mut Transaction<'_, Postgres>,
    session_id: Uuid,
    storage_key: &str,
) -> Result<(), DomainError> {
    sqlx::query("UPDATE video_sessions SET recording_storage_key = $2 WHERE id = $1")
        .bind(session_id)
        .bind(storage_key)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(())
}

fn row_to_scope(r: PgRow) -> Result<VideoSessionScopeRow, DomainError> {
    let patient_id: Uuid = r.get("patient_id");
    let doctor_id: Uuid = r.get("doctor_id");
    let network_quality_summary: Value = r.get("network_quality_summary");
    let session = row_to_video_session(r)?;
    Ok(VideoSessionScopeRow {
        session,
        patient_id,
        doctor_id,
        network_quality_summary,
    })
}

fn row_to_video_session(r: PgRow) -> Result<VideoSessionView, DomainError> {
    let status_raw: String = r.get("status");
    Ok(VideoSessionView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        appointment_id: r.get("appointment_id"),
        livekit_room_name: r.get("livekit_room_name"),
        status: VideoSessionStatus::from_str(&status_raw)?,
        recording_enabled: r.get("recording_enabled"),
        patient_recording_consent_id: r.get("patient_recording_consent_id"),
        doctor_recording_consent_id: r.get("doctor_recording_consent_id"),
        ai_scribe_enabled: r.get("ai_scribe_enabled"),
        started_at: r.get("started_at"),
        ended_at: r.get("ended_at"),
        duration_seconds: r.get("duration_seconds"),
        abort_reason: r.get("abort_reason"),
    })
}
