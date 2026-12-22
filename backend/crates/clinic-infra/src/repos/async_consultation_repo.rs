//! Focused SQL-Only Repository for Store-and-Forward `async_consultations` (`SCR-018`, `SCR-035`).
//! Uses keyset UUIDv7 cursor pagination (`O(log N + k)`), batched `ANY($1::uuid[])` attachment
//! linking (zero N+1), and atomic encounter creation on clinician response.

use crate::db::map_sqlx_error;
use chrono::{DateTime, Utc};
use clinic_domain::consultations_media::async_visits::{
    AsyncConsultationStatus, AsyncConsultationView, AsyncRespondStatus,
};
use clinic_domain::ehr_clinical::triage::TriageSeverity;
use clinic_domain::shared::{
    error::DomainError,
    pagination::{clamp_cursor_limit, CursorPageMeta},
};
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};
use std::str::FromStr;
use uuid::Uuid;

const ASYNC_COLS: &str = r#"
    id, clinic_id, branch_id, department_id, patient_id, doctor_id,
    consultation_number, status::TEXT AS status, chief_complaint,
    symptom_description, symptom_duration, severity::TEXT AS severity,
    doctor_response, responded_at, sla_due_at, submitted_at, completed_at
"#;

#[derive(Debug, Clone)]
pub struct NewAsyncConsultationParams {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    pub department_id: Option<Uuid>,
    pub patient_id: Uuid,
    pub doctor_id: Uuid,
    pub consultation_number: String,
    pub chief_complaint: String,
    pub symptom_description: String,
    pub symptom_duration: Option<String>,
    pub severity: TriageSeverity,
    pub sla_due_at: DateTime<Utc>,
    pub submitted_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default)]
pub struct ListAsyncConsultationsFilter {
    pub clinic_id: Option<Uuid>,
    pub patient_id: Option<Uuid>,
    pub doctor_id: Option<Uuid>,
    pub status: Option<AsyncConsultationStatus>,
    pub cursor: Option<Uuid>,
    pub limit: i64,
}

/// Verifies active clinic, branch belonging to clinic, optional department belonging to clinic,
/// and active verified doctor affiliated with clinic in minimal indexed lookups (`O(1)`).
pub async fn verify_async_targets(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    branch_id: Uuid,
    department_id: Option<Uuid>,
    doctor_id: Uuid,
) -> Result<(), DomainError> {
    let branch_ok = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM branches b
            JOIN clinics c ON c.id = b.clinic_id
            WHERE b.id = $1 AND b.clinic_id = $2
              AND b.is_active = TRUE AND c.status = 'Active'::clinic_status
        )
        "#,
    )
    .bind(branch_id)
    .bind(clinic_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    if !branch_ok {
        return Err(DomainError::validation_field(
            "branch_id",
            "INVALID_BRANCH",
            "Active branch not found for the specified clinic",
        ));
    }

    if let Some(dept_id) = department_id {
        let dept_ok = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS(
                SELECT 1 FROM departments
                WHERE id = $1 AND clinic_id = $2 AND branch_id = $3 AND is_active = TRUE
            )
            "#,
        )
        .bind(dept_id)
        .bind(clinic_id)
        .bind(branch_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
        if !dept_ok {
            return Err(DomainError::validation_field(
                "department_id",
                "INVALID_DEPARTMENT",
                "Active department not found in the specified branch",
            ));
        }
    }

    let doc_ok = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS(
            SELECT 1 FROM doctors d
            JOIN users u ON u.id = d.user_id
            WHERE d.id = $1
              AND u.account_status = 'Active'::account_status
              AND d.verification_status = 'Approved'::doctor_verification_status
              AND d.is_accepting_patients = TRUE
              AND (
                  d.primary_clinic_id = $2
                  OR EXISTS (
                      SELECT 1 FROM clinic_doctors cd
                      WHERE cd.doctor_id = d.id AND cd.clinic_id = $2 AND cd.is_active = TRUE
                  )
              )
        )
        "#,
    )
    .bind(doctor_id)
    .bind(clinic_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    if !doc_ok {
        return Err(DomainError::validation_field(
            "doctor_id",
            "INVALID_DOCTOR",
            "Verified doctor is not active at the specified clinic",
        ));
    }

    Ok(())
}

