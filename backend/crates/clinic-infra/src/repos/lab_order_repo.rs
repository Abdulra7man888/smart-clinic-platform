//! SQL-only repository for Lab & Imaging Orders, Structured Biomarker Results,
//! Priority Abnormal Review Queues, and External Lab PDF OCR Registration (`SCR-023`, `SCR-034`).

use crate::{db::map_sqlx_error, repos::attachment_repo};
use chrono::Utc;
use clinic_domain::{
    ehr_clinical::{
        attachments::{AttachmentScanStatus, OcrStatus},
        chart::LabOrderView,
        notes_encounters::EncounterStatus,
    },
    prescriptions_labs::labs::{
        LabOrderInput, LabOrderStatus, LabResultInput, LabResultView, SampleCollectedInput,
    },
    shared::{error::DomainError, pagination::CursorPageMeta},
};
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct LabOrderLockRow {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub encounter_id: Uuid,
    pub encounter_status: EncounterStatus,
    pub patient_id: Uuid,
    pub doctor_id: Uuid,
    pub order_number: String,
    pub test_name: String,
    pub status: LabOrderStatus,
}

const LAB_ORDER_SELECT: &str = r#"
    lo.id, lo.encounter_id, lo.patient_id, lo.doctor_id, lo.order_number,
    lo.order_category::TEXT AS order_category, lo.test_code, lo.test_name,
    lo.priority::TEXT AS priority, lo.status::TEXT AS status,
    lo.clinical_indication, lo.fasting_required, lo.external_lab_name,
    lo.sample_collected_at, lo.result_received_at, lo.reviewed_at,
    EXISTS (
        SELECT 1 FROM lab_results lr
        WHERE lr.lab_order_id = lo.id AND lr.is_abnormal = TRUE
    ) AS has_abnormal_results
"#;

const LAB_RESULT_COLS: &str = r#"
    id, lab_order_id, attachment_id, biomarker_code, biomarker_name,
    value_numeric::DOUBLE PRECISION AS value_numeric, value_text, unit,
    reference_range_low::DOUBLE PRECISION AS reference_range_low,
    reference_range_high::DOUBLE PRECISION AS reference_range_high,
    reference_range_text, abnormal_flag::TEXT AS abnormal_flag,
    is_abnormal, extracted_by_ai_ocr,
    ocr_confidence::DOUBLE PRECISION AS ocr_confidence, observed_at
"#;

pub async fn insert_lab_order(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    encounter_id: Uuid,
    patient_id: Uuid,
    doctor_id: Uuid,
    order_number: &str,
    input: &LabOrderInput,
) -> Result<LabOrderView, DomainError> {
    let row = sqlx::query(
        r#"
        INSERT INTO lab_orders (
            clinic_id, encounter_id, patient_id, doctor_id,
            order_number, order_category, test_code, test_name,
            priority, clinical_indication, fasting_required
        )
        VALUES (
            $1, $2, $3, $4,
            $5, $6::lab_order_category, $7, $8,
            $9::referral_urgency, $10, $11
        )
        RETURNING id, encounter_id, patient_id, doctor_id, order_number,
                  order_category::TEXT AS order_category, test_code, test_name,
                  priority::TEXT AS priority, status::TEXT AS status,
                  clinical_indication, fasting_required, external_lab_name,
                  sample_collected_at, result_received_at, reviewed_at,
                  FALSE AS has_abnormal_results
        "#,
    )
    .bind(clinic_id)
    .bind(encounter_id)
    .bind(patient_id)
    .bind(doctor_id)
    .bind(order_number)
    .bind(input.order_category.as_pg_str())
    .bind(input.test_code.trim())
    .bind(input.test_name.trim())
    .bind(input.priority.as_pg_str())
    .bind(opt_trim(input.clinical_indication.as_deref()))
    .bind(input.fasting_required)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(row_to_lab_order(row))
}

pub async fn get_lab_order_meta(
    tx: &mut Transaction<'_, Postgres>,
    order_id: Uuid,
) -> Result<Option<LabOrderLockRow>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT lo.id, lo.clinic_id, lo.encounter_id, e.status::TEXT AS encounter_status,
               lo.patient_id, lo.doctor_id, lo.order_number, lo.test_name,
               lo.status::TEXT AS status
        FROM lab_orders lo
        JOIN encounters e ON e.id = lo.encounter_id
        WHERE lo.id = $1
        "#,
    )
    .bind(order_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    row.map(row_to_lock).transpose()
}

