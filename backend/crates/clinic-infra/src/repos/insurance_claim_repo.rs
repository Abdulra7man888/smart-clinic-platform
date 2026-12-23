//! SQL Repository for CPT/ICD-10 Insurance Claims Queue, Submission & EOB Metadata (`SCR-052`).
//! Adjudication, appeal, and patient-rebill flows live in `insurance_claim_adjudication_repo`.

use crate::db::map_sqlx_error;
pub use crate::repos::insurance_claim_adjudication_repo::{
    adjudicate_claim, appeal_claim, rebill_claim_to_patient,
};
use crate::repos::payment_repo::f64_to_decimal_2dp;
use clinic_domain::billing_insurance::insurance::{
    CreateInsuranceClaimRequest, InsuranceClaimView, ListInsuranceClaimsQuery,
};
use clinic_domain::shared::{error::DomainError, pagination::HybridPageMeta};
use rust_decimal::Decimal;
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

pub(crate) const CLAIM_COLS: &str = r#"
    id, clinic_id, invoice_id, insurance_policy_id, patient_id, claim_number,
    external_claim_ref, cpt_codes, icd10_codes,
    claimed_amount::FLOAT8 AS claimed_amount, approved_amount::FLOAT8 AS approved_amount,
    patient_balance_transferred::FLOAT8 AS patient_balance_transferred,
    status::TEXT AS status, denial_reason_code, denial_reason_text,
    appeal_notes, appealed_at, submitted_at, adjudicated_at
"#;

pub struct ClaimEobMeta {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub patient_id: Uuid,
    pub claim_number: String,
    pub eob_storage_key: String,
}

pub async fn list_claims(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    query: &ListInsuranceClaimsQuery,
) -> Result<(Vec<InsuranceClaimView>, HybridPageMeta), DomainError> {
    let page = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(20).clamp(1, 100);
    let offset = (page - 1) * per_page;

    let total: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*) FROM insurance_claims
        WHERE clinic_id = $1 AND ($2::text IS NULL OR status = $2::insurance_claim_status)
        "#,
    )
    .bind(clinic_id)
    .bind(query.status.as_deref())
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let sql = format!(
        r#"
        SELECT {CLAIM_COLS} FROM insurance_claims
        WHERE clinic_id = $1 AND ($2::text IS NULL OR status = $2::insurance_claim_status)
        ORDER BY id DESC
        LIMIT $3 OFFSET $4
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(query.status.as_deref())
        .bind(per_page)
        .bind(offset)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok((
        rows.into_iter().map(row_to_claim).collect(),
        HybridPageMeta::offset(page, per_page, total),
    ))
}