pub async fn insert_async_consultation(
    tx: &mut Transaction<'_, Postgres>,
    p: &NewAsyncConsultationParams,
) -> Result<AsyncConsultationView, DomainError> {
    let sql = format!(
        r#"
        INSERT INTO async_consultations (
            id, clinic_id, branch_id, department_id, patient_id, doctor_id,
            consultation_number, status, chief_complaint, symptom_description,
            symptom_duration, severity, sla_due_at, submitted_at
        )
        VALUES (
            $1, $2, $3, $4, $5, $6,
            $7, 'Submitted'::async_consultation_status, $8, $9,
            $10, $11::triage_severity, $12, $13
        )
        RETURNING {ASYNC_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(p.id)
        .bind(p.clinic_id)
        .bind(p.branch_id)
        .bind(p.department_id)
        .bind(p.patient_id)
        .bind(p.doctor_id)
        .bind(&p.consultation_number)
        .bind(&p.chief_complaint)
        .bind(&p.symptom_description)
        .bind(&p.symptom_duration)
        .bind(p.severity.as_pg_str())
        .bind(p.sla_due_at)
        .bind(p.submitted_at)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row_to_async_consultation(row)
}

/// Batched single-query attachment linking (`O(K)` single round-trip, zero N+1).
/// Validates every requested attachment belongs to `patient_id` and is not already bound elsewhere.
pub async fn link_attachments_to_async_consultation(
    tx: &mut Transaction<'_, Postgres>,
    async_consultation_id: Uuid,
    clinic_id: Uuid,
    patient_id: Uuid,
    attachment_ids: &[Uuid],
) -> Result<u64, DomainError> {
    if attachment_ids.is_empty() {
        return Ok(0);
    }
    let res = sqlx::query(
        r#"
        UPDATE medical_attachments
        SET async_consultation_id = $1,
            clinic_id = COALESCE(clinic_id, $2)
        WHERE id = ANY($3::uuid[])
          AND patient_id = $4
          AND async_consultation_id IS NULL
          AND scan_status <> 'Infected'::attachment_scan_status
        "#,
    )
    .bind(async_consultation_id)
    .bind(clinic_id)
    .bind(attachment_ids)
    .bind(patient_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(res.rows_affected())
}

pub async fn get_async_consultation_by_id(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> Result<Option<AsyncConsultationView>, DomainError> {
    let sql = format!("SELECT {ASYNC_COLS} FROM async_consultations WHERE id = $1");
    let row = sqlx::query(&sql)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.map(row_to_async_consultation).transpose()
}

pub async fn lock_async_consultation_for_update(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> Result<Option<AsyncConsultationView>, DomainError> {
    let sql = format!("SELECT {ASYNC_COLS} FROM async_consultations WHERE id = $1 FOR UPDATE");
    let row = sqlx::query(&sql)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.map(row_to_async_consultation).transpose()
}

/// Keyset UUIDv7 cursor pagination (`O(log N + k)` time, `O(k)` space).
pub async fn list_async_consultations_keyset(
    tx: &mut Transaction<'_, Postgres>,
    filter: &ListAsyncConsultationsFilter,
) -> Result<(Vec<AsyncConsultationView>, CursorPageMeta), DomainError> {
    let limit = clamp_cursor_limit(filter.limit);
    let fetch_limit = limit + 1;
    let status_str = filter.status.map(|s| s.as_pg_str().to_string());

    let sql = format!(
        r#"
        SELECT {ASYNC_COLS}
        FROM async_consultations
        WHERE ($1::uuid IS NULL OR clinic_id = $1)
          AND ($2::uuid IS NULL OR patient_id = $2)
          AND ($3::uuid IS NULL OR doctor_id = $3)
          AND ($4::text IS NULL OR status::TEXT = $4)
          AND ($5::uuid IS NULL OR id < $5)
        ORDER BY id DESC
        LIMIT $6
        "#
    );

    let rows = sqlx::query(&sql)
        .bind(filter.clinic_id)
        .bind(filter.patient_id)
        .bind(filter.doctor_id)
        .bind(status_str)
        .bind(filter.cursor)
        .bind(fetch_limit)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        items.push(row_to_async_consultation(row)?);
    }
    let meta = CursorPageMeta::from_items(&mut items, limit, |a| a.id);
    Ok((items, meta))
}

/// Records the clinician's response, updates status/timestamps, and atomically creates or updates
/// the linked `Encounter` (`encounter_type = 'AsyncEVisit'`) with a 7-day post-visit follow-up
/// window plus attachment linkage. Returns `(AsyncConsultationView, linked_encounter_id)`.
pub async fn respond_and_link_encounter(
    tx: &mut Transaction<'_, Postgres>,
    existing: &AsyncConsultationView,
    doctor_response: &str,
    next_status: AsyncRespondStatus,
    follow_up_window_days: i64,
) -> Result<(AsyncConsultationView, Uuid), DomainError> {
    let target_status = next_status.into_status();
    let is_completed = target_status == AsyncConsultationStatus::Completed;

    let sql = format!(
        r#"
        UPDATE async_consultations
        SET doctor_response = $2,
            status = $3::async_consultation_status,
            responded_at = now(),
            completed_at = CASE WHEN $4 THEN COALESCE(completed_at, now()) ELSE completed_at END
        WHERE id = $1
        RETURNING {ASYNC_COLS}
        "#
    );
    let updated_row = sqlx::query(&sql)
        .bind(existing.id)
        .bind(doctor_response)
        .bind(target_status.as_pg_str())
        .bind(is_completed)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    let updated = row_to_async_consultation(updated_row)?;

    // Upsert/link canonical Encounter (1:0..1 with AsyncConsultation)
    let existing_enc_id =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM encounters WHERE async_consultation_id = $1")
            .bind(existing.id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;

    let enc_status = if is_completed { "Finalized" } else { "Open" };
    let open_follow_up = matches!(
        next_status,
        AsyncRespondStatus::Responded | AsyncRespondStatus::Completed
    );

    let encounter_id = if let Some(eid) = existing_enc_id {
        sqlx::query(
            r#"
            UPDATE encounters
            SET status = CASE
                    WHEN $2 = 'Finalized' THEN 'Finalized'::encounter_status
                    ELSE status
                END,
                ended_at = CASE
                    WHEN $2 = 'Finalized' THEN COALESCE(ended_at, now())
                    ELSE ended_at
                END,
                follow_up_chat_expires_at = CASE
                    WHEN $3 THEN COALESCE(follow_up_chat_expires_at, now() + make_interval(days => $4))
                    ELSE follow_up_chat_expires_at
                END
            WHERE id = $1
            "#,
        )
        .bind(eid)
        .bind(enc_status)
        .bind(open_follow_up)
        .bind(follow_up_window_days as i32)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
        eid
    } else {
        let new_enc_id = Uuid::now_v7();
        let enc_number = format!(
            "ENC-{}",
            new_enc_id.simple().to_string()[20..].to_ascii_uppercase()
        );
        sqlx::query_scalar::<_, Uuid>(
            r#"
            INSERT INTO encounters (
                id, clinic_id, branch_id, patient_id, doctor_id,
                async_consultation_id, encounter_number, encounter_type, status,
                ended_at, follow_up_chat_expires_at
            )
            VALUES (
                $1, $2, $3, $4, $5,
                $6, $7, 'AsyncEVisit'::encounter_type, $8::encounter_status,
                CASE WHEN $8 = 'Finalized' THEN now() ELSE NULL END,
                CASE WHEN $9 THEN now() + make_interval(days => $10) ELSE NULL END
            )
            RETURNING id
            "#,
        )
        .bind(new_enc_id)
        .bind(existing.clinic_id)
        .bind(existing.branch_id)
        .bind(existing.patient_id)
        .bind(existing.doctor_id)
        .bind(existing.id)
        .bind(&enc_number)
        .bind(enc_status)
        .bind(open_follow_up)
        .bind(follow_up_window_days as i32)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    };

    // Keep uploaded E-Visit photos attached to the linked Encounter for EHR visibility
    sqlx::query(
        r#"
        UPDATE medical_attachments
        SET encounter_id = $1
        WHERE async_consultation_id = $2 AND encounter_id IS NULL
        "#,
    )
    .bind(encounter_id)
    .bind(existing.id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok((updated, encounter_id))
}

pub async fn mark_async_cancelled(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> Result<AsyncConsultationView, DomainError> {
    let sql = format!(
        r#"
        UPDATE async_consultations
        SET status = 'Cancelled'::async_consultation_status
        WHERE id = $1
        RETURNING {ASYNC_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row_to_async_consultation(row)
}

fn row_to_async_consultation(row: PgRow) -> Result<AsyncConsultationView, DomainError> {
    let status_raw: String = row.get("status");
    let sev_raw: String = row.get("severity");
    Ok(AsyncConsultationView {
        id: row.get("id"),
        clinic_id: row.get("clinic_id"),
        branch_id: row.get("branch_id"),
        department_id: row.get("department_id"),
        patient_id: row.get("patient_id"),
        doctor_id: row.get("doctor_id"),
        consultation_number: row.get("consultation_number"),
        status: AsyncConsultationStatus::from_str(&status_raw)?,
        chief_complaint: row.get("chief_complaint"),
        symptom_description: row.get("symptom_description"),
        symptom_duration: row.get("symptom_duration"),
        severity: TriageSeverity::from_pg_str(&sev_raw)?,
        doctor_response: row.get("doctor_response"),
        responded_at: row.get("responded_at"),
        sla_due_at: row.get("sla_due_at"),
        submitted_at: row.get("submitted_at"),
        completed_at: row.get("completed_at"),
    })
}
