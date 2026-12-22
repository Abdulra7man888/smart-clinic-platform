//! SQL-only repository for `medical_attachments` (Quarantined Uploads & Scan Status).

use crate::db::map_sqlx_error;
use clinic_domain::ehr_clinical::attachments::{
    AttachmentCategory, AttachmentScanStatus, MedicalAttachmentView, OcrStatus,
};
use clinic_domain::shared::error::DomainError;
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct StoredAttachmentRow {
    pub clinic_id: Option<Uuid>,
    pub uploaded_by_user_id: Option<Uuid>,
    pub storage_key: String,
    pub sha256_checksum: String,
    pub view: MedicalAttachmentView,
}

#[derive(Debug, Clone)]
pub struct NewQuarantinedAttachment {
    pub id: Uuid,
    pub clinic_id: Option<Uuid>,
    pub patient_id: Option<Uuid>,
    pub doctor_id: Option<Uuid>,
    pub video_session_id: Option<Uuid>,
    pub encounter_id: Option<Uuid>,
    pub uploaded_by_user_id: Option<Uuid>,
    pub category: AttachmentCategory,
    pub file_name: String,
    pub mime_type: String,
    pub file_size_bytes: i64,
    pub storage_key: String,
    pub sha256_checksum: String,
    pub ocr_status: OcrStatus,
}

const ATTACHMENT_COLUMNS: &str = r#"
    id, clinic_id, patient_id, doctor_id, video_session_id, encounter_id,
    uploaded_by_user_id, category::TEXT AS category, file_name, mime_type,
    file_size_bytes, storage_key, sha256_checksum,
    ocr_status::TEXT AS ocr_status, ocr_extracted_data, created_at,
    scan_status::TEXT AS scan_status, scanned_at
"#;

pub async fn insert_quarantined_attachment(
    tx: &mut Transaction<'_, Postgres>,
    new_row: &NewQuarantinedAttachment,
) -> Result<StoredAttachmentRow, DomainError> {
    let sql = format!(
        r#"
        INSERT INTO medical_attachments (
            id, clinic_id, patient_id, doctor_id, video_session_id, encounter_id,
            uploaded_by_user_id, category, file_name, mime_type, file_size_bytes,
            storage_key, sha256_checksum, ocr_status, scan_status
        )
        VALUES (
            $1, $2, $3, $4, $5, $6,
            $7, $8::attachment_category, $9, $10, $11,
            $12, $13, $14::ocr_status, 'PendingScan'::attachment_scan_status
        )
        RETURNING {ATTACHMENT_COLUMNS}
        "#
    );

    let row = sqlx::query(&sql)
        .bind(new_row.id)
        .bind(new_row.clinic_id)
        .bind(new_row.patient_id)
        .bind(new_row.doctor_id)
        .bind(new_row.video_session_id)
        .bind(new_row.encounter_id)
        .bind(new_row.uploaded_by_user_id)
        .bind(new_row.category.as_pg_str())
        .bind(&new_row.file_name)
        .bind(&new_row.mime_type)
        .bind(new_row.file_size_bytes)
        .bind(&new_row.storage_key)
        .bind(&new_row.sha256_checksum)
        .bind(new_row.ocr_status.as_pg_str())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    row_to_stored_attachment(row)
}