pub async fn submit_claim(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    submitted_by_staff_id: Option<Uuid>,
    idempotency_key: &str,
    req: &CreateInsuranceClaimRequest,
) -> Result<InsuranceClaimView, DomainError> {
    // Idempotent replay / key-conflict check across invoice_id and clinic-scoped external_claim_ref
    let existing_sql = format!(
        "SELECT {CLAIM_COLS} FROM insurance_claims WHERE invoice_id = $1 OR (clinic_id = $2 AND external_claim_ref = $3) LIMIT 1"
    );
    if let Some(existing_row) = sqlx::query(&existing_sql)
        .bind(req.invoice_id)
        .bind(clinic_id)
        .bind(idempotency_key)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    {
        let existing = row_to_claim(existing_row);
        if existing.invoice_id == req.invoice_id
            && existing.external_claim_ref.as_deref() == Some(idempotency_key)
        {
            return Ok(existing);
        }
        return Err(DomainError::IdempotencyConflict(
            "An insurance claim already exists for this invoice or idempotency key".to_string(),
        ));
    }

    // Canonical lock order: appointments -> invoices
    let appt_id: Option<Uuid> =
        sqlx::query_scalar("SELECT appointment_id FROM invoices WHERE id = $1 AND clinic_id = $2")
            .bind(req.invoice_id)
            .bind(clinic_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(map_sqlx_error)?
            .flatten();
    if let Some(aid) = appt_id {
        let _ = sqlx::query("SELECT id FROM appointments WHERE id = $1 FOR UPDATE")
            .bind(aid)
            .fetch_optional(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
    }

    let inv = sqlx::query(
        r#"
        SELECT id, clinic_id, patient_id, status::TEXT AS status, total_amount, amount_paid
        FROM invoices WHERE id = $1 AND clinic_id = $2 FOR UPDATE
        "#,
    )
    .bind(req.invoice_id)
    .bind(clinic_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Invoice not found in active clinic".to_string()))?;

    let inv_status: String = inv.get("status");
    if !matches!(inv_status.as_str(), "Issued" | "PartiallyPaid") {
        return Err(DomainError::StateMachineViolation {
            public_detail: format!("Cannot submit insurance claim for {inv_status} invoice"),
            internal_detail: format!("invoice {} in {inv_status}", req.invoice_id),
        });
    }

    let patient_id: Uuid = inv.get("patient_id");
    let total_amount: Decimal = inv.get("total_amount");
    let amount_paid: Decimal = inv.get("amount_paid");
    let remaining_unpaid = (total_amount - amount_paid).max(Decimal::ZERO).round_dp(2);
    let claimed_dec = f64_to_decimal_2dp(req.claimed_amount)?;
    if claimed_dec > remaining_unpaid {
        return Err(DomainError::validation_field(
            "claimed_amount",
            "CLAIM_EXCEEDS_UNPAID_BALANCE",
            format!("claimed_amount cannot exceed unpaid invoice balance ({remaining_unpaid})"),
        ));
    }

    let policy_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM insurance_policies WHERE id = $1 AND patient_id = $2 AND is_active = TRUE AND anonymized_at IS NULL)",
    )
    .bind(req.insurance_policy_id)
    .bind(patient_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    if !policy_ok {
        return Err(DomainError::NotFound(
            "Active insurance policy not found for this patient".to_string(),
        ));
    }

    // Reflect expected insurance split on invoice while keeping insurance + patient == total_amount
    let pat_resp = (total_amount - claimed_dec).max(Decimal::ZERO).round_dp(2);
    sqlx::query(
        "UPDATE invoices SET insurance_covered_amount = $2, patient_responsibility_amount = $3 WHERE id = $1",
    )
    .bind(req.invoice_id)
    .bind(claimed_dec)
    .bind(pat_resp)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let claim_id = Uuid::now_v7();
    let claim_number = format!(
        "CLM-{}",
        claim_id.simple().to_string()[20..].to_ascii_uppercase()
    );
    let cpts: Vec<String> = req.cpt_codes.iter().map(|s| s.trim().to_string()).collect();
    let icds: Vec<String> = req
        .icd10_codes
        .iter()
        .map(|s| s.trim().to_string())
        .collect();

    let sql = format!(
        r#"
        INSERT INTO insurance_claims (
            id, clinic_id, invoice_id, insurance_policy_id, patient_id,
            submitted_by_staff_id, claim_number, external_claim_ref,
            cpt_codes, icd10_codes, claimed_amount, status
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 'Submitted'::insurance_claim_status)
        RETURNING {CLAIM_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(claim_id)
        .bind(clinic_id)
        .bind(req.invoice_id)
        .bind(req.insurance_policy_id)
        .bind(patient_id)
        .bind(submitted_by_staff_id)
        .bind(&claim_number)
        .bind(idempotency_key)
        .bind(&cpts)
        .bind(&icds)
        .bind(claimed_dec)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_claim(row))
}

pub async fn get_claim_eob_meta(
    tx: &mut Transaction<'_, Postgres>,
    claim_id: Uuid,
) -> Result<Option<ClaimEobMeta>, DomainError> {
    let row = sqlx::query(
        "SELECT id, clinic_id, patient_id, claim_number, eob_document_storage_key FROM insurance_claims WHERE id = $1",
    )
    .bind(claim_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(row.map(|r| {
        let clinic_id: Uuid = r.get("clinic_id");
        let claim_number: String = r.get("claim_number");
        let eob_storage_key = r
            .get::<Option<String>, _>("eob_document_storage_key")
            .unwrap_or_else(|| format!("clinics/{clinic_id}/claims/{claim_number}-eob.pdf"));
        ClaimEobMeta {
            id: r.get("id"),
            clinic_id,
            patient_id: r.get("patient_id"),
            claim_number,
            eob_storage_key,
        }
    }))
}

/// Acquires canonical lock order `appointments -> invoices` for a clinic's insurance claim.
pub(crate) async fn lock_claim_invoice(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    claim_id: Uuid,
) -> Result<sqlx::postgres::PgRow, DomainError> {
    let peek = sqlx::query(
        r#"
        SELECT c.invoice_id, i.appointment_id
        FROM insurance_claims c
        JOIN invoices i ON i.id = c.invoice_id
        WHERE c.id = $1 AND c.clinic_id = $2
        "#,
    )
    .bind(claim_id)
    .bind(clinic_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Insurance claim not found".to_string()))?;

    let invoice_id: Uuid = peek.get("invoice_id");
    if let Some(aid) = peek.get::<Option<Uuid>, _>("appointment_id") {
        let _ = sqlx::query("SELECT id FROM appointments WHERE id = $1 FOR UPDATE")
            .bind(aid)
            .fetch_optional(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
    }

    sqlx::query(
        r#"
        SELECT id, clinic_id, patient_id, status::TEXT AS status, TRIM(currency)::TEXT AS currency,
               total_amount, amount_paid, insurance_covered_amount, patient_responsibility_amount
        FROM invoices WHERE id = $1 FOR UPDATE
        "#,
    )
    .bind(invoice_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

pub(crate) fn row_to_claim(r: sqlx::postgres::PgRow) -> InsuranceClaimView {
    InsuranceClaimView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        invoice_id: r.get("invoice_id"),
        insurance_policy_id: r.get("insurance_policy_id"),
        patient_id: r.get("patient_id"),
        claim_number: r.get("claim_number"),
        external_claim_ref: r.get("external_claim_ref"),
        cpt_codes: r.get("cpt_codes"),
        icd10_codes: r.get("icd10_codes"),
        claimed_amount: r.get("claimed_amount"),
        approved_amount: r.get("approved_amount"),
        patient_balance_transferred: r.get("patient_balance_transferred"),
        status: r.get("status"),
        denial_reason_code: r.get("denial_reason_code"),
        denial_reason_text: r.get("denial_reason_text"),
        appeal_notes: r.get("appeal_notes"),
        appealed_at: r.get("appealed_at"),
        submitted_at: r.get("submitted_at"),
        adjudicated_at: r.get("adjudicated_at"),
    }
}
