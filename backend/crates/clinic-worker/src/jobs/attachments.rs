//! Background Worker Job #9 (Part 1): Quarantined Attachment Malware Scanner (`ClamAV`)
//! & Quarantine-to-Clinical S3 Promotion Pipeline (`attachment.upload.confirmed`).

use clinic_domain::ehr_clinical::attachments::{derive_clinical_storage_key, AttachmentScanStatus};
use clinic_infra::adapters::{clamav::MalwareScanOutcome, AdapterRegistry};
use serde_json::Value;
use sqlx::{PgPool, Row};
use tracing::{info, warn};
use uuid::Uuid;

pub(super) async fn handle_attachment_upload_confirmed(
    pool: &PgPool,
    adapters: &AdapterRegistry,
    event_id: Uuid,
    clinic_id: Option<Uuid>,
    data: &Value,
) -> Result<(), String> {
    let attachment_id = data
        .get("attachment_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| {
            "missing or invalid attachment_id in attachment.upload.confirmed".to_string()
        })?;

    let row = sqlx::query(
        r#"
        SELECT id, clinic_id, patient_id, uploaded_by_user_id, file_name, mime_type,
               storage_key, sha256_checksum, scan_status::TEXT AS scan_status
        FROM medical_attachments
        WHERE id = $1
        "#,
    )
    .bind(attachment_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("failed to load attachment {attachment_id}: {e}"))?;

    let Some(row) = row else {
        warn!(%event_id, %attachment_id, "attachment row missing; acknowledging event");
        return Ok(());
    };

    let scan_raw: String = row.get("scan_status");
    let current_status = AttachmentScanStatus::from_pg_str(&scan_raw).map_err(|e| e.to_string())?;
    if matches!(
        current_status,
        AttachmentScanStatus::Clean | AttachmentScanStatus::Infected
    ) {
        info!(%event_id, %attachment_id, status = %scan_raw, "attachment already finalized; skipping");
        return Ok(());
    }

    let row_clinic_id: Option<Uuid> = row.get("clinic_id");
    let eff_clinic_id = row_clinic_id.or(clinic_id);
    let patient_id: Option<Uuid> = row.get("patient_id");
    let uploaded_by_user_id: Option<Uuid> = row.get("uploaded_by_user_id");
    let file_name: String = row.get("file_name");
    let mime_type: String = row.get("mime_type");
    let quarantine_key: String = row.get("storage_key");
    let sha256_checksum: String = row.get("sha256_checksum");

    // Step 1: Execute ClamAV / MIME inspection outside any open DB transaction (AD-10)
    let outcome = adapters
        .malware_scanner
        .scan_object(&quarantine_key, &file_name, &mime_type, &sha256_checksum)
        .await
        .map_err(|e| e.to_string())?;

    match outcome {
        MalwareScanOutcome::Clean { detected_mime } => {
            current_status
                .transition_to(AttachmentScanStatus::Clean)
                .map_err(|e| e.to_string())?;
            let clinical_key = derive_clinical_storage_key(&quarantine_key);

            adapters
                .storage
                .promote_from_quarantine(&quarantine_key, &clinical_key)
                .await
                .map_err(|e| format!("failed to promote attachment {attachment_id}: {e}"))?;

            sqlx::query(
                r#"
                UPDATE medical_attachments
                SET scan_status = 'Clean'::attachment_scan_status,
                    scanned_at = now(),
                    storage_key = $2
                WHERE id = $1
                  AND scan_status IN ('PendingScan'::attachment_scan_status, 'ScanFailed'::attachment_scan_status)
                "#,
            )
            .bind(attachment_id)
            .bind(&clinical_key)
            .execute(pool)
            .await
            .map_err(|e| format!("failed to mark attachment clean: {e}"))?;

            emit_worker_attachment_audit(
                pool,
                eff_clinic_id,
                attachment_id,
                patient_id,
                "Info",
                serde_json::json!({
                    "scan_status": "Clean",
                    "detected_mime": detected_mime,
                    "promoted_key": clinical_key,
                }),
            )
            .await;

            info!(%event_id, %attachment_id, %clinical_key, "attachment passed ClamAV and promoted to clinical/");
            Ok(())
        }
        MalwareScanOutcome::Infected { signature } => {
            current_status
                .transition_to(AttachmentScanStatus::Infected)
                .map_err(|e| e.to_string())?;

            if let Err(err) = adapters.storage.delete_object(&quarantine_key).await {
                warn!(%attachment_id, %quarantine_key, error = %err, "failed to delete infected blob from quarantine");
            }

            sqlx::query(
                r#"
                UPDATE medical_attachments
                SET scan_status = 'Infected'::attachment_scan_status,
                    scanned_at = now()
                WHERE id = $1
                "#,
            )
            .bind(attachment_id)
            .execute(pool)
            .await
            .map_err(|e| format!("failed to mark attachment infected: {e}"))?;

            emit_worker_attachment_audit(
                pool,
                eff_clinic_id,
                attachment_id,
                patient_id,
                "High",
                serde_json::json!({
                    "scan_status": "Infected",
                    "malware_signature": signature,
                    "file_name": file_name,
                }),
            )
            .await;

            if let Some(uid) = uploaded_by_user_id {
                notify_infected_upload(pool, eff_clinic_id, uid, attachment_id, &file_name).await;
            }

            warn!(%event_id, %attachment_id, %signature, "attachment quarantined as INFECTED and purged");
            Ok(())
        }
        MalwareScanOutcome::ScanFailed { reason } => {
            let _ = sqlx::query(
                r#"
                UPDATE medical_attachments
                SET scan_status = 'ScanFailed'::attachment_scan_status,
                    scanned_at = now()
                WHERE id = $1
                "#,
            )
            .bind(attachment_id)
            .execute(pool)
            .await;

            warn!(%event_id, %attachment_id, %reason, "ClamAV scan failed; returning error for outbox retry");
            Err(reason)
        }
    }
}

