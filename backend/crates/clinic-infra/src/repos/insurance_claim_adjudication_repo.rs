//! SQL Repository for Insurance Claim Adjudication Remittance, Appeals & Patient Rebilling
//! (`SCR-052`). Enforces canonical lock order: `appointments -> invoices -> insurance_claims`.

use crate::db::map_sqlx_error;
use crate::repos::insurance_claim_repo::{lock_claim_invoice, row_to_claim, CLAIM_COLS};
use crate::repos::payment_repo::f64_to_decimal_2dp;
use clinic_domain::billing_insurance::insurance::{
    AdjudicateClaimRequest, AppealClaimRequest, InsuranceClaimStatus, InsuranceClaimView,
    RebillPatientRequest,
};
use clinic_domain::shared::error::DomainError;
use rust_decimal::Decimal;
use sqlx::{Postgres, Row, Transaction};
use std::str::FromStr;
use uuid::Uuid;

/// Canonical lock order: `appointments -> invoices -> insurance_claims` `FOR UPDATE`.
/// Records EOB remittance payment (`InsuranceRemittance`) when Approved and settles invoice.
pub async fn adjudicate_claim(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    claim_id: Uuid,
    idempotency_key: &str,
    req: &AdjudicateClaimRequest,
) -> Result<InsuranceClaimView, DomainError> {
    let inv = lock_claim_invoice(tx, clinic_id, claim_id).await?;
    let invoice_id: Uuid = inv.get("id");

    let claim_row = sqlx::query(
        "SELECT status::TEXT AS status, claimed_amount FROM insurance_claims WHERE id = $1 FOR UPDATE",
    )
    .bind(claim_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    let status = InsuranceClaimStatus::from_str(&claim_row.get::<String, _>("status"))?;
    let claimed_amount: Decimal = claim_row.get("claimed_amount");

    if !status.can_adjudicate() {
        // Idempotent replay: return already-approved claim when same remittance key was recorded
        if status == InsuranceClaimStatus::Approved && req.status == "Approved" {
            let replayed: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM payments WHERE idempotency_key = $1 AND invoice_id = $2)",
            )
            .bind(idempotency_key)
            .bind(invoice_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
            if replayed {
                let sql = format!("SELECT {CLAIM_COLS} FROM insurance_claims WHERE id = $1");
                let existing = sqlx::query(&sql)
                    .bind(claim_id)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(map_sqlx_error)?;
                return Ok(row_to_claim(existing));
            }
        }
        return Err(DomainError::StateMachineViolation {
            public_detail: format!("Cannot adjudicate claim in {} status", status.as_pg_str()),
            internal_detail: format!("claim {claim_id} in {status:?}"),
        });
    }

    let approved_dec = if req.status == "Approved" {
        let amt = match req.approved_amount {
            Some(v) => f64_to_decimal_2dp(v)?,
            None => claimed_amount,
        };
        if amt > claimed_amount {
            return Err(DomainError::validation_field(
                "approved_amount",
                "APPROVED_EXCEEDS_CLAIMED",
                format!("approved_amount cannot exceed claimed_amount ({claimed_amount})"),
            ));
        }
        if amt > Decimal::ZERO {
            let inv_status: String = inv.get("status");
            let inv_total: Decimal = inv.get("total_amount");
            let prior_paid: Decimal = inv.get("amount_paid");
            if !matches!(inv_status.as_str(), "Issued" | "PartiallyPaid") {
                return Err(DomainError::StateMachineViolation {
                    public_detail: format!(
                        "Cannot record insurance remittance against {inv_status} invoice"
                    ),
                    internal_detail: format!("invoice {invoice_id} in {inv_status}"),
                });
            }
            let remaining = (inv_total - prior_paid).max(Decimal::ZERO).round_dp(2);
            if amt > remaining {
                return Err(DomainError::StateMachineViolation {
                    public_detail: format!(
                        "Approved remittance ({amt}) exceeds remaining unpaid invoice balance ({remaining})"
                    ),
                    internal_detail: format!(
                        "invoice {invoice_id} prior_paid={prior_paid} total={inv_total}"
                    ),
                });
            }
        }
        Some(amt)
    } else {
        Some(Decimal::ZERO)
    };

    let upd_sql = format!(
        r#"
        UPDATE insurance_claims
        SET status = $2::insurance_claim_status,
            approved_amount = $3,
            denial_reason_code = $4,
            denial_reason_text = $5,
            eob_document_storage_key = COALESCE($6, eob_document_storage_key),
            adjudicated_at = now()
        WHERE id = $1
        RETURNING {CLAIM_COLS}
        "#
    );
    let updated_row = sqlx::query(&upd_sql)
        .bind(claim_id)
        .bind(&req.status)
        .bind(approved_dec)
        .bind(req.denial_reason_code.as_deref().map(str::trim))
        .bind(req.denial_reason_text.as_deref().map(str::trim))
        .bind(req.eob_document_storage_key.as_deref())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    if req.status == "Approved" {
        let amt = approved_dec.unwrap_or(Decimal::ZERO);
        if amt > Decimal::ZERO {
            let inv_clinic_id: Uuid = inv.get("clinic_id");
            let patient_id: Uuid = inv.get("patient_id");
            let currency: String = inv.get("currency");
            let inv_total: Decimal = inv.get("total_amount");
            let prior_paid: Decimal = inv.get("amount_paid");

            let inserted: Option<Uuid> = sqlx::query_scalar(
                r#"
                INSERT INTO payments (
                    clinic_id, invoice_id, patient_id, idempotency_key,
                    payment_type, payment_method, gateway_provider,
                    amount, currency, status, processed_at
                )
                VALUES (
                    $1, $2, $3, $4,
                    'InsuranceRemittance'::payment_type, 'Insurance'::payment_method_type, 'nphies',
                    $5, $6, 'Captured'::payment_status, now()
                )
                ON CONFLICT (idempotency_key) DO NOTHING
                RETURNING id
                "#,
            )
            .bind(inv_clinic_id)
            .bind(invoice_id)
            .bind(patient_id)
            .bind(idempotency_key)
            .bind(amt)
            .bind(&currency)
            .fetch_optional(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;

            if inserted.is_some() {
                let new_paid = (prior_paid + amt).round_dp(2);
                let inv_status: String = inv.get("status");
                let fully_paid = new_paid >= inv_total;
                let next_status = if fully_paid {
                    "Paid"
                } else if inv_status == "Issued" {
                    "PartiallyPaid"
                } else {
                    inv_status.as_str()
                };
                sqlx::query(
                    r#"
                    UPDATE invoices
                    SET amount_paid = $2, status = $3::invoice_status,
                        paid_at = CASE WHEN $4 THEN COALESCE(paid_at, now()) ELSE paid_at END
                    WHERE id = $1
                    "#,
                )
                .bind(invoice_id)
                .bind(new_paid)
                .bind(next_status)
                .bind(fully_paid)
                .execute(&mut **tx)
                .await
                .map_err(map_sqlx_error)?;
            }
        }
    }

    Ok(row_to_claim(updated_row))
}

pub async fn appeal_claim(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    claim_id: Uuid,
    req: &AppealClaimRequest,
) -> Result<InsuranceClaimView, DomainError> {
    let cur: String = sqlx::query_scalar(
        "SELECT status::TEXT FROM insurance_claims WHERE id = $1 AND clinic_id = $2 FOR UPDATE",
    )
    .bind(claim_id)
    .bind(clinic_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Insurance claim not found".to_string()))?;
    let status = InsuranceClaimStatus::from_str(&cur)?;
    if !status.can_appeal() {
        return Err(DomainError::StateMachineViolation {
            public_detail: format!("Only Denied claims can be appealed (current: {cur})"),
            internal_detail: format!("claim {claim_id} in {cur}"),
        });
    }

    let cpts = req
        .cpt_codes
        .as_ref()
        .map(|v| v.iter().map(|s| s.trim().to_string()).collect::<Vec<_>>());
    let icds = req
        .icd10_codes
        .as_ref()
        .map(|v| v.iter().map(|s| s.trim().to_string()).collect::<Vec<_>>());

    let sql = format!(
        r#"
        UPDATE insurance_claims
        SET status = 'Appealed'::insurance_claim_status,
            appeal_notes = $2, appealed_at = now(),
            cpt_codes = COALESCE($3, cpt_codes),
            icd10_codes = COALESCE($4, icd10_codes)
        WHERE id = $1
        RETURNING {CLAIM_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(claim_id)
        .bind(req.appeal_notes.trim())
        .bind(cpts)
        .bind(icds)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_claim(row))
}

/// Transfers uncovered claim balance to patient responsibility under canonical lock order.
pub async fn rebill_claim_to_patient(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    claim_id: Uuid,
    req: &RebillPatientRequest,
) -> Result<(InsuranceClaimView, String), DomainError> {
    let inv = lock_claim_invoice(tx, clinic_id, claim_id).await?;
    let invoice_id: Uuid = inv.get("id");

    let crow = sqlx::query(
        "SELECT status::TEXT AS status, claimed_amount, approved_amount, patient_balance_transferred FROM insurance_claims WHERE id = $1 FOR UPDATE",
    )
    .bind(claim_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    let status = InsuranceClaimStatus::from_str(&crow.get::<String, _>("status"))?;
    if !status.can_rebill() {
        return Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Cannot rebill patient for claim in {} status",
                status.as_pg_str()
            ),
            internal_detail: format!("claim {claim_id} in {status:?}"),
        });
    }

    let claimed: Decimal = crow.get("claimed_amount");
    let approved: Decimal = crow
        .get::<Option<Decimal>, _>("approved_amount")
        .unwrap_or(Decimal::ZERO);
    let already_transferred: Decimal = crow.get("patient_balance_transferred");
    let transfer_dec = f64_to_decimal_2dp(req.transfer_amount)?;
    let max_uncovered = (claimed - approved - already_transferred)
        .max(Decimal::ZERO)
        .round_dp(2);
    if transfer_dec > max_uncovered {
        return Err(DomainError::validation_field(
            "transfer_amount",
            "TRANSFER_EXCEEDS_UNCOVERED_BALANCE",
            format!("transfer_amount exceeds uncovered claim balance ({max_uncovered})"),
        ));
    }

    let inv_total: Decimal = inv.get("total_amount");
    let inv_ins: Decimal = inv.get("insurance_covered_amount");
    let new_ins = (inv_ins - transfer_dec).max(Decimal::ZERO).round_dp(2);
    let new_pat = (inv_total - new_ins).round_dp(2);

    sqlx::query(
        "UPDATE invoices SET insurance_covered_amount = $2, patient_responsibility_amount = $3 WHERE id = $1",
    )
    .bind(invoice_id)
    .bind(new_ins)
    .bind(new_pat)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let upd_sql = format!(
        "UPDATE insurance_claims SET patient_balance_transferred = $2 WHERE id = $1 RETURNING {CLAIM_COLS}"
    );
    let currency: String = inv.get("currency");
    let updated = sqlx::query(&upd_sql)
        .bind(claim_id)
        .bind((already_transferred + transfer_dec).round_dp(2))
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok((row_to_claim(updated), currency))
}