pub async fn get_attachment_by_id(
    tx: &mut Transaction<'_, Postgres>,
    attachment_id: Uuid,
) -> Result<Option<StoredAttachmentRow>, DomainError> {
    let sql = format!("SELECT {ATTACHMENT_COLUMNS} FROM medical_attachments WHERE id = $1");
    let row = sqlx::query(&sql)
        .bind(attachment_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.map(row_to_stored_attachment).transpose()
}

pub async fn list_patient_attachments(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    limit: i64,
) -> Result<Vec<MedicalAttachmentView>, DomainError> {
    let clamped = limit.clamp(1, 100);
    let sql = format!(
        r#"
        SELECT {ATTACHMENT_COLUMNS}
        FROM medical_attachments
        WHERE patient_id = $1
        ORDER BY created_at DESC
        LIMIT $2
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(patient_id)
        .bind(clamped)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    rows.into_iter()
        .map(|r| row_to_stored_attachment(r).map(|s| s.view))
        .collect()
}

pub async fn lock_attachment_for_update(
    tx: &mut Transaction<'_, Postgres>,
    attachment_id: Uuid,
) -> Result<Option<StoredAttachmentRow>, DomainError> {
    let sql =
        format!("SELECT {ATTACHMENT_COLUMNS} FROM medical_attachments WHERE id = $1 FOR UPDATE");
    let row = sqlx::query(&sql)
        .bind(attachment_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.map(row_to_stored_attachment).transpose()
}

/// Resets a previously failed scan back to `PendingScan` when the client re-confirms an upload.
pub async fn reset_failed_scan_to_pending(
    tx: &mut Transaction<'_, Postgres>,
    attachment_id: Uuid,
) -> Result<StoredAttachmentRow, DomainError> {
    let sql = format!(
        r#"
        UPDATE medical_attachments
        SET scan_status = 'PendingScan'::attachment_scan_status, scanned_at = NULL
        WHERE id = $1
        RETURNING {ATTACHMENT_COLUMNS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(attachment_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row_to_stored_attachment(row)
}

pub async fn verify_linked_references(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Option<Uuid>,
    encounter_id: Option<Uuid>,
    video_session_id: Option<Uuid>,
    doctor_id: Option<Uuid>,
) -> Result<(), DomainError> {
    if let Some(cid) = clinic_id {
        let exists = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM clinics WHERE id = $1 AND status = 'Active'::clinic_status)",
        )
        .bind(cid)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
        if !exists {
            return Err(DomainError::validation_field(
                "clinic_id",
                "INVALID_CLINIC",
                "Referenced clinic does not exist or is inactive",
            ));
        }
    }
    if let Some(eid) = encounter_id {
        let exists =
            sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM encounters WHERE id = $1)")
                .bind(eid)
                .fetch_one(&mut **tx)
                .await
                .map_err(map_sqlx_error)?;
        if !exists {
            return Err(DomainError::validation_field(
                "encounter_id",
                "INVALID_ENCOUNTER",
                "Referenced encounter does not exist or is not accessible",
            ));
        }
    }
    if let Some(vid) = video_session_id {
        let exists = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM video_sessions WHERE id = $1)",
        )
        .bind(vid)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
        if !exists {
            return Err(DomainError::validation_field(
                "video_session_id",
                "INVALID_VIDEO_SESSION",
                "Referenced video session does not exist or is not accessible",
            ));
        }
    }
    if let Some(did) = doctor_id {
        let exists =
            sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM doctors WHERE id = $1)")
                .bind(did)
                .fetch_one(&mut **tx)
                .await
                .map_err(map_sqlx_error)?;
        if !exists {
            return Err(DomainError::validation_field(
                "doctor_id",
                "INVALID_DOCTOR",
                "Referenced doctor does not exist",
            ));
        }
    }
    Ok(())
}

fn row_to_stored_attachment(row: PgRow) -> Result<StoredAttachmentRow, DomainError> {
    let cat_raw: String = row.get("category");
    let ocr_raw: String = row.get("ocr_status");
    let scan_raw: String = row.get("scan_status");

    Ok(StoredAttachmentRow {
        clinic_id: row.get("clinic_id"),
        uploaded_by_user_id: row.get("uploaded_by_user_id"),
        storage_key: row.get("storage_key"),
        sha256_checksum: row.get("sha256_checksum"),
        view: MedicalAttachmentView {
            id: row.get("id"),
            patient_id: row.get("patient_id"),
            doctor_id: row.get("doctor_id"),
            video_session_id: row.get("video_session_id"),
            encounter_id: row.get("encounter_id"),
            category: AttachmentCategory::from_pg_str(&cat_raw)?,
            file_name: row.get("file_name"),
            mime_type: row.get("mime_type"),
            file_size_bytes: row.get("file_size_bytes"),
            ocr_status: OcrStatus::from_pg_str(&ocr_raw)?,
            ocr_extracted_data: row.get("ocr_extracted_data"),
            created_at: row.get("created_at"),
            scan_status: AttachmentScanStatus::from_pg_str(&scan_raw)?,
            scanned_at: row.get("scanned_at"),
        },
    })
}
