//! SQL-only repository for longitudinal patient `allergies`
//! (`SCR-026`, `SCR-027`, `SCR-031`, `SCR-037B`, `SCR-042`).

use crate::db::map_sqlx_error;
use chrono::{DateTime, Utc};
use clinic_domain::{
    ehr_clinical::allergies::{
        AllergenType, AllergyInput, AllergySeverity, AllergyStatus, AllergyView,
    },
    shared::{
        error::DomainError,
        etag::{format_weak_etag, matches_if_match},
    },
};
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};
use uuid::Uuid;

const ALLERGY_COLS: &str = r#"
    id, patient_id, allergen_name, allergen_type::TEXT AS allergen_type,
    rxnorm_or_atc_code, reaction, severity::TEXT AS severity,
    status::TEXT AS status, onset_date, verified_by_doctor_id, updated_at
"#;

/// Lists all active and historical allergies for a patient ordered by clinical priority.
/// Complexity: O(A log A) where A = patient's allergy count (typically <= 20).
pub async fn list_patient_allergies(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
) -> Result<Vec<AllergyView>, DomainError> {
    let sql = format!(
        r#"
        SELECT {ALLERGY_COLS}
        FROM allergies
        WHERE patient_id = $1
        ORDER BY
            CASE status
                WHEN 'Active' THEN 0
                WHEN 'Inactive' THEN 1
                ELSE 2
            END,
            CASE severity
                WHEN 'LifeThreatening' THEN 0
                WHEN 'Severe' THEN 1
                WHEN 'Moderate' THEN 2
                ELSE 3
            END,
            created_at DESC
        LIMIT 200
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(patient_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    rows.into_iter().map(row_to_allergy).collect()
}

pub async fn create_patient_allergy(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    recorded_by_user_id: Uuid,
    verified_by_doctor_id: Option<Uuid>,
    input: &AllergyInput,
) -> Result<AllergyView, DomainError> {
    let status = input.status.unwrap_or(AllergyStatus::Active);
    let sql = format!(
        r#"
        INSERT INTO allergies (
            patient_id, recorded_by_user_id, allergen_name, allergen_type,
            rxnorm_or_atc_code, reaction, severity, status, onset_date,
            verified_by_doctor_id
        )
        VALUES (
            $1, $2, $3, $4::allergen_type,
            $5, $6, $7::allergy_severity, $8::allergy_status, $9,
            $10
        )
        RETURNING {ALLERGY_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(patient_id)
        .bind(recorded_by_user_id)
        .bind(input.allergen_name.trim())
        .bind(input.allergen_type.as_pg_str())
        .bind(
            input
                .rxnorm_or_atc_code
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
        )
        .bind(input.reaction.trim())
        .bind(input.severity.as_pg_str())
        .bind(status.as_pg_str())
        .bind(input.onset_date)
        .bind(verified_by_doctor_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    row_to_allergy(row)
}

/// Updates an existing allergy row with row-level `FOR UPDATE` locking and `If-Match` weak ETag guard.
/// Complexity: O(1) indexed PK lookup.
pub async fn update_patient_allergy(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    allergy_id: Uuid,
    if_match: Option<&str>,
    verified_by_doctor_id: Option<Uuid>,
    input: &AllergyInput,
) -> Result<AllergyView, DomainError> {
    let current = sqlx::query(
        "SELECT updated_at FROM allergies WHERE id = $1 AND patient_id = $2 FOR UPDATE",
    )
    .bind(allergy_id)
    .bind(patient_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Allergy record not found".to_string()))?;

    let current_updated: DateTime<Utc> = current.get("updated_at");
    if let Some(raw_if_match) = if_match {
        let mut matched = matches_if_match(Some(raw_if_match), current_updated);
        if !matched {
            let collection_latest: Option<DateTime<Utc>> =
                sqlx::query_scalar("SELECT MAX(updated_at) FROM allergies WHERE patient_id = $1")
                    .bind(patient_id)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(map_sqlx_error)?;
            if let Some(max_ts) = collection_latest {
                matched = matches_if_match(Some(raw_if_match), max_ts);
            }
        }
        if !matched {
            return Err(DomainError::ConcurrentModification {
                current_etag: Some(format_weak_etag(current_updated)),
            });
        }
    }

    let sql = format!(
        r#"
        UPDATE allergies
        SET allergen_name = $3,
            allergen_type = $4::allergen_type,
            rxnorm_or_atc_code = $5,
            reaction = $6,
            severity = $7::allergy_severity,
            status = COALESCE($8::allergy_status, status),
            onset_date = $9,
            verified_by_doctor_id = COALESCE($10, verified_by_doctor_id)
        WHERE id = $1 AND patient_id = $2
        RETURNING {ALLERGY_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(allergy_id)
        .bind(patient_id)
        .bind(input.allergen_name.trim())
        .bind(input.allergen_type.as_pg_str())
        .bind(
            input
                .rxnorm_or_atc_code
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
        )
        .bind(input.reaction.trim())
        .bind(input.severity.as_pg_str())
        .bind(input.status.map(AllergyStatus::as_pg_str))
        .bind(input.onset_date)
        .bind(verified_by_doctor_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    row_to_allergy(row)
}

/// Marks an allergy as `Refuted` (soft-clinical status change preserving audit trail; never hard-deletes PHI).
pub async fn refute_patient_allergy(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    allergy_id: Uuid,
) -> Result<(), DomainError> {
    let res = sqlx::query(
        r#"
        UPDATE allergies
        SET status = 'Refuted'::allergy_status
        WHERE id = $1 AND patient_id = $2
        "#,
    )
    .bind(allergy_id)
    .bind(patient_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    if res.rows_affected() == 0 {
        return Err(DomainError::NotFound(
            "Allergy record not found".to_string(),
        ));
    }
    Ok(())
}

fn row_to_allergy(r: PgRow) -> Result<AllergyView, DomainError> {
    let type_raw: String = r.get("allergen_type");
    let sev_raw: String = r.get("severity");
    let status_raw: String = r.get("status");
    Ok(AllergyView {
        id: r.get("id"),
        patient_id: r.get("patient_id"),
        allergen_name: r.get("allergen_name"),
        allergen_type: AllergenType::from_pg_str(&type_raw)?,
        rxnorm_or_atc_code: r.get("rxnorm_or_atc_code"),
        reaction: r.get("reaction"),
        severity: AllergySeverity::from_pg_str(&sev_raw)?,
        status: AllergyStatus::from_pg_str(&status_raw)?,
        onset_date: r.get("onset_date"),
        verified_by_doctor_id: r.get("verified_by_doctor_id"),
        updated_at: r.get("updated_at"),
    })
}
