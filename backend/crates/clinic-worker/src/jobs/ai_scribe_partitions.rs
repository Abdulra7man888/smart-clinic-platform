//! Background Worker Job #10: `ai_ambient_scribe_and_audit_partition_maintainer`.
//! 1. Consumes `ai.scribe.transcribe` outbox events: runs consented AI transcription + SOAP draft
//!    generation outside DB locks, encrypts transcript via Cloud KMS AEAD, updates `ai_transcripts`
//!    to `DraftReady`, and inserts an in-app notification for the clinician.
//! 2. Ensures monthly `audit_logs_YYYY_MM` partitions exist 3 months ahead (NFR-2.2).

use chrono::{Datelike, NaiveDate, Utc};
use clinic_infra::adapters::AdapterRegistry;
use serde_json::Value;
use sqlx::{PgPool, Row};
use tracing::{info, warn};
use uuid::Uuid;

/// Outbox handler for `ai.scribe.transcribe`.
pub async fn handle_ai_scribe_transcribe(
    pool: &PgPool,
    adapters: &AdapterRegistry,
    event_id: Uuid,
    data: &Value,
) -> Result<(), String> {
    let transcript_id = data
        .get("ai_transcript_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| "missing ai_transcript_id in ai.scribe.transcribe payload".to_string())?;
    let video_session_id = data
        .get("video_session_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| "missing video_session_id in ai.scribe.transcribe payload".to_string())?;
    let doctor_user_id = data
        .get("doctor_user_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok());
    let clinic_id = data
        .get("clinic_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok());

    // Verify transcript is still Transcribing (skip cleanly if doctor already discarded it)
    let row = sqlx::query("SELECT status::TEXT AS status FROM ai_transcripts WHERE id = $1")
        .bind(transcript_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| format!("failed to query ai_transcript {transcript_id}: {e}"))?;
    let Some(r) = row else {
        info!(%event_id, %transcript_id, "ai_transcript missing; skipping");
        return Ok(());
    };
    let status: String = r.get("status");
    if status != "Transcribing" {
        info!(%event_id, %transcript_id, %status, "ai_transcript no longer Transcribing; skipping");
        return Ok(());
    }

    // Run AI transcription & SOAP drafting OUTSIDE any DB transaction
    let draft = match adapters
        .ai_clinical
        .transcribe_and_draft_soap(video_session_id, None)
        .await
    {
        Ok(d) => d,
        Err(err) => {
            let _ = sqlx::query(
                "UPDATE ai_transcripts SET status = 'Failed'::ai_transcript_status WHERE id = $1 AND status = 'Transcribing'::ai_transcript_status",
            )
            .bind(transcript_id)
            .execute(pool)
            .await;
            return Err(format!("AI scribe transcription failed: {err}"));
        }
    };

    let encrypted = adapters
        .cipher
        .encrypt(draft.transcript_text.as_bytes(), 1)
        .map_err(|e| format!("failed to encrypt AI transcript: {e}"))?;

    let updated = sqlx::query(
        r#"
        UPDATE ai_transcripts
        SET transcript_encrypted = $2,
            encryption_key_version = 1,
            language_detected = $3,
            draft_soap_json = $4,
            model_version = $5,
            status = 'DraftReady'::ai_transcript_status
        WHERE id = $1 AND status = 'Transcribing'::ai_transcript_status
        "#,
    )
    .bind(transcript_id)
    .bind(&encrypted)
    .bind(&draft.language_detected)
    .bind(&draft.draft_soap_json)
    .bind(&draft.model_version)
    .execute(pool)
    .await
    .map_err(|e| format!("failed to update ai_transcript {transcript_id}: {e}"))?;

    if updated.rows_affected() == 0 {
        info!(%event_id, %transcript_id, "ai_transcript discarded concurrently; skipping notification");
        return Ok(());
    }

    if let Some(doc_uid) = doctor_user_id {
        let _ = sqlx::query(
            r#"
            INSERT INTO notifications (
                clinic_id, user_id, channel, category, priority,
                title, title_ar, body, body_ar, deep_link_path,
                reference_entity_type, reference_entity_id, delivery_status, sent_at
            )
            VALUES (
                $1, $2, 'InApp'::notification_channel, 'System'::notification_category,
                'Normal'::notification_priority,
                'AI Consultation Draft Ready', 'مسودة التوثيق الذكي جاهزة',
                'Your consented clinical note draft is ready for review.',
                'مسودة الملاحظات السريرية جاهزة للمراجعة والاعتماد.',
                $3, 'AITranscript', $4, 'Delivered'::notification_delivery_status, now()
            )
            "#,
        )
        .bind(clinic_id)
        .bind(doc_uid)
        .bind(format!("/doctor/video/{video_session_id}"))
        .bind(transcript_id)
        .execute(pool)
        .await;
    }

    info!(%event_id, %transcript_id, %video_session_id, "AI Ambient Scribe draft ready");
    Ok(())
}

/// Ensures monthly `audit_logs_YYYY_MM` partitions exist for the current month + next 3 months.
/// Gracefully skips already-provisioned partitions and logs cleanly if worker role lacks DDL rights.
pub async fn maintain_audit_log_partitions(pool: &PgPool) {
    let today = Utc::now().date_naive();
    let mut year = today.year();
    let mut month = today.month();

    for _ in 0..4 {
        let Some(month_start) = NaiveDate::from_ymd_opt(year, month, 1) else {
            break;
        };
        let part_name = format!("public.audit_logs_{year:04}_{month:02}");
        let exists: bool = sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL")
            .bind(&part_name)
            .fetch_one(pool)
            .await
            .unwrap_or(false);

        if !exists {
            match sqlx::query("SELECT ensure_audit_log_partition($1)")
                .bind(month_start)
                .execute(pool)
                .await
            {
                Ok(_) => info!(%part_name, "provisioned upcoming monthly audit_logs partition"),
                Err(err) => warn!(
                    %part_name,
                    error = %err,
                    "upcoming audit_logs partition creation requires schema owner privileges"
                ),
            }
        }

        if month == 12 {
            year += 1;
            month = 1;
        } else {
            month += 1;
        }
    }
}
