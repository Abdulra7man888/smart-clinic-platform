//! SQL-only repository for Encounters, Immutable Signed Clinical Notes,
//! Append-Only Note Amendments, and ICD-10 Diagnoses (`SCR-031`, `SCR-032`).

use crate::db::map_sqlx_error;
use chrono::{DateTime, Utc};
use clinic_domain::{
    ehr_clinical::{
        chart::{ClinicalNoteView, DiagnosisView, NoteAmendmentView},
        notes_encounters::{
            ClinicalNoteInput, DiagnosisInput, EncounterStatus, NoteAmendmentInput,
        },
    },
    shared::error::DomainError,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct EncounterHeaderRow {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub patient_id: Uuid,
    pub doctor_id: Uuid,
    pub appointment_id: Option<Uuid>,
    pub async_consultation_id: Option<Uuid>,
    pub status: EncounterStatus,
}

#[derive(Debug, Clone)]
pub struct ClinicalNoteLockRow {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub encounter_id: Uuid,
    pub encounter_status: EncounterStatus,
    pub patient_id: Uuid,
    pub author_doctor_id: Uuid,
    pub note_type: String,
    pub subjective: Option<String>,
    pub objective: Option<String>,
    pub assessment: Option<String>,
    pub plan: Option<String>,
    pub structured_fields: Value,
    pub signed_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
}

const NOTE_COLS: &str = r#"
    id, encounter_id, patient_id, author_doctor_id, template_id, ai_transcript_id,
    note_type, subjective, objective, assessment, plan, structured_fields,
    ai_draft_applied, signed_at, signed_by_doctor_id, signature_hash, content_sha256,
    updated_at
"#;

/// Computes lowercase hex SHA-256 digest in O(N) time, O(1) space.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex::encode(digest)
}

pub async fn get_encounter_header(
    tx: &mut Transaction<'_, Postgres>,
    encounter_id: Uuid,
) -> Result<Option<EncounterHeaderRow>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT id, clinic_id, patient_id, doctor_id, appointment_id,
               async_consultation_id, status::TEXT AS status
        FROM encounters
        WHERE id = $1
        "#,
    )
    .bind(encounter_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    row.map(row_to_encounter_header).transpose()
}

/// Acquires row lock on `encounters` first (canonical lock ordering: encounters -> child rows).
pub async fn lock_encounter_for_update(
    tx: &mut Transaction<'_, Postgres>,
    encounter_id: Uuid,
) -> Result<Option<EncounterHeaderRow>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT id, clinic_id, patient_id, doctor_id, appointment_id,
               async_consultation_id, status::TEXT AS status
        FROM encounters
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(encounter_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    row.map(row_to_encounter_header).transpose()
}

pub async fn verify_template_accessible(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    template_id: Option<Uuid>,
) -> Result<(), DomainError> {
    let Some(tid) = template_id else {
        return Ok(());
    };
    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM clinical_note_templates WHERE id = $1 AND (clinic_id IS NULL OR clinic_id = $2) AND deleted_at IS NULL)",
    )
    .bind(tid)
    .bind(clinic_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    if !exists {
        return Err(DomainError::validation_field(
            "template_id",
            "INVALID_TEMPLATE",
            "Clinical note template does not exist or is inactive",
        ));
    }
    Ok(())
}

pub async fn verify_ai_transcript_accessible(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    ai_transcript_id: Option<Uuid>,
) -> Result<(), DomainError> {
    let Some(tid) = ai_transcript_id else {
        return Ok(());
    };
    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM ai_transcripts WHERE id = $1 AND clinic_id = $2)",
    )
    .bind(tid)
    .bind(clinic_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    if !exists {
        return Err(DomainError::validation_field(
            "ai_transcript_id",
            "INVALID_AI_TRANSCRIPT",
            "AI transcript does not exist in the active clinic",
        ));
    }
    Ok(())
}

