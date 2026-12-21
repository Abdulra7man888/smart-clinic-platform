//! Payment Capture & Canonical Row-Locking Repository.
//! Enforces canonical deadlock-free lock order (`appointments -> invoices` `FOR UPDATE`)
//! and idempotent payment recording with `PendingPayment -> Scheduled` promotion.

use crate::db::map_sqlx_error;
use chrono::{DateTime, Utc};
use clinic_domain::scheduling::{fsm::AppointmentStatus, models::PaymentView};
use clinic_domain::shared::error::DomainError;
use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
use rust_decimal::Decimal;
use sqlx::{Postgres, Row, Transaction};
use std::str::FromStr;
use uuid::Uuid;

const PAYMENT_COLS: &str = r#"
    id, clinic_id, invoice_id, patient_id, parent_payment_id, idempotency_key,
    payment_type::TEXT AS payment_type, payment_method::TEXT AS payment_method,
    gateway_provider, gateway_transaction_id, amount::FLOAT8 AS amount,
    currency::TEXT AS currency, status::TEXT AS status, failure_code,
    failure_message, refund_reason, processed_at
"#;

pub struct LockedInvoiceContext {
    pub invoice_id: Uuid,
    pub clinic_id: Uuid,
    pub patient_id: Uuid,
    pub appointment_id: Option<Uuid>,
    pub doctor_id: Option<Uuid>,
    pub invoice_status: String,
    pub currency: String,
    pub patient_responsibility: Decimal,
    pub amount_paid: Decimal,
    pub appointment_status: Option<AppointmentStatus>,
    pub payment_hold_expires_at: Option<DateTime<Utc>>,
}

pub async fn find_payment_by_idempotency_key(
    tx: &mut Transaction<'_, Postgres>,
    idempotency_key: &str,
) -> Result<Option<PaymentView>, DomainError> {
    let sql = format!("SELECT {PAYMENT_COLS} FROM payments WHERE idempotency_key = $1");
    let row = sqlx::query(&sql)
        .bind(idempotency_key)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row.map(row_to_payment))
}

/// Canonical deadlock-free lock order: `appointments` FIRST (`FOR UPDATE`) -> `invoices` SECOND (`FOR UPDATE`).
pub async fn lock_appointment_and_invoice_for_payment(
    tx: &mut Transaction<'_, Postgres>,
    invoice_id: Uuid,
) -> Result<Option<LockedInvoiceContext>, DomainError> {
    let peek: Option<(Option<Uuid>,)> =
        sqlx::query_as("SELECT appointment_id FROM invoices WHERE id = $1")
            .bind(invoice_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
    let Some((peeked_appt_id,)) = peek else {
        return Ok(None);
    };

    let (appt_status, hold_expires_at, doctor_id) = if let Some(aid) = peeked_appt_id {
        let arow = sqlx::query(
            "SELECT status::TEXT AS status, payment_hold_expires_at, doctor_id FROM appointments WHERE id = $1 FOR UPDATE",
        )
        .bind(aid)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
        if let Some(r) = arow {
            let st: String = r.get("status");
            (
                Some(AppointmentStatus::from_str(&st)?),
                r.get("payment_hold_expires_at"),
                Some(r.get("doctor_id")),
            )
        } else {
            (None, None, None)
        }
    } else {
        (None, None, None)
    };

    let Some(irow) = sqlx::query(
        r#"
        SELECT id, clinic_id, patient_id, appointment_id, status::TEXT AS status,
               currency::TEXT AS currency, patient_responsibility_amount, amount_paid
        FROM invoices WHERE id = $1 FOR UPDATE
        "#,
    )
    .bind(invoice_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    else {
        return Ok(None);
    };

    Ok(Some(LockedInvoiceContext {
        invoice_id: irow.get("id"),
        clinic_id: irow.get("clinic_id"),
        patient_id: irow.get("patient_id"),
        appointment_id: irow.get("appointment_id"),
        doctor_id,
        invoice_status: irow.get("status"),
        currency: irow.get("currency"),
        patient_responsibility: irow.get("patient_responsibility_amount"),
        amount_paid: irow.get("amount_paid"),
        appointment_status: appt_status,
        payment_hold_expires_at: hold_expires_at,
    }))
}

#[allow(clippy::too_many_arguments)]
pub async fn record_captured_payment_and_confirm_appointment(
    tx: &mut Transaction<'_, Postgres>,
    locked: &LockedInvoiceContext,
    idempotency_key: &str,
    payment_type: &str,
    payment_method: &str,
    saved_payment_method_id: Option<Uuid>,
    gateway_provider: &str,
    gateway_tx_id: &str,
    amount: Decimal,
) -> Result<(PaymentView, bool), DomainError> {
    let pay_sql = format!(
        r#"
        INSERT INTO payments (
            clinic_id, invoice_id, patient_id, saved_payment_method_id,
            idempotency_key, payment_type, payment_method, gateway_provider,
            gateway_transaction_id, amount, currency, status, processed_at
        )
        VALUES ($1, $2, $3, $4, $5, $6::payment_type, $7::payment_method_type, $8,
                $9, $10, $11, 'Captured'::payment_status, now())
        RETURNING {PAYMENT_COLS}
        "#
    );

    let pay_row = sqlx::query(&pay_sql)
        .bind(locked.clinic_id)
        .bind(locked.invoice_id)
        .bind(locked.patient_id)
        .bind(saved_payment_method_id)
        .bind(idempotency_key)
        .bind(payment_type)
        .bind(payment_method)
        .bind(gateway_provider)
        .bind(gateway_tx_id)
        .bind(amount.round_dp(2))
        .bind(&locked.currency)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let new_paid = (locked.amount_paid + amount).round_dp(2);
    let fully_paid = new_paid >= locked.patient_responsibility;
    let next_inv_status = if fully_paid { "Paid" } else { "PartiallyPaid" };

    sqlx::query(
        r#"
        UPDATE invoices
        SET amount_paid = $2, status = $3::invoice_status,
            paid_at = CASE WHEN $4 THEN now() ELSE paid_at END
        WHERE id = $1
        "#,
    )
    .bind(locked.invoice_id)
    .bind(new_paid)
    .bind(next_inv_status)
    .bind(fully_paid)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let mut confirmed = false;
    if fully_paid {
        if let (Some(appt_id), Some(AppointmentStatus::PendingPayment)) =
            (locked.appointment_id, locked.appointment_status)
        {
            sqlx::query(
                "UPDATE appointments SET status = 'Scheduled'::appointment_status, payment_hold_expires_at = NULL WHERE id = $1",
            )
            .bind(appt_id)
            .execute(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
            confirmed = true;
        }
    }

    Ok((row_to_payment(pay_row), confirmed))
}

pub fn f64_to_decimal_2dp(val: f64) -> Result<Decimal, DomainError> {
    Decimal::from_f64(val)
        .map(|d| d.round_dp(2))
        .ok_or_else(|| {
            DomainError::validation_field("amount", "INVALID_DECIMAL", "Invalid numeric amount")
        })
}

pub fn decimal_to_minor_units(val: Decimal) -> i64 {
    (val * Decimal::new(100, 0))
        .round_dp(0)
        .to_i64()
        .unwrap_or(0)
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
