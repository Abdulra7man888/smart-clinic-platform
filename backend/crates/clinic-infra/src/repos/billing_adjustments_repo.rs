//! SQL Repository for ZATCA Credit/Debit Notes & Late-Cancel / No-Show Fee Items (`SCR-050`).

use crate::db::map_sqlx_error;
use crate::repos::billing_ledger_repo::create_linked_note_invoice;
use crate::repos::checkout_repo::get_invoice_by_id;
use crate::repos::payment_repo::f64_to_decimal_2dp;
use clinic_domain::billing_insurance::ledger::{
    AddFeeItemRequest, InvoiceStatus, IssueCreditNoteRequest,
};
use clinic_domain::scheduling::models::InvoiceView;
use clinic_domain::shared::error::DomainError;
use rust_decimal::Decimal;
use sqlx::{Postgres, Row, Transaction};
use std::str::FromStr;
use uuid::Uuid;

pub async fn find_invoice_by_idempotency_key(
    tx: &mut Transaction<'_, Postgres>,
    idempotency_key: &str,
) -> Result<Option<InvoiceView>, DomainError> {
    let id: Option<Uuid> = sqlx::query_scalar("SELECT id FROM invoices WHERE idempotency_key = $1")
        .bind(idempotency_key)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    match id {
        Some(inv_id) => get_invoice_by_id(tx, inv_id).await,
        None => Ok(None),
    }
}

/// Issues a linked ZATCA `CreditNote` or `DebitNote` without mutating the cleared original invoice.
pub async fn issue_linked_adjustment_note(
    tx: &mut Transaction<'_, Postgres>,
    parent_invoice_id: Uuid,
    idempotency_key: &str,
    req: &IssueCreditNoteRequest,
) -> Result<InvoiceView, DomainError> {
    let parent = sqlx::query(
        r#"
        SELECT id, clinic_id, branch_id, patient_id, appointment_id, status::TEXT AS status,
               TRIM(currency)::TEXT AS currency, vat_rate_applied, invoice_number
        FROM invoices WHERE id = $1 FOR UPDATE
        "#,
    )
    .bind(parent_invoice_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Parent invoice not found".to_string()))?;

    let parent_status = InvoiceStatus::from_str(&parent.get::<String, _>("status"))?;
    if !parent_status.can_issue_credit_or_debit_note() {
        return Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Cannot issue {} against invoice in {} status",
                req.note_type,
                parent_status.as_pg_str()
            ),
            internal_detail: format!("parent invoice {parent_invoice_id} status {parent_status:?}"),
        });
    }

    let clinic_id: Uuid = parent.get("clinic_id");
    let branch_id: Option<Uuid> = parent.get("branch_id");
    let patient_id: Uuid = parent.get("patient_id");
    let appointment_id: Option<Uuid> = parent.get("appointment_id");
    let currency: String = parent.get("currency");
    let vat_rate: Decimal = parent
        .get::<Option<Decimal>, _>("vat_rate_applied")
        .unwrap_or(Decimal::ZERO);
    let parent_num: String = parent.get("invoice_number");
    let adjustment = f64_to_decimal_2dp(req.adjustment_amount)?;

    let item_type = if req.note_type == "CreditNote" {
        "CreditNote"
    } else {
        "VATAdjustment"
    };
    let desc = format!(
        "{} for {}: {}",
        req.note_type,
        parent_num,
        req.reason.trim()
    );
    create_linked_note_invoice(
        tx,
        clinic_id,
        branch_id,
        patient_id,
        appointment_id,
        parent_invoice_id,
        &req.note_type,
        item_type,
        &desc,
        adjustment,
        vat_rate,
        None,
        &currency,
        idempotency_key,
    )
    .await
}

/// Applies `LateCancelFee` or `NoShowFee` to a `Draft` invoice or creates a linked `DebitNote`.
pub async fn add_fee_item_or_debit_note(
    tx: &mut Transaction<'_, Postgres>,
    invoice_id: Uuid,
    idempotency_key: &str,
    req: &AddFeeItemRequest,
) -> Result<InvoiceView, DomainError> {
    let parent = sqlx::query(
        r#"
        SELECT id, clinic_id, branch_id, patient_id, appointment_id, status::TEXT AS status,
               TRIM(currency)::TEXT AS currency, subtotal_amount, discount_amount,
               vat_rate_applied, vat_amount, insurance_covered_amount
        FROM invoices WHERE id = $1 FOR UPDATE
        "#,
    )
    .bind(invoice_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Invoice not found".to_string()))?;

    let status = InvoiceStatus::from_str(&parent.get::<String, _>("status"))?;
    let clinic_id: Uuid = parent.get("clinic_id");
    let branch_id: Option<Uuid> = parent.get("branch_id");
    let patient_id: Uuid = parent.get("patient_id");
    let appointment_id: Option<Uuid> = parent.get("appointment_id");
    let currency: String = parent.get("currency");
    let vat_rate: Decimal = parent
        .get::<Option<Decimal>, _>("vat_rate_applied")
        .unwrap_or(Decimal::ZERO);
    let fee_dec = f64_to_decimal_2dp(req.unit_price)?;

    if status == InvoiceStatus::Draft {
        let line_vat = ((fee_dec * vat_rate) / Decimal::new(100, 0)).round_dp(2);
        let line_total = (fee_dec + line_vat).round_dp(2);
        sqlx::query(
            r#"
            INSERT INTO invoice_items (
                clinic_id, invoice_id, item_type, description,
                quantity, unit_price, vat_rate, vat_amount, line_total
            )
            VALUES ($1, $2, $3::invoice_item_type, $4, 1.00, $5, $6, $7, $8)
            "#,
        )
        .bind(clinic_id)
        .bind(invoice_id)
        .bind(&req.item_type)
        .bind(req.description.trim())
        .bind(fee_dec)
        .bind(vat_rate)
        .bind(line_vat)
        .bind(line_total)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

        let new_sub = (parent.get::<Decimal, _>("subtotal_amount") + fee_dec).round_dp(2);
        let discount: Decimal = parent.get("discount_amount");
        let new_taxable = (new_sub - discount).round_dp(2);
        let new_vat = (parent.get::<Decimal, _>("vat_amount") + line_vat).round_dp(2);
        let new_total = (new_taxable + new_vat).round_dp(2);
        let ins_cov: Decimal = parent.get("insurance_covered_amount");
        let new_pat_resp = (new_total - ins_cov).max(Decimal::ZERO).round_dp(2);

        sqlx::query(
            r#"
            UPDATE invoices
            SET subtotal_amount = $2, taxable_amount = $3, vat_amount = $4,
                total_amount = $5, patient_responsibility_amount = $6
            WHERE id = $1
            "#,
        )
        .bind(invoice_id)
        .bind(new_sub)
        .bind(new_taxable)
        .bind(new_vat)
        .bind(new_total)
        .bind(new_pat_resp)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

        return get_invoice_by_id(tx, invoice_id)
            .await?
            .ok_or_else(|| DomainError::Internal("Failed to reload draft invoice".into()));
    }

    if !status.can_issue_credit_or_debit_note() {
        return Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Cannot apply fee item to invoice in {} status",
                status.as_pg_str()
            ),
            internal_detail: format!("invoice {invoice_id} status {status:?}"),
        });
    }

    create_linked_note_invoice(
        tx,
        clinic_id,
        branch_id,
        patient_id,
        appointment_id,
        invoice_id,
        "DebitNote",
        &req.item_type,
        req.description.trim(),
        fee_dec,
        vat_rate,
        None,
        &currency,
        idempotency_key,
    )
    .await
}