pub async fn lock_lab_order_for_update(
    tx: &mut Transaction<'_, Postgres>,
    order_id: Uuid,
) -> Result<Option<LabOrderLockRow>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT lo.id, lo.clinic_id, lo.encounter_id, e.status::TEXT AS encounter_status,
               lo.patient_id, lo.doctor_id, lo.order_number, lo.test_name,
               lo.status::TEXT AS status
        FROM lab_orders lo
        JOIN encounters e ON e.id = lo.encounter_id
        WHERE lo.id = $1
        FOR UPDATE OF lo
        "#,
    )
    .bind(order_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    row.map(row_to_lock).transpose()
}

pub async fn find_lab_order_by_number_for_update(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    order_number: &str,
) -> Result<Option<LabOrderLockRow>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT lo.id, lo.clinic_id, lo.encounter_id, e.status::TEXT AS encounter_status,
               lo.patient_id, lo.doctor_id, lo.order_number, lo.test_name,
               lo.status::TEXT AS status
        FROM lab_orders lo
        JOIN encounters e ON e.id = lo.encounter_id
        WHERE lo.clinic_id = $1 AND lo.order_number = $2
        FOR UPDATE OF lo
        "#,
    )
    .bind(clinic_id)
    .bind(order_number.trim())
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    row.map(row_to_lock).transpose()
}

