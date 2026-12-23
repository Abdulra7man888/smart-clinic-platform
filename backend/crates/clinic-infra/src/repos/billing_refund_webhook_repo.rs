//! SQL Repository for Payments Ledger, Canonical-Lock Refunds + Auto ZATCA CreditNote,
//! and Idempotent Payment Webhook Event Persistence (`SCR-049`, `SCR-050`, `NFR-3.2`).

use crate::db::map_sqlx_error;
use crate::repos::billing_ledger_repo::create_linked_note_invoice;
use clinic_domain::billing_insurance::ledger::{
    split_vat_inclusive_amount, InvoiceStatus, ListPaymentsQuery,
};
use clinic_domain::scheduling::models::{InvoiceView, PaymentView};
use clinic_domain::shared::{error::DomainError, pagination::HybridPageMeta};
use rust_decimal::Decimal;
use sqlx::{Postgres, Row, Transaction};
use std::str::FromStr;
use uuid::Uuid;

const PAYMENT_COLS: &str = r#"
    id, clinic_id, invoice_id, patient_id, parent_payment_id, idempotency_key,
    payment_type::TEXT AS payment_type, payment_method::TEXT AS payment_method,
    gateway_provider, gateway_transaction_id, amount::FLOAT8 AS amount,
    TRIM(currency)::TEXT AS currency, status::TEXT AS status, failure_code,
    failure_message, refund_reason, processed_at
"#;

pub struct LockedRefundTarget {
    pub payment_id: Uuid,
    pub clinic_id: Uuid,
    pub invoice_id: Uuid,
    pub branch_id: Option<Uuid>,
    pub patient_id: Uuid,
    pub invoice_number: String,
    pub invoice_status: InvoiceStatus,
    pub payment_type: String,
    pub payment_method: String,
    pub payment_status: String,
    pub gateway_provider: String,
    pub gateway_transaction_id: Option<String>,
    pub currency: String,
    pub payment_amount: Decimal,
    pub prior_refunds_on_payment: Decimal,
    pub invoice_amount_paid: Decimal,
    pub invoice_amount_refunded: Decimal,
    pub vat_rate_applied: Decimal,
}

pub async fn list_payments_ledger(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    query: &ListPaymentsQuery,
) -> Result<(Vec<PaymentView>, HybridPageMeta), DomainError> {
    let page = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(20).clamp(1, 100);
    let offset = (page - 1) * per_page;

    let total: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*) FROM payments
        WHERE clinic_id = $1 AND ($2::text IS NULL OR status = $2::payment_status)
        "#,
    )
    .bind(clinic_id)
    .bind(query.status.as_deref())
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let sql = format!(
        r#"
        SELECT {PAYMENT_COLS} FROM payments
        WHERE clinic_id = $1 AND ($2::text IS NULL OR status = $2::payment_status)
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
        rows.into_iter().map(row_to_payment).collect(),
        HybridPageMeta::offset(page, per_page, total),
    ))
}

