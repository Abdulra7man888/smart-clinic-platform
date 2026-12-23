//! SQL-only repository for E-Prescriptions, Prescription Items, CDS Data Hydration,
//! Public QR Verification, and Pharmacy Dispensing (`SCR-005`, `SCR-022`, `SCR-033`).

use crate::db::map_sqlx_error;
pub use crate::repos::prescription_cds_repo::{
    load_cds_context, verify_prescription_by_qr, CdsLoadedContext,
};
use chrono::{DateTime, NaiveDate, Utc};
use clinic_domain::{
    ehr_clinical::{
        chart::{PrescriptionItemView, PrescriptionView},
        notes_encounters::EncounterStatus,
    },
    prescriptions_labs::{
        cds::{CdsAlertView, CdsDrugProfile},
        prescriptions::{PrescriptionItemInput, PrescriptionStatus},
    },
    shared::{error::DomainError, pagination::CursorPageMeta},
};
use serde_json::Value;
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct PrescriptionLockRow {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub encounter_id: Uuid,
    pub encounter_status: EncounterStatus,
    pub patient_id: Uuid,
    pub doctor_id: Uuid,
    pub prescription_number: String,
    pub status: PrescriptionStatus,
    pub expires_at: Option<NaiveDate>,
    pub pdf_storage_key: Option<String>,
    pub dispensed_by_pharmacy_ref: Option<String>,
}

const RX_COLS: &str = r#"
    id, encounter_id, patient_id, doctor_id, replaces_prescription_id,
    prescription_number, status::TEXT AS status, qr_verification_hash,
    signed_at, expires_at, selected_pharmacy_name, dispensed_at,
    revoked_at, revocation_reason, cds_override_logged, cds_override_reason
"#;

const ITEM_COLS: &str = r#"
    id, prescription_id, formulary_drug_id, drug_name_snapshot,
    strength_snapshot, dosage_form_snapshot, dosage_instruction,
    frequency, duration_days, quantity::DOUBLE PRECISION AS quantity,
    refills_allowed, special_instructions, cds_alerts_detected,
    cds_override_reason
"#;