/// Keyset cursor paginated clinic/doctor diagnostic review queue (`O(log N + k)`).
pub async fn list_doctor_lab_orders(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    doctor_id: Option<Uuid>,
    status_filter: Option<LabOrderStatus>,
    abnormal_only: bool,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<LabOrderView>, CursorPageMeta), DomainError> {
    let clamped = limit.clamp(1, 100);
    let sql = format!(
        r#"
        SELECT {LAB_ORDER_SELECT}
        FROM lab_orders lo
        WHERE lo.clinic_id = $1
          AND ($2::uuid IS NULL OR lo.doctor_id = $2)
          AND ($3::lab_order_status IS NULL OR lo.status = $3::lab_order_status)
          AND (
              NOT $4
              OR EXISTS (
                  SELECT 1 FROM lab_results lr
                  WHERE lr.lab_order_id = lo.id AND lr.is_abnormal = TRUE
              )
          )
          AND ($5::uuid IS NULL OR lo.id < $5)
        ORDER BY lo.id DESC
        LIMIT $6
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(doctor_id)
        .bind(status_filter.map(LabOrderStatus::as_pg_str))
        .bind(abnormal_only)
        .bind(cursor)
        .bind(clamped + 1)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut items: Vec<LabOrderView> = rows.into_iter().map(row_to_lab_order).collect();
    let meta = CursorPageMeta::from_items(&mut items, clamped, |o| o.id);
    Ok((items, meta))
}

pub async fn list_encounter_lab_orders(
    tx: &mut Transaction<'_, Postgres>,
    encounter_id: Uuid,
) -> Result<Vec<LabOrderView>, DomainError> {
    let sql = format!(
        "SELECT {LAB_ORDER_SELECT} FROM lab_orders lo WHERE lo.encounter_id = $1 ORDER BY lo.created_at DESC"
    );
    let rows = sqlx::query(&sql)
        .bind(encounter_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(rows.into_iter().map(row_to_lab_order).collect())
}

pub async fn list_patient_lab_orders(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<LabOrderView>, CursorPageMeta), DomainError> {
    let clamped = limit.clamp(1, 100);
    let sql = format!(
        r#"
        SELECT {LAB_ORDER_SELECT}
        FROM lab_orders lo
        WHERE lo.patient_id = $1
          AND ($2::uuid IS NULL OR lo.id < $2)
        ORDER BY lo.id DESC
        LIMIT $3
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(patient_id)
        .bind(cursor)
        .bind(clamped + 1)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut items: Vec<LabOrderView> = rows.into_iter().map(row_to_lab_order).collect();
    let meta = CursorPageMeta::from_items(&mut items, clamped, |o| o.id);
    Ok((items, meta))
}

pub async fn mark_sample_collected(
    tx: &mut Transaction<'_, Postgres>,
    order_id: Uuid,
    input: &SampleCollectedInput,
) -> Result<LabOrderView, DomainError> {
    let collected_at = input.sample_collected_at.unwrap_or_else(Utc::now);
    let sql = format!(
        r#"
        UPDATE lab_orders lo
        SET status = 'SampleCollected'::lab_order_status,
            sample_collected_at = $2,
            external_lab_name = COALESCE($3, external_lab_name),
            external_order_ref = COALESCE($4, external_order_ref)
        WHERE lo.id = $1 AND lo.status = 'Ordered'::lab_order_status
        RETURNING {LAB_ORDER_SELECT}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(order_id)
        .bind(collected_at)
        .bind(opt_trim(input.external_lab_name.as_deref()))
        .bind(opt_trim(input.external_order_ref.as_deref()))
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_lab_order(row))
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_lab_results_and_receive(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    order_id: Uuid,
    patient_id: Uuid,
    external_order_ref: Option<&str>,
    results: &[LabResultInput],
    extracted_by_ai_ocr: bool,
    ocr_confidence: Option<f64>,
) -> Result<(LabOrderView, Vec<LabResultView>), DomainError> {
    let mut inserted = Vec::with_capacity(results.len());
    let res_sql = format!(
        r#"
        INSERT INTO lab_results (
            clinic_id, lab_order_id, patient_id, attachment_id,
            biomarker_code, biomarker_name, value_numeric, value_text, unit,
            reference_range_low, reference_range_high, reference_range_text,
            abnormal_flag, is_abnormal, extracted_by_ai_ocr, ocr_confidence, observed_at
        )
        VALUES (
            $1, $2, $3, $4,
            $5, $6, $7::DOUBLE PRECISION::NUMERIC(14,4), $8, $9,
            $10::DOUBLE PRECISION::NUMERIC(14,4), $11::DOUBLE PRECISION::NUMERIC(14,4), $12,
            $13::lab_abnormal_flag, $14, $15, $16::DOUBLE PRECISION::NUMERIC(4,3), $17
        )
        RETURNING {LAB_RESULT_COLS}
        "#
    );

    for item in results {
        let row = sqlx::query(&res_sql)
            .bind(clinic_id)
            .bind(order_id)
            .bind(patient_id)
            .bind(item.attachment_id)
            .bind(opt_trim(item.biomarker_code.as_deref()))
            .bind(item.biomarker_name.trim())
            .bind(item.value_numeric)
            .bind(opt_trim(item.value_text.as_deref()))
            .bind(opt_trim(item.unit.as_deref()))
            .bind(item.reference_range_low)
            .bind(item.reference_range_high)
            .bind(opt_trim(item.reference_range_text.as_deref()))
            .bind(item.abnormal_flag.as_pg_str())
            .bind(item.abnormal_flag.is_abnormal())
            .bind(extracted_by_ai_ocr)
            .bind(ocr_confidence)
            .bind(item.observed_at.unwrap_or_else(Utc::now))
            .fetch_one(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
        inserted.push(row_to_lab_result(row));
    }

    let upd_sql = format!(
        r#"
        UPDATE lab_orders lo
        SET status = 'ResultReceived'::lab_order_status,
            result_received_at = COALESCE(result_received_at, now()),
            external_order_ref = COALESCE($2, external_order_ref)
        WHERE lo.id = $1
          AND lo.status IN ('SampleCollected'::lab_order_status, 'ResultReceived'::lab_order_status)
        RETURNING {LAB_ORDER_SELECT}
        "#
    );
    let order_row = sqlx::query(&upd_sql)
        .bind(order_id)
        .bind(opt_trim(external_order_ref))
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok((row_to_lab_order(order_row), inserted))
}

pub async fn list_lab_order_results(
    tx: &mut Transaction<'_, Postgres>,
    order_id: Uuid,
) -> Result<Vec<LabResultView>, DomainError> {
    let sql = format!(
        "SELECT {LAB_RESULT_COLS} FROM lab_results WHERE lab_order_id = $1 ORDER BY is_abnormal DESC, observed_at DESC, id ASC"
    );
    let rows = sqlx::query(&sql)
        .bind(order_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(rows.into_iter().map(row_to_lab_result).collect())
}

pub async fn mark_reviewed(
    tx: &mut Transaction<'_, Postgres>,
    order_id: Uuid,
    doctor_id: Uuid,
) -> Result<LabOrderView, DomainError> {
    let sql = format!(
        r#"
        UPDATE lab_orders lo
        SET status = 'ReviewedByDoctor'::lab_order_status,
            reviewed_at = now(),
            reviewed_by_doctor_id = $2
        WHERE lo.id = $1 AND lo.status = 'ResultReceived'::lab_order_status
        RETURNING {LAB_ORDER_SELECT}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(order_id)
        .bind(doctor_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_lab_order(row))
}

pub async fn cancel_lab_order(
    tx: &mut Transaction<'_, Postgres>,
    order_id: Uuid,
    reason: &str,
) -> Result<LabOrderView, DomainError> {
    let sql = format!(
        r#"
        UPDATE lab_orders lo
        SET status = 'Cancelled'::lab_order_status,
            cancelled_at = now(),
            cancellation_reason = $2
        WHERE lo.id = $1 AND lo.status = 'Ordered'::lab_order_status
        RETURNING {LAB_ORDER_SELECT}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(order_id)
        .bind(reason.trim())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_lab_order(row))
}

pub async fn verify_patient_clean_attachment(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    attachment_id: Uuid,
    trigger_ai_ocr: bool,
    caller_is_patient: bool,
    caller_clinic_id: Option<Uuid>,
) -> Result<attachment_repo::StoredAttachmentRow, DomainError> {
    let mut stored = attachment_repo::get_attachment_by_id(tx, attachment_id)
        .await?
        .filter(|a| {
            a.view.patient_id == Some(patient_id)
                && matches!(
                    a.view.scan_status,
                    AttachmentScanStatus::Clean | AttachmentScanStatus::PendingScan
                )
        })
        .ok_or_else(|| {
            DomainError::validation_field(
                "attachment_id",
                "ATTACHMENT_NOT_READY",
                "Attachment not found for patient or was blocked by malware security scanning",
            )
        })?;

    // Only update ocr_status in API tx when RLS UPDATE policy permits it;
    // otherwise app_worker updates ocr_status when consuming lab.ocr.extract.
    let can_update =
        caller_is_patient || (stored.clinic_id.is_some() && stored.clinic_id == caller_clinic_id);
    if trigger_ai_ocr && can_update {
        sqlx::query(
            "UPDATE medical_attachments SET ocr_status = 'Pending'::ocr_status WHERE id = $1",
        )
        .bind(attachment_id)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
        stored.view.ocr_status = OcrStatus::Pending;
    }

    Ok(stored)
}

/// Batched single-query check ensuring all linked result attachments belong to the patient and are Clean.
pub async fn verify_clean_attachments_batch(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    attachment_ids: &[Uuid],
) -> Result<(), DomainError> {
    if attachment_ids.is_empty() {
        return Ok(());
    }
    let found_count: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(DISTINCT id)
        FROM medical_attachments
        WHERE patient_id = $1
          AND scan_status = 'Clean'::attachment_scan_status
          AND id = ANY($2::uuid[])
        "#,
    )
    .bind(patient_id)
    .bind(attachment_ids)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let unique_expected = attachment_ids
        .iter()
        .collect::<std::collections::HashSet<_>>()
        .len() as i64;
    if found_count != unique_expected {
        return Err(DomainError::validation_field(
            "results.attachment_id",
            "ATTACHMENT_NOT_READY",
            "One or more linked lab attachments were not found for this patient or are not Clean",
        ));
    }
    Ok(())
}

fn opt_trim(val: Option<&str>) -> Option<&str> {
    val.map(str::trim).filter(|s| !s.is_empty())
}

fn row_to_lock(r: PgRow) -> Result<LabOrderLockRow, DomainError> {
    let enc_st: String = r.get("encounter_status");
    let lab_st: String = r.get("status");
    Ok(LabOrderLockRow {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        encounter_id: r.get("encounter_id"),
        encounter_status: EncounterStatus::from_pg_str(&enc_st)?,
        patient_id: r.get("patient_id"),
        doctor_id: r.get("doctor_id"),
        order_number: r.get("order_number"),
        test_name: r.get("test_name"),
        status: LabOrderStatus::from_pg_str(&lab_st)?,
    })
}

fn row_to_lab_order(r: PgRow) -> LabOrderView {
    LabOrderView {
        id: r.get("id"),
        encounter_id: r.get("encounter_id"),
        patient_id: r.get("patient_id"),
        doctor_id: r.get("doctor_id"),
        order_number: r.get("order_number"),
        order_category: r.get("order_category"),
        test_code: r.get("test_code"),
        test_name: r.get("test_name"),
        priority: r.get("priority"),
        status: r.get("status"),
        clinical_indication: r.get("clinical_indication"),
        fasting_required: r.get("fasting_required"),
        external_lab_name: r.get("external_lab_name"),
        sample_collected_at: r.get("sample_collected_at"),
        result_received_at: r.get("result_received_at"),
        reviewed_at: r.get("reviewed_at"),
        has_abnormal_results: r.get("has_abnormal_results"),
    }
}

fn row_to_lab_result(r: PgRow) -> LabResultView {
    LabResultView {
        id: r.get("id"),
        lab_order_id: r.get("lab_order_id"),
        attachment_id: r.get("attachment_id"),
        biomarker_code: r.get("biomarker_code"),
        biomarker_name: r.get("biomarker_name"),
        value_numeric: r.get("value_numeric"),
        value_text: r.get("value_text"),
        unit: r.get("unit"),
        reference_range_low: r.get("reference_range_low"),
        reference_range_high: r.get("reference_range_high"),
        reference_range_text: r.get("reference_range_text"),
        abnormal_flag: r.get("abnormal_flag"),
        is_abnormal: r.get("is_abnormal"),
        extracted_by_ai_ocr: r.get("extracted_by_ai_ocr"),
        ocr_confidence: r.get("ocr_confidence"),
        observed_at: r.get("observed_at"),
    }
}
