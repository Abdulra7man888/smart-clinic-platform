//! SQL Repository for Consented AI Ambient Scribe Transcripts (`SCR-031`, `FR-7.3`).
//! Strictly verifies two distinct active `AIScribe` consents (assigned Doctor + Patient/Guardian)
//! matching `trg_01_ai_transcripts_consent` and `chk_ai_transcripts_payload_ready`.

use crate::adapters::FieldCipher;
use crate::db::map_sqlx_error;
use clinic_domain::engagement_compliance::engagement::{AiTranscriptStatus, AiTranscriptView};
use clinic_domain::shared::error::DomainError;
use sqlx::{Postgres, Row, Transaction};
use std::str::FromStr;
use uuid::Uuid;

const TRANSCRIPT_COLS: &str = r#"
    id, video_session_id, language_detected, draft_soap_json,
    status::TEXT AS status, model_version
"#;

pub struct StartedAiScribe {
    pub transcript: AiTranscriptView,
    pub patient_id: Uuid,
    pub needs_transcription: bool,
}

async fn resolve_two_party_ai_consents(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    patient_id: Uuid,
    doctor_user_id: Uuid,
    video_session_id: Uuid,
) -> Result<(Uuid, Uuid), DomainError> {
    let doctor_consent_id: Option<Uuid> = sqlx::query_scalar(
        r#"
        SELECT id FROM consent_records
        WHERE patient_id = $1
          AND clinic_id = $2
          AND signed_by_user_id = $3
          AND consent_type = 'AIScribe'::consent_type
          AND accepted = TRUE
          AND revoked_at IS NULL
        ORDER BY signed_at DESC
        LIMIT 1
        "#,
    )
    .bind(patient_id)
    .bind(clinic_id)
    .bind(doctor_user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    // Strictly verify patient/guardian role (`u.role = 'Patient'`) so another clinician cannot satisfy patient consent
    let patient_consent_id: Option<Uuid> = sqlx::query_scalar(
        r#"
        SELECT cr.id
        FROM consent_records cr
        JOIN users u ON u.id = cr.signed_by_user_id
        WHERE cr.patient_id = $1
          AND cr.clinic_id = $2
          AND u.role = 'Patient'::user_role
          AND cr.consent_type = 'AIScribe'::consent_type
          AND cr.accepted = TRUE
          AND cr.revoked_at IS NULL
        ORDER BY cr.signed_at DESC
        LIMIT 1
        "#,
    )
    .bind(patient_id)
    .bind(clinic_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    match (patient_consent_id, doctor_consent_id) {
        (Some(pat_cid), Some(doc_cid)) if pat_cid != doc_cid => Ok((pat_cid, doc_cid)),
        _ => Err(DomainError::StateMachineViolation {
            public_detail:
                "Two-party AI Scribe consent from both patient and doctor is required before starting (FR-7.3)"
                    .to_string(),
            internal_detail: format!(
                "missing active AIScribe consent on video_session {video_session_id} (patient={patient_consent_id:?}, doctor={doctor_consent_id:?})"
            ),
        }),
    }
}

/// Starts (or idempotently returns / restarts) AI Ambient Scribe for a live video session.
/// Always re-verifies active unrevoked two-party `AIScribe` consents before starting or restarting.
pub async fn start_ai_scribe(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    doctor_user_id: Uuid,
    video_session_id: Uuid,
) -> Result<StartedAiScribe, DomainError> {
    let sess = sqlx::query(
        r#"
        SELECT vs.id, vs.status::TEXT AS status, a.patient_id, d.user_id AS doctor_user_id
        FROM video_sessions vs
        JOIN appointments a ON a.id = vs.appointment_id
        JOIN doctors d ON d.id = a.doctor_id
        WHERE vs.id = $1 AND vs.clinic_id = $2
        FOR UPDATE OF vs
        "#,
    )
    .bind(video_session_id)
    .bind(clinic_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Video session not found in active clinic".to_string()))?;

    let sess_status: String = sess.get("status");
    if sess_status == "Aborted" {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Cannot start AI Ambient Scribe on an aborted video session".to_string(),
            internal_detail: format!("video_session {video_session_id} is Aborted"),
        });
    }
    let patient_id: Uuid = sess.get("patient_id");
    let session_doctor_user_id: Uuid = sess.get("doctor_user_id");
    if session_doctor_user_id != doctor_user_id {
        return Err(DomainError::RebacForbidden {
            detail: "Only the assigned consultation physician may start AI Ambient Scribe"
                .to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }

    let existing_sql = format!(
        "SELECT {TRANSCRIPT_COLS} FROM ai_transcripts WHERE video_session_id = $1 AND clinic_id = $2 FOR UPDATE"
    );
    if let Some(ex_row) = sqlx::query(&existing_sql)
        .bind(video_session_id)
        .bind(clinic_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    {
        let existing = row_to_transcript(ex_row);
        let st = AiTranscriptStatus::from_str(&existing.status)?;
        if matches!(
            st,
            AiTranscriptStatus::Transcribing
                | AiTranscriptStatus::DraftReady
                | AiTranscriptStatus::AppliedToNote
        ) {
            return Ok(StartedAiScribe {
                transcript: existing,
                patient_id,
                needs_transcription: false,
            });
        }
        // Failed or Discarded -> re-verify active consents before restarting!
        let (pat_cid, doc_cid) = resolve_two_party_ai_consents(
            tx,
            clinic_id,
            patient_id,
            doctor_user_id,
            video_session_id,
        )
        .await?;
        let restart_sql = format!(
            r#"
            UPDATE ai_transcripts
            SET status = 'Transcribing'::ai_transcript_status,
                patient_consent_id = $2,
                doctor_consent_id = $3,
                transcript_encrypted = NULL,
                draft_soap_json = NULL,
                language_detected = NULL,
                model_version = NULL
            WHERE id = $1
            RETURNING {TRANSCRIPT_COLS}
            "#
        );
        let restarted = sqlx::query(&restart_sql)
            .bind(existing.id)
            .bind(pat_cid)
            .bind(doc_cid)
            .fetch_one(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
        sqlx::query("UPDATE video_sessions SET ai_scribe_enabled = TRUE WHERE id = $1")
            .bind(video_session_id)
            .execute(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
        return Ok(StartedAiScribe {
            transcript: row_to_transcript(restarted),
            patient_id,
            needs_transcription: true,
        });
    }

    let (pat_cid, doc_cid) =
        resolve_two_party_ai_consents(tx, clinic_id, patient_id, doctor_user_id, video_session_id)
            .await?;

    let sql = format!(
        r#"
        INSERT INTO ai_transcripts (
            clinic_id, video_session_id, patient_consent_id, doctor_consent_id,
            transcript_encrypted, encryption_key_version, status
        )
        VALUES ($1, $2, $3, $4, NULL, 1, 'Transcribing'::ai_transcript_status)
        RETURNING {TRANSCRIPT_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(video_session_id)
        .bind(pat_cid)
        .bind(doc_cid)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    sqlx::query("UPDATE video_sessions SET ai_scribe_enabled = TRUE WHERE id = $1")
        .bind(video_session_id)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok(StartedAiScribe {
        transcript: row_to_transcript(row),
        patient_id,
        needs_transcription: true,
    })
}

pub async fn get_ai_transcript(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    video_session_id: Uuid,
    caller_user_id: Uuid,
    is_admin: bool,
) -> Result<Option<AiTranscriptView>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT t.id, t.video_session_id, t.language_detected, t.draft_soap_json,
               t.status::TEXT AS status, t.model_version, d.user_id AS doctor_user_id
        FROM ai_transcripts t
        JOIN video_sessions vs ON vs.id = t.video_session_id
        JOIN appointments a ON a.id = vs.appointment_id
        JOIN doctors d ON d.id = a.doctor_id
        WHERE t.video_session_id = $1 AND t.clinic_id = $2
        "#,
    )
    .bind(video_session_id)
    .bind(clinic_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let Some(r) = row else {
        return Ok(None);
    };
    let doc_uid: Uuid = r.get("doctor_user_id");
    if !is_admin && doc_uid != caller_user_id {
        return Err(DomainError::RebacForbidden {
            detail: "Only the assigned consultation physician may access this AI transcript"
                .to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }
    Ok(Some(row_to_transcript(r)))
}

/// Discards an AI SOAP draft (assigned physician only; scrubs `draft_soap_json` and replaces
/// encrypted transcript with KMS-encrypted discard marker to preserve `chk_ai_transcripts_payload_ready`).
pub async fn discard_ai_transcript(
    tx: &mut Transaction<'_, Postgres>,
    cipher: &dyn FieldCipher,
    clinic_id: Uuid,
    doctor_user_id: Uuid,
    video_session_id: Uuid,
) -> Result<(AiTranscriptView, Uuid), DomainError> {
    let cur = sqlx::query(
        r#"
        SELECT t.id, t.status::TEXT AS status, a.patient_id, d.user_id AS doctor_user_id
        FROM ai_transcripts t
        JOIN video_sessions vs ON vs.id = t.video_session_id
        JOIN appointments a ON a.id = vs.appointment_id
        JOIN doctors d ON d.id = a.doctor_id
        WHERE t.video_session_id = $1 AND t.clinic_id = $2
        FOR UPDATE OF t
        "#,
    )
    .bind(video_session_id)
    .bind(clinic_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| {
        DomainError::NotFound("AI transcript not found for video session".to_string())
    })?;

    let owner_uid: Uuid = cur.get("doctor_user_id");
    if owner_uid != doctor_user_id {
        return Err(DomainError::RebacForbidden {
            detail: "Only the assigned consultation physician may discard this AI draft"
                .to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }
    let id: Uuid = cur.get("id");
    let patient_id: Uuid = cur.get("patient_id");
    let status = AiTranscriptStatus::from_str(&cur.get::<String, _>("status"))?;
    if status == AiTranscriptStatus::Discarded {
        let sql = format!("SELECT {TRANSCRIPT_COLS} FROM ai_transcripts WHERE id = $1");
        let row = sqlx::query(&sql)
            .bind(id)
            .fetch_one(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
        return Ok((row_to_transcript(row), patient_id));
    }
    if !status.can_discard() {
        return Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Cannot discard AI transcript in {} status",
                status.as_pg_str()
            ),
            internal_detail: format!("ai_transcript {id} in {status:?}"),
        });
    }

    let discarded_ct = cipher.encrypt(b"[DISCARDED]", 1)?;
    let sql = format!(
        r#"
        UPDATE ai_transcripts
        SET status = 'Discarded'::ai_transcript_status,
            draft_soap_json = NULL,
            transcript_encrypted = $2,
            encryption_key_version = 1
        WHERE id = $1
        RETURNING {TRANSCRIPT_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(id)
        .bind(&discarded_ct)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    sqlx::query("UPDATE video_sessions SET ai_scribe_enabled = FALSE WHERE id = $1")
        .bind(video_session_id)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok((row_to_transcript(row), patient_id))
}

fn row_to_transcript(r: sqlx::postgres::PgRow) -> AiTranscriptView {
    AiTranscriptView {
        id: r.get("id"),
        video_session_id: r.get("video_session_id"),
        language_detected: r.get("language_detected"),
        draft_soap_json: r.get("draft_soap_json"),
        status: r.get("status"),
        model_version: r.get("model_version"),
    }
}