pub async fn insert_clinical_note_draft(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    encounter_id: Uuid,
    patient_id: Uuid,
    author_doctor_id: Uuid,
    input: &ClinicalNoteInput,
) -> Result<(ClinicalNoteView, DateTime<Utc>), DomainError> {
    let sql = format!(
        r#"
        INSERT INTO clinical_notes (
            clinic_id, encounter_id, patient_id, author_doctor_id,
            template_id, ai_transcript_id, note_type,
            subjective, objective, assessment, plan,
            structured_fields, ai_draft_applied
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
        RETURNING {NOTE_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(encounter_id)
        .bind(patient_id)
        .bind(author_doctor_id)
        .bind(input.template_id)
        .bind(input.ai_transcript_id)
        .bind(input.note_type.trim())
        .bind(opt_trim(input.subjective.as_deref()))
        .bind(opt_trim(input.objective.as_deref()))
        .bind(opt_trim(input.assessment.as_deref()))
        .bind(opt_trim(input.plan.as_deref()))
        .bind(&input.structured_fields)
        .bind(input.ai_draft_applied.unwrap_or(false))
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok(row_to_note_with_ts(row, Vec::new()))
}

pub async fn get_clinical_note_meta(
    tx: &mut Transaction<'_, Postgres>,
    note_id: Uuid,
) -> Result<Option<ClinicalNoteLockRow>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT cn.id, cn.clinic_id, cn.encounter_id, e.status::TEXT AS encounter_status,
               cn.patient_id, cn.author_doctor_id, cn.note_type, cn.subjective,
               cn.objective, cn.assessment, cn.plan, cn.structured_fields,
               cn.signed_at, cn.updated_at
        FROM clinical_notes cn
        JOIN encounters e ON e.id = cn.encounter_id
        WHERE cn.id = $1
        "#,
    )
    .bind(note_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    row.map(row_to_note_lock).transpose()
}

pub async fn lock_clinical_note_for_update(
    tx: &mut Transaction<'_, Postgres>,
    note_id: Uuid,
) -> Result<Option<ClinicalNoteLockRow>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT cn.id, cn.clinic_id, cn.encounter_id, e.status::TEXT AS encounter_status,
               cn.patient_id, cn.author_doctor_id, cn.note_type, cn.subjective,
               cn.objective, cn.assessment, cn.plan, cn.structured_fields,
               cn.signed_at, cn.updated_at
        FROM clinical_notes cn
        JOIN encounters e ON e.id = cn.encounter_id
        WHERE cn.id = $1
        FOR UPDATE OF cn
        "#,
    )
    .bind(note_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    row.map(row_to_note_lock).transpose()
}

pub async fn update_clinical_note_draft(
    tx: &mut Transaction<'_, Postgres>,
    note_id: Uuid,
    input: &ClinicalNoteInput,
) -> Result<(ClinicalNoteView, DateTime<Utc>), DomainError> {
    let sql = format!(
        r#"
        UPDATE clinical_notes
        SET template_id = COALESCE($2, template_id),
            ai_transcript_id = COALESCE($3, ai_transcript_id),
            note_type = $4,
            subjective = $5,
            objective = $6,
            assessment = $7,
            plan = $8,
            structured_fields = $9,
            ai_draft_applied = COALESCE($10, ai_draft_applied)
        WHERE id = $1 AND signed_at IS NULL
        RETURNING {NOTE_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(note_id)
        .bind(input.template_id)
        .bind(input.ai_transcript_id)
        .bind(input.note_type.trim())
        .bind(opt_trim(input.subjective.as_deref()))
        .bind(opt_trim(input.objective.as_deref()))
        .bind(opt_trim(input.assessment.as_deref()))
        .bind(opt_trim(input.plan.as_deref()))
        .bind(&input.structured_fields)
        .bind(input.ai_draft_applied.unwrap_or(false))
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok(row_to_note_with_ts(row, Vec::new()))
}

pub async fn sign_clinical_note(
    tx: &mut Transaction<'_, Postgres>,
    note_id: Uuid,
    signed_by_doctor_id: Uuid,
    content_sha256: &str,
    signature_hash: &str,
) -> Result<(ClinicalNoteView, DateTime<Utc>), DomainError> {
    let sql = format!(
        r#"
        UPDATE clinical_notes
        SET signed_at = now(),
            signed_by_doctor_id = $2,
            content_sha256 = $3,
            signature_hash = $4
        WHERE id = $1 AND signed_at IS NULL
        RETURNING {NOTE_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(note_id)
        .bind(signed_by_doctor_id)
        .bind(content_sha256)
        .bind(signature_hash)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok(row_to_note_with_ts(row, Vec::new()))
}

pub async fn list_note_amendments(
    tx: &mut Transaction<'_, Postgres>,
    clinical_note_id: Uuid,
) -> Result<Vec<NoteAmendmentView>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT id, clinical_note_id, author_doctor_id, amendment_sequence,
               section_amended, reason, amendment_text, signature_hash, signed_at
        FROM note_amendments
        WHERE clinical_note_id = $1
        ORDER BY amendment_sequence ASC
        "#,
    )
    .bind(clinical_note_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(rows.into_iter().map(row_to_amendment).collect())
}

pub async fn insert_note_amendment(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    clinical_note_id: Uuid,
    author_doctor_id: Uuid,
    input: &NoteAmendmentInput,
    signature_hash: &str,
) -> Result<NoteAmendmentView, DomainError> {
    let next_seq: i32 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(amendment_sequence), 0) + 1 FROM note_amendments WHERE clinical_note_id = $1",
    )
    .bind(clinical_note_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let row = sqlx::query(
        r#"
        INSERT INTO note_amendments (
            clinic_id, clinical_note_id, author_doctor_id, amendment_sequence,
            section_amended, reason, amendment_text, signature_hash
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id, clinical_note_id, author_doctor_id, amendment_sequence,
                  section_amended, reason, amendment_text, signature_hash, signed_at
        "#,
    )
    .bind(clinic_id)
    .bind(clinical_note_id)
    .bind(author_doctor_id)
    .bind(next_seq)
    .bind(input.section_amended.as_pg_str())
    .bind(input.reason.trim())
    .bind(input.amendment_text.trim())
    .bind(signature_hash)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(row_to_amendment(row))
}

pub async fn insert_diagnosis(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    encounter_id: Uuid,
    patient_id: Uuid,
    doctor_id: Uuid,
    input: &DiagnosisInput,
) -> Result<DiagnosisView, DomainError> {
    let normalized_code = input.icd10_code.trim().to_ascii_uppercase();
    let row = sqlx::query(
        r#"
        INSERT INTO diagnoses (
            clinic_id, encounter_id, patient_id, doctor_id,
            icd10_code, icd10_description, diagnosis_type, clinical_status,
            onset_date, notes
        )
        VALUES (
            $1, $2, $3, $4,
            $5, $6, $7::diagnosis_type, $8::clinical_condition_status,
            $9, $10
        )
        RETURNING id, encounter_id, icd10_code, icd10_description,
                  diagnosis_type::TEXT AS diagnosis_type,
                  clinical_status::TEXT AS clinical_status,
                  onset_date, notes
        "#,
    )
    .bind(clinic_id)
    .bind(encounter_id)
    .bind(patient_id)
    .bind(doctor_id)
    .bind(&normalized_code)
    .bind(input.icd10_description.trim())
    .bind(input.diagnosis_type.as_pg_str())
    .bind(input.clinical_status.as_pg_str())
    .bind(input.onset_date)
    .bind(opt_trim(input.notes.as_deref()))
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(DiagnosisView {
        id: row.get("id"),
        encounter_id: row.get("encounter_id"),
        icd10_code: row.get("icd10_code"),
        icd10_description: row.get("icd10_description"),
        diagnosis_type: row.get("diagnosis_type"),
        clinical_status: row.get("clinical_status"),
        onset_date: row.get("onset_date"),
        notes: row.get("notes"),
    })
}

/// Atomically finalizes an `Open` encounter and completes its linked `InProgress` appointment.
pub async fn mark_encounter_finalized(
    tx: &mut Transaction<'_, Postgres>,
    header: &EncounterHeaderRow,
    follow_up_window_days: i32,
    follow_up_message_limit: i16,
) -> Result<(), DomainError> {
    let expires_at = if follow_up_window_days > 0 {
        Some(Utc::now() + chrono::Duration::days(i64::from(follow_up_window_days)))
    } else {
        None
    };

    sqlx::query(
        r#"
        UPDATE encounters
        SET status = 'Finalized'::encounter_status,
            ended_at = COALESCE(ended_at, now()),
            follow_up_chat_expires_at = $2,
            follow_up_message_limit = $3
        WHERE id = $1
        "#,
    )
    .bind(header.id)
    .bind(expires_at)
    .bind(follow_up_message_limit)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    if let Some(appt_id) = header.appointment_id {
        sqlx::query(
            r#"
            UPDATE appointments
            SET status = 'Completed'::appointment_status,
                completed_at = COALESCE(completed_at, now())
            WHERE id = $1 AND status = 'InProgress'::appointment_status
            "#,
        )
        .bind(appt_id)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    }

    if let Some(async_id) = header.async_consultation_id {
        sqlx::query(
            r#"
            UPDATE async_consultations
            SET status = 'Completed'::async_consultation_status
            WHERE id = $1 AND status = 'Responded'::async_consultation_status
            "#,
        )
        .bind(async_id)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    }

    Ok(())
}

fn opt_trim(val: Option<&str>) -> Option<&str> {
    val.map(str::trim).filter(|s| !s.is_empty())
}

fn row_to_encounter_header(r: PgRow) -> Result<EncounterHeaderRow, DomainError> {
    let raw_status: String = r.get("status");
    Ok(EncounterHeaderRow {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        patient_id: r.get("patient_id"),
        doctor_id: r.get("doctor_id"),
        appointment_id: r.get("appointment_id"),
        async_consultation_id: r.get("async_consultation_id"),
        status: EncounterStatus::from_pg_str(&raw_status)?,
    })
}

fn row_to_note_lock(r: PgRow) -> Result<ClinicalNoteLockRow, DomainError> {
    let raw_enc_status: String = r.get("encounter_status");
    Ok(ClinicalNoteLockRow {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        encounter_id: r.get("encounter_id"),
        encounter_status: EncounterStatus::from_pg_str(&raw_enc_status)?,
        patient_id: r.get("patient_id"),
        author_doctor_id: r.get("author_doctor_id"),
        note_type: r.get("note_type"),
        subjective: r.get("subjective"),
        objective: r.get("objective"),
        assessment: r.get("assessment"),
        plan: r.get("plan"),
        structured_fields: r.get("structured_fields"),
        signed_at: r.get("signed_at"),
        updated_at: r.get("updated_at"),
    })
}

fn row_to_note_with_ts(
    r: PgRow,
    amendments: Vec<NoteAmendmentView>,
) -> (ClinicalNoteView, DateTime<Utc>) {
    let signed_at: Option<DateTime<Utc>> = r.get("signed_at");
    let updated_at: DateTime<Utc> = r.get("updated_at");
    let view = ClinicalNoteView {
        id: r.get("id"),
        encounter_id: r.get("encounter_id"),
        patient_id: r.get("patient_id"),
        author_doctor_id: r.get("author_doctor_id"),
        template_id: r.get("template_id"),
        ai_transcript_id: r.get("ai_transcript_id"),
        note_type: r.get("note_type"),
        subjective: r.get("subjective"),
        objective: r.get("objective"),
        assessment: r.get("assessment"),
        plan: r.get("plan"),
        structured_fields: r.get("structured_fields"),
        ai_draft_applied: r.get("ai_draft_applied"),
        is_signed: signed_at.is_some(),
        signed_at,
        signed_by_doctor_id: r.get("signed_by_doctor_id"),
        signature_hash: r.get("signature_hash"),
        content_sha256: r.get("content_sha256"),
        amendments,
    };
    (view, updated_at)
}

fn row_to_amendment(r: PgRow) -> NoteAmendmentView {
    NoteAmendmentView {
        id: r.get("id"),
        clinical_note_id: r.get("clinical_note_id"),
        author_doctor_id: r.get("author_doctor_id"),
        amendment_sequence: r.get("amendment_sequence"),
        section_amended: r.get("section_amended"),
        reason: r.get("reason"),
        amendment_text: r.get("amendment_text"),
        signature_hash: r.get("signature_hash"),
        signed_at: r.get("signed_at"),
    }
}
