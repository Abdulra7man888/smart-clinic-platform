//! SQL Repository for GDPR / Saudi PDPL Data Privacy Rights Requests (`SCR-008`, `NFR-2.3`).

use crate::db::map_sqlx_error;
use chrono::{DateTime, Utc};
use clinic_domain::engagement_compliance::privacy::{PrivacyRequestType, PrivacyRequestView};
use clinic_domain::shared::error::DomainError;
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

const PRIVACY_COLS: &str = r#"
    id, user_id, patient_id, request_type::TEXT AS request_type,
    status::TEXT AS status, export_expires_at, statutory_retention_note,
    requested_at, completed_at
"#;

pub struct PrivacyExportMeta {
    pub id: Uuid,
    pub user_id: Uuid,
    pub patient_id: Option<Uuid>,
    pub request_type: String,
    pub status: String,
    pub export_file_storage_key: Option<String>,
    pub export_expires_at: Option<DateTime<Utc>>,
}

pub async fn list_user_privacy_requests(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
) -> Result<Vec<PrivacyRequestView>, DomainError> {
    let sql = format!(
        "SELECT {PRIVACY_COLS} FROM data_privacy_requests WHERE user_id = $1 ORDER BY requested_at DESC"
    );
    let rows = sqlx::query(&sql)
        .bind(user_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(rows.into_iter().map(row_to_privacy_request).collect())
}

pub async fn fetch_user_password_hash(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
) -> Result<Option<String>, DomainError> {
    sqlx::query_scalar::<_, Option<String>>("SELECT password_hash FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)
        .map(Option::flatten)
}

pub async fn create_privacy_request(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    patient_id: Option<Uuid>,
    req_type: PrivacyRequestType,
) -> Result<PrivacyRequestView, DomainError> {
    // Return active pending request idempotently if one is already open for the same type & target patient
    let existing_sql = format!(
        r#"
        SELECT {PRIVACY_COLS} FROM data_privacy_requests
        WHERE user_id = $1
          AND request_type = $2::privacy_request_type
          AND patient_id IS NOT DISTINCT FROM $3
          AND status IN ('Requested'::privacy_request_status, 'Verifying'::privacy_request_status, 'Processing'::privacy_request_status)
        ORDER BY requested_at DESC
        LIMIT 1
        "#
    );
    if let Some(ex) = sqlx::query(&existing_sql)
        .bind(user_id)
        .bind(req_type.as_pg_str())
        .bind(patient_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    {
        return Ok(row_to_privacy_request(ex));
    }

    let retention_note = if req_type == PrivacyRequestType::RightToErasure {
        Some(
            "Upon approval, direct PII will be anonymized while statutory EHR records, ZATCA invoices, and PHI audit logs remain retained per Saudi MOH & ZATCA regulations."
                .to_string(),
        )
    } else {
        None
    };

    let sql = format!(
        r#"
        INSERT INTO data_privacy_requests (
            user_id, patient_id, request_type, status, statutory_retention_note
        )
        VALUES ($1, $2, $3::privacy_request_type, 'Requested'::privacy_request_status, $4)
        RETURNING {PRIVACY_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(user_id)
        .bind(patient_id)
        .bind(req_type.as_pg_str())
        .bind(retention_note.as_deref())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_privacy_request(row))
}

pub async fn get_privacy_export_meta(
    tx: &mut Transaction<'_, Postgres>,
    request_id: Uuid,
    user_id: Uuid,
) -> Result<Option<PrivacyExportMeta>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT id, user_id, patient_id, request_type::TEXT AS request_type,
               status::TEXT AS status, export_file_storage_key, export_expires_at
        FROM data_privacy_requests
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(request_id)
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(row.map(|r| PrivacyExportMeta {
        id: r.get("id"),
        user_id: r.get("user_id"),
        patient_id: r.get("patient_id"),
        request_type: r.get("request_type"),
        status: r.get("status"),
        export_file_storage_key: r.get("export_file_storage_key"),
        export_expires_at: r.get("export_expires_at"),
    }))
}

fn row_to_privacy_request(r: sqlx::postgres::PgRow) -> PrivacyRequestView {
    PrivacyRequestView {
        id: r.get("id"),
        user_id: r.get("user_id"),
        patient_id: r.get("patient_id"),
        request_type: r.get("request_type"),
        status: r.get("status"),
        export_expires_at: r.get("export_expires_at"),
        statutory_retention_note: r.get("statutory_retention_note"),
        requested_at: r.get("requested_at"),
        completed_at: r.get("completed_at"),
    }
}
