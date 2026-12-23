//! Background Worker Jobs for Milestone 3 Slice 4:
//! - Job #9 (Part 2): `attachment_clamav_and_lab_ocr_worker` — Lab PDF AI OCR extraction (`lab.ocr.extract`)
//! - Job #6: `reminder_and_adherence_dispatcher` — Upcoming CarePlanTask adherence reminders

use clinic_domain::prescriptions_labs::labs::LabAbnormalFlag;
use clinic_infra::adapters::AdapterRegistry;
use serde_json::Value;
use sqlx::{PgPool, Row};
use tracing::{info, warn};
use uuid::Uuid;

/// Processes `lab.ocr.extract`: runs AI OCR outside any open DB transaction (AD-10),
/// persists `ocr_extracted_data` on `medical_attachments`, and populates structured
/// `lab_results` rows when a `lab_order_id` is linked.
pub(super) async fn handle_lab_ocr_extract(
    pool: &PgPool,
    adapters: &AdapterRegistry,
    event_id: Uuid,
    data: &Value,
) -> Result<(), String> {
    let attachment_id = data
        .get("attachment_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| "missing attachment_id in lab.ocr.extract".to_string())?;
    let linked_order_id = data
        .get("lab_order_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok());

    let row = sqlx::query(
        r#"
        SELECT id, clinic_id, patient_id, storage_key,
               scan_status::TEXT AS scan_status, ocr_status::TEXT AS ocr_status
        FROM medical_attachments
        WHERE id = $1
        "#,
    )
    .bind(attachment_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("failed to load attachment {attachment_id}: {e}"))?;

    let Some(row) = row else {
        warn!(%event_id, %attachment_id, "lab OCR attachment missing; acknowledging");
        return Ok(());
    };

    let scan_status: String = row.get("scan_status");
    match scan_status.as_str() {
        "Clean" => {}
        "Infected" | "ScanFailed" => {
            let _ = sqlx::query(
                "UPDATE medical_attachments SET ocr_status = 'Failed'::ocr_status WHERE id = $1",
            )
            .bind(attachment_id)
            .execute(pool)
            .await;
            warn!(%event_id, %attachment_id, %scan_status, "aborting lab OCR on non-clean quarantined attachment");
            return Ok(());
        }
        _ => {
            return Err(format!(
                "attachment {attachment_id} scan_status is {scan_status}; waiting for Clean promotion"
            ));
        }
    }
    let storage_key: String = row.get("storage_key");
    let patient_id: Option<Uuid> = row.get("patient_id");

    // Step 1: Execute external AI OCR adapter outside any DB transaction (AD-10)
    let extracted = adapters
        .ai_clinical
        .extract_lab_ocr(attachment_id, &storage_key)
        .await
        .map_err(|e| format!("AI OCR extraction failed for {attachment_id}: {e}"))?;

    // Step 2: Persist extracted JSON & optional structured lab_results in one ACID transaction
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| format!("begin lab OCR tx: {e}"))?;

    sqlx::query(
        r#"
        UPDATE medical_attachments
        SET ocr_status = 'Completed'::ocr_status,
            ocr_extracted_data = $2
        WHERE id = $1
        "#,
    )
    .bind(attachment_id)
    .bind(&extracted)
    .execute(&mut *tx)
    .await
    .map_err(|e| format!("update medical_attachments OCR: {e}"))?;

    let mut inserted_count: usize = 0;
    if let (Some(order_id), Some(pid)) = (linked_order_id, patient_id) {
        let ord = sqlx::query(
            "SELECT clinic_id, status::TEXT AS status FROM lab_orders WHERE id = $1 AND patient_id = $2 FOR UPDATE",
        )
        .bind(order_id)
        .bind(pid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| format!("lock lab_order {order_id}: {e}"))?;

        if let Some(ord_row) = ord {
            let ord_clinic_id: Uuid = ord_row.get("clinic_id");
            let ord_status: String = ord_row.get("status");
            if matches!(
                ord_status.as_str(),
                "Ordered" | "SampleCollected" | "ResultReceived"
            ) {
                if ord_status == "Ordered" {
                    sqlx::query(
                        "UPDATE lab_orders SET status = 'SampleCollected'::lab_order_status, sample_collected_at = COALESCE(sample_collected_at, now()) WHERE id = $1",
                    )
                    .bind(order_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| format!("advance lab_order to SampleCollected: {e}"))?;
                }

                if let Some(items) = extracted.get("items").and_then(Value::as_array) {
                    for item in items.iter().take(100) {
                        let Some(name) = item
                            .get("biomarker_name")
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        else {
                            continue;
                        };
                        let val_num = item.get("value_numeric").and_then(Value::as_f64);
                        let val_txt = item.get("value_text").and_then(Value::as_str);
                        if val_num.is_none() && val_txt.is_none() {
                            continue;
                        }
                        let flag = item
                            .get("abnormal_flag")
                            .and_then(Value::as_str)
                            .map(LabAbnormalFlag::from_str_lossy)
                            .unwrap_or(LabAbnormalFlag::Normal);
                        let conf = item
                            .get("ocr_confidence")
                            .and_then(Value::as_f64)
                            .map(|c| c.clamp(0.0, 1.0));

                        sqlx::query(
                            r#"
                            INSERT INTO lab_results (
                                clinic_id, lab_order_id, patient_id, attachment_id,
                                biomarker_code, biomarker_name, value_numeric, value_text, unit,
                                reference_range_low, reference_range_high, reference_range_text,
                                abnormal_flag, is_abnormal, extracted_by_ai_ocr, ocr_confidence
                            )
                            VALUES (
                                $1, $2, $3, $4,
                                $5, $6, $7::DOUBLE PRECISION::NUMERIC(14,4), $8, $9,
                                $10::DOUBLE PRECISION::NUMERIC(14,4), $11::DOUBLE PRECISION::NUMERIC(14,4), $12,
                                $13::lab_abnormal_flag, $14, TRUE, $15::DOUBLE PRECISION::NUMERIC(4,3)
                            )
                            "#,
                        )
                        .bind(ord_clinic_id)
                        .bind(order_id)
                        .bind(pid)
                        .bind(attachment_id)
                        .bind(item.get("biomarker_code").and_then(Value::as_str))
                        .bind(name)
                        .bind(val_num)
                        .bind(val_txt)
                        .bind(item.get("unit").and_then(Value::as_str))
                        .bind(item.get("reference_range_low").and_then(Value::as_f64))
                        .bind(item.get("reference_range_high").and_then(Value::as_f64))
                        .bind(item.get("reference_range_text").and_then(Value::as_str))
                        .bind(flag.as_pg_str())
                        .bind(flag.is_abnormal())
                        .bind(conf)
                        .execute(&mut *tx)
                        .await
                        .map_err(|e| format!("insert OCR lab_result: {e}"))?;
                        inserted_count += 1;
                    }
                }

                if inserted_count > 0 {
                    sqlx::query(
                        "UPDATE lab_orders SET status = 'ResultReceived'::lab_order_status, result_received_at = COALESCE(result_received_at, now()) WHERE id = $1 AND status IN ('SampleCollected'::lab_order_status, 'ResultReceived'::lab_order_status)",
                    )
                    .bind(order_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| format!("mark lab_order ResultReceived after OCR: {e}"))?;
                }
            }
        }
    }

    tx.commit()
        .await
        .map_err(|e| format!("commit lab OCR tx: {e}"))?;
    info!(%event_id, %attachment_id, inserted_count, "Lab PDF AI OCR extraction completed");
    Ok(())
}

/// Job #6 (`reminder_and_adherence_dispatcher`): Dispatches idempotent in-app adherence reminders
/// for upcoming `CarePlanTask` rows due within the next 24 hours.
pub async fn sweep_care_plan_adherence_reminders(pool: &PgPool, adapters: &AdapterRegistry) {
    let rows = match sqlx::query(
        r#"
        SELECT t.id, t.clinic_id, t.title, p.user_id AS patient_user_id
        FROM care_plan_tasks t
        JOIN patients p ON p.id = t.patient_id
        WHERE t.status IN ('Pending'::care_plan_task_status, 'InProgress'::care_plan_task_status)
          AND t.due_at <= now() + INTERVAL '24 hours'
          AND p.user_id IS NOT NULL
          AND NOT EXISTS (
              SELECT 1 FROM notifications n
              WHERE n.reference_entity_type = 'CarePlanTask'
                AND n.reference_entity_id = t.id
                AND n.created_at >= now() - INTERVAL '24 hours'
          )
        ORDER BY t.due_at ASC
        LIMIT 50
        "#,
    )
    .fetch_all(pool)
    .await
    {
        Ok(r) => r,
        Err(err) => {
            warn!(error = %err, "failed to scan upcoming care_plan_tasks for adherence reminders");
            return;
        }
    };

    for row in rows {
        let task_id: Uuid = row.get("id");
        let clinic_id: Uuid = row.get("clinic_id");
        let title: String = row.get("title");
        let user_id: Uuid = row.get("patient_user_id");

        let en_title = "Upcoming Health Goal Reminder";
        let ar_title = "تذكير بهدف خطة الرعاية";
        let en_body = format!("Reminder to complete your care plan task: {title}");
        let ar_body = format!("تذكير بإكمال مهمة خطة الرعاية: {title}");

        if let Err(err) = sqlx::query(
            r#"
            INSERT INTO notifications (
                clinic_id, user_id, channel, category, priority,
                title, title_ar, body, body_ar, deep_link_path,
                reference_entity_type, reference_entity_id, delivery_status, sent_at
            )
            VALUES (
                $1, $2, 'InApp'::notification_channel, 'Reminder24h'::notification_category,
                'Normal'::notification_priority, $3, $4, $5, $6, '/patient/records/care-plans',
                'CarePlanTask', $7, 'Sent'::notification_delivery_status, now()
            )
            "#,
        )
        .bind(clinic_id)
        .bind(user_id)
        .bind(en_title)
        .bind(ar_title)
        .bind(&en_body)
        .bind(&ar_body)
        .bind(task_id)
        .execute(pool)
        .await
        {
            warn!(%task_id, error = %err, "failed to persist care plan adherence notification");
            continue;
        }

        let _ = adapters
            .notifications
            .dispatch("InApp", &user_id.to_string(), en_title, &en_body)
            .await;
    }
}