pub async fn verify_replaces_prescription(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    patient_id: Uuid,
    replaces_id: Option<Uuid>,
) -> Result<(), DomainError> {
    let Some(rid) = replaces_id else {
        return Ok(());
    };
    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM prescriptions WHERE id = $1 AND clinic_id = $2 AND patient_id = $3)",
    )
    .bind(rid)
    .bind(clinic_id)
    .bind(patient_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    if !exists {
        return Err(DomainError::validation_field(
            "replaces_prescription_id",
            "INVALID_REPLACES_RX",
            "replaces_prescription_id must reference an existing prescription for this patient in the active clinic",
        ));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_draft_prescription(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    encounter_id: Uuid,
    patient_id: Uuid,
    doctor_id: Uuid,
    replaces_prescription_id: Option<Uuid>,
    prescription_number: &str,
    expires_at: Option<NaiveDate>,
) -> Result<PrescriptionView, DomainError> {
    let sql = format!(
        r#"
        INSERT INTO prescriptions (
            clinic_id, encounter_id, patient_id, doctor_id,
            replaces_prescription_id, prescription_number, status, expires_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, 'Draft'::prescription_status, $7)
        RETURNING {RX_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(encounter_id)
        .bind(patient_id)
        .bind(doctor_id)
        .bind(replaces_prescription_id)
        .bind(prescription_number)
        .bind(expires_at)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok(row_to_rx(row, Vec::new()))
}

pub async fn insert_prescription_item(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    prescription_id: Uuid,
    drug: &CdsDrugProfile,
    input: &PrescriptionItemInput,
    alerts: &[CdsAlertView],
) -> Result<PrescriptionItemView, DomainError> {
    let alerts_json =
        serde_json::to_value(alerts).map_err(|e| DomainError::Internal(e.to_string()))?;
    let sql = format!(
        r#"
        INSERT INTO prescription_items (
            clinic_id, prescription_id, formulary_drug_id,
            drug_name_snapshot, strength_snapshot, dosage_form_snapshot,
            dosage_instruction, frequency, duration_days, quantity,
            refills_allowed, special_instructions, cds_alerts_detected, cds_override_reason
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10::DOUBLE PRECISION::NUMERIC(8,2), $11, $12, $13, $14)
        RETURNING {ITEM_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(prescription_id)
        .bind(drug.id)
        .bind(drug.display_name())
        .bind(&drug.strength)
        .bind(&drug.dosage_form)
        .bind(input.dosage_instruction.trim())
        .bind(input.frequency.trim())
        .bind(input.duration_days)
        .bind(input.quantity)
        .bind(input.refills_allowed)
        .bind(opt_trim(input.special_instructions.as_deref()))
        .bind(alerts_json)
        .bind(opt_trim(input.cds_override_reason.as_deref()))
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok(row_to_item(row))
}

pub async fn get_prescription_meta(
    tx: &mut Transaction<'_, Postgres>,
    rx_id: Uuid,
) -> Result<Option<PrescriptionLockRow>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT rx.id, rx.clinic_id, rx.encounter_id, e.status::TEXT AS encounter_status,
               rx.patient_id, rx.doctor_id, rx.prescription_number,
               rx.status::TEXT AS status, rx.expires_at, rx.pdf_storage_key,
               rx.dispensed_by_pharmacy_ref
        FROM prescriptions rx
        JOIN encounters e ON e.id = rx.encounter_id
        WHERE rx.id = $1
        "#,
    )
    .bind(rx_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    row.map(row_to_lock).transpose()
}

pub async fn lock_prescription_for_update(
    tx: &mut Transaction<'_, Postgres>,
    rx_id: Uuid,
) -> Result<Option<PrescriptionLockRow>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT rx.id, rx.clinic_id, rx.encounter_id, e.status::TEXT AS encounter_status,
               rx.patient_id, rx.doctor_id, rx.prescription_number,
               rx.status::TEXT AS status, rx.expires_at, rx.pdf_storage_key,
               rx.dispensed_by_pharmacy_ref
        FROM prescriptions rx
        JOIN encounters e ON e.id = rx.encounter_id
        WHERE rx.id = $1
        FOR UPDATE OF rx
        "#,
    )
    .bind(rx_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    row.map(row_to_lock).transpose()
}

pub async fn find_prescription_by_number_for_update(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    prescription_number: &str,
) -> Result<Option<PrescriptionLockRow>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT rx.id, rx.clinic_id, rx.encounter_id, e.status::TEXT AS encounter_status,
               rx.patient_id, rx.doctor_id, rx.prescription_number,
               rx.status::TEXT AS status, rx.expires_at, rx.pdf_storage_key,
               rx.dispensed_by_pharmacy_ref
        FROM prescriptions rx
        JOIN encounters e ON e.id = rx.encounter_id
        WHERE rx.clinic_id = $1 AND rx.prescription_number = $2
        FOR UPDATE OF rx
        "#,
    )
    .bind(clinic_id)
    .bind(prescription_number.trim())
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    row.map(row_to_lock).transpose()
}

pub async fn fetch_items_for_prescriptions(
    tx: &mut Transaction<'_, Postgres>,
    rx_ids: &[Uuid],
) -> Result<HashMap<Uuid, Vec<PrescriptionItemView>>, DomainError> {
    if rx_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let sql = format!(
        "SELECT {ITEM_COLS} FROM prescription_items WHERE prescription_id = ANY($1) ORDER BY created_at ASC, id ASC"
    );
    let rows = sqlx::query(&sql)
        .bind(rx_ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut map: HashMap<Uuid, Vec<PrescriptionItemView>> = HashMap::new();
    for r in rows {
        let it = row_to_item(r);
        map.entry(it.prescription_id).or_default().push(it);
    }
    Ok(map)
}

#[allow(clippy::too_many_arguments)]
pub async fn sign_prescription(
    tx: &mut Transaction<'_, Postgres>,
    rx_id: Uuid,
    qr_verification_hash: &str,
    digital_signature_hash: &str,
    pdf_storage_key: &str,
    expires_at: NaiveDate,
    cds_override_logged: bool,
    cds_override_reason: Option<&str>,
) -> Result<PrescriptionView, DomainError> {
    let sql = format!(
        r#"
        UPDATE prescriptions
        SET status = 'Signed'::prescription_status,
            signed_at = now(),
            expires_at = COALESCE(expires_at, $5),
            qr_verification_hash = $2,
            digital_signature_hash = $3,
            pdf_storage_key = $4,
            cds_override_logged = $6,
            cds_override_reason = $7
        WHERE id = $1 AND status = 'Draft'::prescription_status
        RETURNING {RX_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(rx_id)
        .bind(qr_verification_hash)
        .bind(digital_signature_hash)
        .bind(pdf_storage_key)
        .bind(expires_at)
        .bind(cds_override_logged)
        .bind(opt_trim(cds_override_reason))
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut items = fetch_items_for_prescriptions(tx, &[rx_id]).await?;
    Ok(row_to_rx(row, items.remove(&rx_id).unwrap_or_default()))
}

pub async fn revoke_prescription(
    tx: &mut Transaction<'_, Postgres>,
    rx_id: Uuid,
    revoked_by_doctor_id: Uuid,
    revocation_reason: &str,
) -> Result<PrescriptionView, DomainError> {
    let sql = format!(
        r#"
        UPDATE prescriptions
        SET status = 'Revoked'::prescription_status,
            revoked_at = now(),
            revoked_by_doctor_id = $2,
            revocation_reason = $3
        WHERE id = $1 AND status = 'Signed'::prescription_status
        RETURNING {RX_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(rx_id)
        .bind(revoked_by_doctor_id)
        .bind(revocation_reason.trim())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut items = fetch_items_for_prescriptions(tx, &[rx_id]).await?;
    Ok(row_to_rx(row, items.remove(&rx_id).unwrap_or_default()))
}

pub async fn select_pharmacy(
    tx: &mut Transaction<'_, Postgres>,
    rx_id: Uuid,
    pharmacy_name: &str,
    pharmacy_external_id: Option<&str>,
) -> Result<PrescriptionView, DomainError> {
    let sql = format!(
        r#"
        UPDATE prescriptions
        SET selected_pharmacy_name = $2,
            selected_pharmacy_external_id = $3
        WHERE id = $1 AND status = 'Signed'::prescription_status
        RETURNING {RX_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(rx_id)
        .bind(pharmacy_name.trim())
        .bind(opt_trim(pharmacy_external_id))
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut items = fetch_items_for_prescriptions(tx, &[rx_id]).await?;
    Ok(row_to_rx(row, items.remove(&rx_id).unwrap_or_default()))
}

pub async fn mark_dispensed(
    tx: &mut Transaction<'_, Postgres>,
    rx_id: Uuid,
    dispensed_by_pharmacy_ref: &str,
    dispensed_at: DateTime<Utc>,
) -> Result<PrescriptionView, DomainError> {
    let sql = format!(
        r#"
        UPDATE prescriptions
        SET status = 'Dispensed'::prescription_status,
            dispensed_at = $3,
            dispensed_by_pharmacy_ref = $2
        WHERE id = $1 AND status = 'Signed'::prescription_status
        RETURNING {RX_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(rx_id)
        .bind(dispensed_by_pharmacy_ref.trim())
        .bind(dispensed_at)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut items = fetch_items_for_prescriptions(tx, &[rx_id]).await?;
    Ok(row_to_rx(row, items.remove(&rx_id).unwrap_or_default()))
}

pub async fn get_prescription_by_id(
    tx: &mut Transaction<'_, Postgres>,
    rx_id: Uuid,
) -> Result<Option<PrescriptionView>, DomainError> {
    let sql = format!("SELECT {RX_COLS} FROM prescriptions WHERE id = $1");
    let Some(row) = sqlx::query(&sql)
        .bind(rx_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    else {
        return Ok(None);
    };
    let mut items = fetch_items_for_prescriptions(tx, &[rx_id]).await?;
    Ok(Some(row_to_rx(
        row,
        items.remove(&rx_id).unwrap_or_default(),
    )))
}

/// Keyset cursor paginated patient prescriptions with batched `ANY($1::uuid[])` items (`O(log N + k + I)`).
pub async fn list_patient_prescriptions(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<PrescriptionView>, CursorPageMeta), DomainError> {
    let clamped = limit.clamp(1, 100);
    let sql = format!(
        r#"
        SELECT {RX_COLS}
        FROM prescriptions
        WHERE patient_id = $1
          AND ($2::uuid IS NULL OR id < $2)
        ORDER BY id DESC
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

    let rx_ids: Vec<Uuid> = rows.iter().map(|r| r.get("id")).collect();
    let mut items_map = fetch_items_for_prescriptions(tx, &rx_ids).await?;
    let mut items: Vec<PrescriptionView> = rows
        .into_iter()
        .map(|r| {
            let id: Uuid = r.get("id");
            row_to_rx(r, items_map.remove(&id).unwrap_or_default())
        })
        .collect();

    let meta = CursorPageMeta::from_items(&mut items, clamped, |rx| rx.id);
    Ok((items, meta))
}

fn opt_trim(val: Option<&str>) -> Option<&str> {
    val.map(str::trim).filter(|s| !s.is_empty())
}

fn json_to_vec(val: Value) -> Vec<Value> {
    match val {
        Value::Array(arr) => arr,
        _ => Vec::new(),
    }
}

fn row_to_lock(r: PgRow) -> Result<PrescriptionLockRow, DomainError> {
    let enc_st: String = r.get("encounter_status");
    let rx_st: String = r.get("status");
    Ok(PrescriptionLockRow {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        encounter_id: r.get("encounter_id"),
        encounter_status: EncounterStatus::from_pg_str(&enc_st)?,
        patient_id: r.get("patient_id"),
        doctor_id: r.get("doctor_id"),
        prescription_number: r.get("prescription_number"),
        status: PrescriptionStatus::from_pg_str(&rx_st)?,
        expires_at: r.get("expires_at"),
        pdf_storage_key: r.get("pdf_storage_key"),
        dispensed_by_pharmacy_ref: r.get("dispensed_by_pharmacy_ref"),
    })
}

fn row_to_rx(r: PgRow, items: Vec<PrescriptionItemView>) -> PrescriptionView {
    PrescriptionView {
        id: r.get("id"),
        encounter_id: r.get("encounter_id"),
        patient_id: r.get("patient_id"),
        doctor_id: r.get("doctor_id"),
        replaces_prescription_id: r.get("replaces_prescription_id"),
        prescription_number: r.get("prescription_number"),
        status: r.get("status"),
        qr_verification_hash: r.get("qr_verification_hash"),
        signed_at: r.get("signed_at"),
        expires_at: r.get("expires_at"),
        selected_pharmacy_name: r.get("selected_pharmacy_name"),
        dispensed_at: r.get("dispensed_at"),
        revoked_at: r.get("revoked_at"),
        revocation_reason: r.get("revocation_reason"),
        cds_override_logged: r.get("cds_override_logged"),
        cds_override_reason: r.get("cds_override_reason"),
        items,
    }
}

fn row_to_item(r: PgRow) -> PrescriptionItemView {
    PrescriptionItemView {
        id: r.get("id"),
        prescription_id: r.get("prescription_id"),
        formulary_drug_id: r.get("formulary_drug_id"),
        drug_name_snapshot: r.get("drug_name_snapshot"),
        strength_snapshot: r.get("strength_snapshot"),
        dosage_form_snapshot: r.get("dosage_form_snapshot"),
        dosage_instruction: r.get("dosage_instruction"),
        frequency: r.get("frequency"),
        duration_days: r.get("duration_days"),
        quantity: r.get("quantity"),
        refills_allowed: r.get("refills_allowed"),
        special_instructions: r.get("special_instructions"),
        cds_alerts_detected: json_to_vec(r.get("cds_alerts_detected")),
        cds_override_reason: r.get("cds_override_reason"),
    }
}