async fn emit_worker_attachment_audit(
    pool: &PgPool,
    clinic_id: Option<Uuid>,
    attachment_id: Uuid,
    patient_id: Option<Uuid>,
    severity: &str,
    metadata: Value,
) {
    let _ = sqlx::query(
        r#"
        SELECT emit_audit_log(
            $1, NULL, 'System', 'PHIUpdate'::audit_action, $2::audit_severity,
            'MedicalAttachment', $3, $4, NULL::inet, NULL::text, NULL::uuid,
            NULL::varchar, NULL::varchar, 'Success', $5
        )
        "#,
    )
    .bind(clinic_id)
    .bind(severity)
    .bind(attachment_id)
    .bind(patient_id)
    .bind(metadata)
    .execute(pool)
    .await;
}

async fn notify_infected_upload(
    pool: &PgPool,
    clinic_id: Option<Uuid>,
    user_id: Uuid,
    attachment_id: Uuid,
    file_name: &str,
) {
    let title = "File Upload Rejected — Security Scan Alert";
    let title_ar = "تم رفض الملف المرفوع — تنبيه فحص أمني";
    let body = format!(
        "Uploaded file '{file_name}' failed malware inspection and was permanently removed from quarantine."
    );
    let body_ar = format!(
        "فشل الملف '{file_name}' في الفحص الأمني للبرمجيات الضارة وتمت إزالته نهائياً من الحجر الصحي."
    );

    let _ = sqlx::query(
        r#"
        INSERT INTO notifications (
            clinic_id, user_id, channel, category, priority,
            title, title_ar, body, body_ar, deep_link_path,
            reference_entity_type, reference_entity_id, delivery_status, sent_at
        )
        VALUES (
            $1, $2, 'InApp'::notification_channel, 'SecurityAlert'::notification_category,
            'High'::notification_priority, $3, $4, $5, $6, '/notifications',
            'MedicalAttachment', $7, 'Sent'::notification_delivery_status, now()
        )
        "#,
    )
    .bind(clinic_id)
    .bind(user_id)
    .bind(title)
    .bind(title_ar)
    .bind(&body)
    .bind(&body_ar)
    .bind(attachment_id)
    .execute(pool)
    .await;
}