/// Canonical deadlock-free lock order: `appointments -> invoices -> payments` `FOR UPDATE`.
pub async fn lock_payment_for_refund(
    tx: &mut Transaction<'_, Postgres>,
    payment_id: Uuid,
) -> Result<Option<LockedRefundTarget>, DomainError> {
    let peek = sqlx::query(
        r#"
        SELECT p.invoice_id, i.appointment_id
        FROM payments p
        JOIN invoices i ON i.id = p.invoice_id
        WHERE p.id = $1
        "#,
    )
    .bind(payment_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    let Some(pk) = peek else {
        return Ok(None);
    };
    let invoice_id: Uuid = pk.get("invoice_id");
    let appointment_id: Option<Uuid> = pk.get("appointment_id");

    if let Some(aid) = appointment_id {
        let _ = sqlx::query("SELECT id FROM appointments WHERE id = $1 FOR UPDATE")
            .bind(aid)
            .fetch_optional(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
    }

    let inv = sqlx::query(
        r#"
        SELECT id, clinic_id, branch_id, patient_id, invoice_number,
               status::TEXT AS status, TRIM(currency)::TEXT AS currency,
               amount_paid, amount_refunded, vat_rate_applied
        FROM invoices WHERE id = $1 FOR UPDATE
        "#,
    )
    .bind(invoice_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let pay = sqlx::query(
        r#"
        SELECT id, payment_type::TEXT AS payment_type, payment_method::TEXT AS payment_method,
               status::TEXT AS status, gateway_provider, gateway_transaction_id, amount
        FROM payments WHERE id = $1 FOR UPDATE
        "#,
    )
    .bind(payment_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let prior_refunds: Decimal = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(amount), 0.00) FROM payments
        WHERE parent_payment_id = $1 AND payment_type = 'Refund'::payment_type
          AND status IN ('Refunded'::payment_status, 'Captured'::payment_status)
        "#,
    )
    .bind(payment_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let inv_status = InvoiceStatus::from_str(&inv.get::<String, _>("status"))?;
    Ok(Some(LockedRefundTarget {
        payment_id,
        clinic_id: inv.get("clinic_id"),
        invoice_id,
        branch_id: inv.get("branch_id"),
        patient_id: inv.get("patient_id"),
        invoice_number: inv.get("invoice_number"),
        invoice_status: inv_status,
        payment_type: pay.get("payment_type"),
        payment_method: pay.get("payment_method"),
        payment_status: pay.get("status"),
        gateway_provider: pay
            .get::<Option<String>, _>("gateway_provider")
            .unwrap_or_else(|| "moyasar".to_string()),
        gateway_transaction_id: pay.get("gateway_transaction_id"),
        currency: inv.get("currency"),
        payment_amount: pay.get("amount"),
        prior_refunds_on_payment: prior_refunds,
        invoice_amount_paid: inv.get("amount_paid"),
        invoice_amount_refunded: inv.get("amount_refunded"),
        vat_rate_applied: inv
            .get::<Option<Decimal>, _>("vat_rate_applied")
            .unwrap_or(Decimal::ZERO),
    }))
}

#[allow(clippy::too_many_arguments)]
pub async fn record_refund_and_credit_note(
    tx: &mut Transaction<'_, Postgres>,
    target: &LockedRefundTarget,
    idempotency_key: &str,
    gateway_refund_tx_id: &str,
    refund_amount: Decimal,
    refund_reason: &str,
) -> Result<(PaymentView, InvoiceView), DomainError> {
    let pay_sql = format!(
        r#"
        INSERT INTO payments (
            clinic_id, invoice_id, patient_id, parent_payment_id, idempotency_key,
            payment_type, payment_method, gateway_provider, gateway_transaction_id,
            amount, currency, status, refund_reason, processed_at
        )
        VALUES (
            $1, $2, $3, $4, $5,
            'Refund'::payment_type, $6::payment_method_type, $7, $8,
            $9, $10, 'Refunded'::payment_status, $11, now()
        )
        RETURNING {PAYMENT_COLS}
        "#
    );
    let pay_row = sqlx::query(&pay_sql)
        .bind(target.clinic_id)
        .bind(target.invoice_id)
        .bind(target.patient_id)
        .bind(target.payment_id)
        .bind(idempotency_key)
        .bind(&target.payment_method)
        .bind(&target.gateway_provider)
        .bind(gateway_refund_tx_id)
        .bind(refund_amount.round_dp(2))
        .bind(&target.currency)
        .bind(refund_reason.trim())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let new_inv_refunded = (target.invoice_amount_refunded + refund_amount).round_dp(2);
    let fully_refunded = new_inv_refunded >= target.invoice_amount_paid;
    sqlx::query(
        r#"
        UPDATE invoices
        SET amount_refunded = $2,
            status = CASE WHEN $3 THEN 'Refunded'::invoice_status ELSE status END
        WHERE id = $1
        "#,
    )
    .bind(target.invoice_id)
    .bind(new_inv_refunded)
    .bind(fully_refunded)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    if (target.prior_refunds_on_payment + refund_amount).round_dp(2) >= target.payment_amount {
        sqlx::query("UPDATE payments SET status = 'Refunded'::payment_status WHERE id = $1")
            .bind(target.payment_id)
            .execute(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
    }

    let (base_amount, exact_vat) =
        split_vat_inclusive_amount(refund_amount, target.vat_rate_applied);
    let credit_note_idem = format!("cn:{idempotency_key}");
    let credit_note = create_linked_note_invoice(
        tx,
        target.clinic_id,
        target.branch_id,
        target.patient_id,
        None,
        target.invoice_id,
        "CreditNote",
        "CreditNote",
        &format!(
            "Refund Credit Note for {}: {}",
            target.invoice_number,
            refund_reason.trim()
        ),
        base_amount,
        target.vat_rate_applied,
        Some(exact_vat),
        &target.currency,
        &credit_note_idem,
    )
    .await?;

    Ok((row_to_payment(pay_row), credit_note))
}

pub async fn record_payment_webhook_event(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    gateway_provider: &str,
    gateway_event_id: &str,
    event_type: &str,
    payload: &serde_json::Value,
) -> Result<(Uuid, bool), DomainError> {
    let idem_key = format!("wh:{gateway_provider}:{gateway_event_id}");
    let inserted: Option<Uuid> = sqlx::query_scalar(
        r#"
        INSERT INTO payment_webhook_events (
            clinic_id, gateway_provider, gateway_event_id, idempotency_key,
            event_type, payload, processing_status
        )
        VALUES ($1, $2, $3, $4, $5, $6, 'Received'::webhook_processing_status)
        ON CONFLICT (gateway_provider, gateway_event_id) DO NOTHING
        RETURNING id
        "#,
    )
    .bind(clinic_id)
    .bind(gateway_provider)
    .bind(gateway_event_id)
    .bind(&idem_key)
    .bind(event_type)
    .bind(payload)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    if let Some(id) = inserted {
        return Ok((id, false));
    }

    let existing_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM payment_webhook_events WHERE gateway_provider = $1 AND gateway_event_id = $2",
    )
    .bind(gateway_provider)
    .bind(gateway_event_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    let existing_id = existing_id.ok_or_else(|| {
        DomainError::IdempotencyConflict(
            "Gateway event id was already ingested under a different clinic scope".to_string(),
        )
    })?;
    Ok((existing_id, true))
}

fn row_to_payment(r: sqlx::postgres::PgRow) -> PaymentView {
    PaymentView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        invoice_id: r.get("invoice_id"),
        patient_id: r.get("patient_id"),
        parent_payment_id: r.get("parent_payment_id"),
        idempotency_key: r.get("idempotency_key"),
        payment_type: r.get("payment_type"),
        payment_method: r.get("payment_method"),
        gateway_provider: r.get("gateway_provider"),
        gateway_transaction_id: r.get("gateway_transaction_id"),
        amount: r.get("amount"),
        currency: r.get("currency"),
        status: r.get("status"),
        three_ds_redirect_url: None,
        failure_code: r.get("failure_code"),
        failure_message: r.get("failure_message"),
        refund_reason: r.get("refund_reason"),
        processed_at: r.get("processed_at"),
    }
}
