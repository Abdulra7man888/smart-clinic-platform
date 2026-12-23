//! Payment Gateway Webhook Reconciliation & Expired-Hold Auto-Refund Worker:
//! - `billing.payment.webhook`: locks `appointments -> invoices` in canonical order (`FOR UPDATE`),
//!   reconciles captures/failures, and queues auto-refunds when a delayed capture hits an expired hold.
//! - `billing.payment.auto_refund_expired_hold`: refunds the delayed capture via `PaymentGatewayAdapter`,
//!   emits a `High` `RefundIssued` audit log, and notifies the patient.

use chrono::{DateTime, Utc};
use clinic_domain::shared::outbox::{topics, OutboxPayloadEnvelope};
use clinic_infra::adapters::AdapterRegistry;
use serde_json::{json, Value};
use sqlx::{PgPool, Row};
use tracing::info;
use uuid::Uuid;

pub(super) async fn handle_payment_webhook(
    pool: &PgPool,
    _adapters: &AdapterRegistry,
    event_id: Uuid,
    data: &Value,
) -> Result<(), String> {
    let Some(webhook_event_id) = extract_uuid(data, "webhook_event_id") else {
        return Ok(());
    };

    let mut tx = pool
        .begin()
        .await
        .map_err(|e| format!("payment webhook tx begin failed: {e}"))?;

    let wh_row = sqlx::query(
        r#"
        SELECT id, clinic_id, gateway_provider, gateway_event_id, event_type,
               payload, processing_status::TEXT AS processing_status
        FROM payment_webhook_events
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(webhook_event_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| format!("payment webhook fetch failed: {e}"))?;

    let Some(wh) = wh_row else {
        let _ = tx.rollback().await;
        return Ok(());
    };
    if wh.get::<String, _>("processing_status") != "Received" {
        let _ = tx.rollback().await;
        return Ok(());
    }

    let clinic_id: Option<Uuid> = wh.get("clinic_id");
    let provider: String = wh.get("gateway_provider");
    let gateway_event_id: String = wh.get("gateway_event_id");
    let event_type: String = wh.get("event_type");
    let payload: Value = wh.get("payload");

    let invoice_id = extract_uuid(&payload, "invoice_id")
        .or_else(|| {
            payload
                .get("data")
                .and_then(|d| extract_uuid(d, "invoice_id"))
        })
        .or_else(|| {
            payload
                .get("metadata")
                .and_then(|m| extract_uuid(m, "invoice_id"))
        });

    let Some(inv_id) = invoice_id else {
        mark_webhook_processed(&mut tx, webhook_event_id, None, None).await?;
        tx.commit().await.map_err(|e| e.to_string())?;
        return Ok(());
    };

    // Canonical lock order: appointments FIRST -> invoices SECOND
    let peek_appt: Option<Option<Uuid>> =
        sqlx::query_scalar("SELECT appointment_id FROM invoices WHERE id = $1")
            .bind(inv_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;

    let Some(opt_appt_id) = peek_appt else {
        mark_webhook_processed(&mut tx, webhook_event_id, None, Some("Invoice not found")).await?;
        tx.commit().await.map_err(|e| e.to_string())?;
        return Ok(());
    };

    let mut appt_status: Option<String> = None;
    let mut hold_expires_at: Option<DateTime<Utc>> = None;
    if let Some(aid) = opt_appt_id {
        if let Some(arow) = sqlx::query(
            "SELECT status::TEXT AS status, payment_hold_expires_at FROM appointments WHERE id = $1 FOR UPDATE",
        )
        .bind(aid)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| e.to_string())?
        {
            appt_status = Some(arow.get("status"));
            hold_expires_at = arow.get("payment_hold_expires_at");
        }
    }

    let inv_row = sqlx::query(
        r#"
        SELECT id, clinic_id, patient_id, status::TEXT AS status,
               TRIM(currency)::TEXT AS currency,
               patient_responsibility_amount::FLOAT8 AS patient_resp,
               amount_paid::FLOAT8 AS amount_paid
        FROM invoices WHERE id = $1 FOR UPDATE
        "#,
    )
    .bind(inv_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;

    let inv_clinic_id: Uuid = inv_row.get("clinic_id");
    if clinic_id.is_some_and(|wh_cid| wh_cid != inv_clinic_id) {
        mark_webhook_processed(
            &mut tx,
            webhook_event_id,
            None,
            Some("Tenant clinic mismatch on webhook invoice"),
        )
        .await?;
        tx.commit().await.map_err(|e| e.to_string())?;
        return Ok(());
    }

    let inv_status: String = inv_row.get("status");
    let patient_id: Uuid = inv_row.get("patient_id");
    let currency: String = inv_row.get("currency");
    let patient_resp: f64 = inv_row.get("patient_resp");
    let amount_paid: f64 = inv_row.get("amount_paid");

    let amount = extract_amount(&payload).unwrap_or((patient_resp - amount_paid).max(0.01));
    let gateway_tx_id = extract_str(&payload, "gateway_transaction_id")
        .or_else(|| extract_str(&payload, "transaction_id"))
        .or_else(|| payload.get("data").and_then(|d| extract_str(d, "id")))
        .unwrap_or_else(|| format!("wh_tx_{provider}_{gateway_event_id}"));
    let payment_method = extract_str(&payload, "payment_method")
        .filter(|m| {
            matches!(
                m.as_str(),
                "Card" | "ApplePay" | "Mada" | "STCPay" | "Insurance" | "Cash" | "BankTransfer"
            )
        })
        .unwrap_or_else(|| "Card".to_string());

    let is_paid_event = matches!(
        event_type.as_str(),
        "payment_paid" | "payment.captured" | "payment_captured" | "charge.succeeded"
    );
    let is_failed_event = matches!(
        event_type.as_str(),
        "payment_failed" | "payment.failed" | "charge.failed"
    );

    if is_paid_event {
        let unswept_expired_hold = appt_status.as_deref() == Some("PendingPayment")
            && hold_expires_at.is_some_and(|exp| exp <= Utc::now());
        let hold_expired = inv_status == "Voided"
            || appt_status.as_deref() == Some("Cancelled")
            || unswept_expired_hold;
        if hold_expired {
            if unswept_expired_hold {
                if let Some(aid) = opt_appt_id {
                    let _ = sqlx::query(
                        "UPDATE appointments SET status = 'Cancelled'::appointment_status, cancelled_at = now(), cancellation_reason = 'Payment hold expired', payment_hold_expires_at = NULL WHERE id = $1",
                    )
                    .bind(aid)
                    .execute(&mut *tx)
                    .await;
                }
                if matches!(inv_status.as_str(), "Draft" | "Issued") && amount_paid <= 0.0 {
                    let _ = sqlx::query(
                        "UPDATE invoices SET status = 'Voided'::invoice_status, voided_at = now(), void_reason = 'Payment hold expired' WHERE id = $1",
                    )
                    .bind(inv_id)
                    .execute(&mut *tx)
                    .await;
                }
            }
            let auto_refund_payload = OutboxPayloadEnvelope::v1(
                None,
                json!({
                    "webhook_event_id": webhook_event_id,
                    "clinic_id": inv_clinic_id,
                    "invoice_id": inv_id,
                    "patient_id": patient_id,
                    "gateway_provider": provider,
                    "gateway_transaction_id": gateway_tx_id,
                    "amount": amount,
                    "currency": currency,
                    "reason": "Delayed payment webhook arrived after appointment payment hold expired",
                }),
            );
            let _ = sqlx::query(
                r#"
                INSERT INTO outbox_events (clinic_id, topic, payload, idempotency_key)
                VALUES ($1, $2, $3, $4)
                ON CONFLICT DO NOTHING
                "#,
            )
            .bind(inv_clinic_id)
            .bind(topics::BILLING_PAYMENT_AUTO_REFUND_EXPIRED_HOLD)
            .bind(serde_json::to_value(auto_refund_payload).unwrap_or_else(|_| json!({})))
            .bind(format!("auto_refund:{provider}:{gateway_event_id}"))
            .execute(&mut *tx)
            .await;

            mark_webhook_processed(&mut tx, webhook_event_id, None, None).await?;
            tx.commit().await.map_err(|e| e.to_string())?;
            info!(%event_id, %webhook_event_id, %inv_id, "delayed payment on expired hold queued for auto-refund");
            return Ok(());
        }

        if matches!(inv_status.as_str(), "Issued" | "PartiallyPaid") {
            let idem = format!("wh_pay:{provider}:{gateway_event_id}");
            let pay_id: Option<Uuid> = sqlx::query_scalar(
                r#"
                INSERT INTO payments (
                    clinic_id, invoice_id, patient_id, idempotency_key,
                    payment_type, payment_method, gateway_provider, gateway_transaction_id,
                    amount, currency, status, processed_at
                )
                VALUES (
                    $1, $2, $3, $4,
                    'Capture'::payment_type, $5::payment_method_type, $6, $7,
                    ROUND($8::NUMERIC, 2), $9, 'Captured'::payment_status, now()
                )
                ON CONFLICT DO NOTHING
                RETURNING id
                "#,
            )
            .bind(inv_clinic_id)
            .bind(inv_id)
            .bind(patient_id)
            .bind(&idem)
            .bind(&payment_method)
            .bind(&provider)
            .bind(&gateway_tx_id)
            .bind(amount)
            .bind(&currency)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;

            if let Some(pid) = pay_id {
                let new_paid = amount_paid + amount;
                let fully_paid = new_paid + 0.001 >= patient_resp;
                let next_status = if fully_paid { "Paid" } else { "PartiallyPaid" };
                sqlx::query(
                    r#"
                    UPDATE invoices
                    SET amount_paid = ROUND($2::NUMERIC, 2),
                        status = $3::invoice_status,
                        paid_at = CASE WHEN $4 THEN now() ELSE paid_at END
                    WHERE id = $1
                    "#,
                )
                .bind(inv_id)
                .bind(new_paid)
                .bind(next_status)
                .bind(fully_paid)
                .execute(&mut *tx)
                .await
                .map_err(|e| e.to_string())?;

                if fully_paid && appt_status.as_deref() == Some("PendingPayment") {
                    if let Some(aid) = opt_appt_id {
                        let _ = sqlx::query(
                            "UPDATE appointments SET status = 'Scheduled'::appointment_status, payment_hold_expires_at = NULL WHERE id = $1",
                        )
                        .bind(aid)
                        .execute(&mut *tx)
                        .await;
                    }
                }
                mark_webhook_processed(&mut tx, webhook_event_id, Some(pid), None).await?;
            } else {
                mark_webhook_processed(&mut tx, webhook_event_id, None, None).await?;
            }
        } else {
            mark_webhook_processed(&mut tx, webhook_event_id, None, None).await?;
        }
    } else if is_failed_event {
        let idem = format!("wh_fail:{provider}:{gateway_event_id}");
        let fail_msg = extract_str(&payload, "failure_message")
            .unwrap_or_else(|| "Gateway reported payment failure".to_string());
        let pay_id: Option<Uuid> = sqlx::query_scalar(
            r#"
            INSERT INTO payments (
                clinic_id, invoice_id, patient_id, idempotency_key,
                payment_type, payment_method, gateway_provider, gateway_transaction_id,
                amount, currency, status, failure_code, failure_message, processed_at
            )
            VALUES (
                $1, $2, $3, $4,
                'Capture'::payment_type, $5::payment_method_type, $6, $7,
                ROUND($8::NUMERIC, 2), $9, 'Failed'::payment_status, 'GATEWAY_FAILED', $10, now()
            )
            ON CONFLICT DO NOTHING
            RETURNING id
            "#,
        )
        .bind(inv_clinic_id)
        .bind(inv_id)
        .bind(patient_id)
        .bind(&idem)
        .bind(&payment_method)
        .bind(&provider)
        .bind(&gateway_tx_id)
        .bind(amount)
        .bind(&currency)
        .bind(&fail_msg)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;
        mark_webhook_processed(&mut tx, webhook_event_id, pay_id, None).await?;
    } else {
        mark_webhook_processed(&mut tx, webhook_event_id, None, None).await?;
    }

    tx.commit().await.map_err(|e| e.to_string())?;
    info!(%event_id, %webhook_event_id, %event_type, "payment webhook processed");
    Ok(())
}

pub(super) async fn handle_auto_refund_expired_hold(
    pool: &PgPool,
    adapters: &AdapterRegistry,
    event_id: Uuid,
    clinic_id: Option<Uuid>,
    data: &Value,
) -> Result<(), String> {
    let gw_tx_id = extract_str(data, "gateway_transaction_id")
        .unwrap_or_else(|| format!("expired_hold_{event_id}"));
    let amount = data.get("amount").and_then(Value::as_f64).unwrap_or(0.0);
    let minor_units = (amount * 100.0).round() as i64;
    let idem_key = format!("auto_refund_exec:{event_id}");

    let refund_ref = adapters
        .payment
        .refund(&idem_key, &gw_tx_id, minor_units.max(1))
        .await
        .map_err(|e| format!("auto-refund gateway call failed: {e}"))?;

    let invoice_id = extract_uuid(data, "invoice_id");
    let patient_id = extract_uuid(data, "patient_id");

    let _ = sqlx::query(
        r#"
        INSERT INTO audit_logs (
            clinic_id, actor_role, action, severity,
            target_entity_type, target_entity_id, patient_id, outcome, metadata
        )
        VALUES ($1, 'SystemWorker', 'RefundIssued'::audit_action, 'High'::audit_severity,
                'Invoice', $2, $3, 'Success', $4)
        "#,
    )
    .bind(clinic_id)
    .bind(invoice_id)
    .bind(patient_id)
    .bind(json!({
        "auto_refund": true,
        "gateway_transaction_id": gw_tx_id,
        "refund_reference": refund_ref,
        "amount": amount,
        "reason": "Delayed payment arrived after hold expired",
    }))
    .execute(pool)
    .await;

    if let Some(pid) = patient_id {
        if let Ok(Some(Some(user_id))) =
            sqlx::query_scalar::<_, Option<Uuid>>("SELECT user_id FROM patients WHERE id = $1")
                .bind(pid)
                .fetch_optional(pool)
                .await
        {
            let _ = sqlx::query(
                r#"
                INSERT INTO notifications (
                    clinic_id, user_id, channel, category, priority,
                    title, title_ar, body, body_ar, deep_link_path,
                    reference_entity_type, reference_entity_id, delivery_status, sent_at
                )
                VALUES (
                    $1, $2, 'InApp'::notification_channel, 'InvoiceReceipt'::notification_category,
                    'High'::notification_priority,
                    'Automatic Refund Issued — Expired Booking Hold',
                    'تم إصدار استرداد تلقائي — انتهت مهلة حجز الموعد',
                    $3, $4, '/patient/billing/invoices',
                    'Invoice', $5, 'Sent'::notification_delivery_status, now()
                )
                "#,
            )
            .bind(clinic_id)
            .bind(user_id)
            .bind(format!(
                "Your delayed payment ({amount:.2}) was automatically refunded (Ref: {refund_ref}) because the booking hold had already expired."
            ))
            .bind(format!(
                "تم استرداد دفعتك المتأخرة ({amount:.2}) تلقائياً (المرجع: {refund_ref}) نظراً لانتهاء مهلة حجز الموعد."
            ))
            .bind(invoice_id)
            .execute(pool)
            .await;
        }
    }

    info!(%event_id, %refund_ref, "expired-hold auto-refund executed");
    Ok(())
}

async fn mark_webhook_processed(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    webhook_event_id: Uuid,
    related_payment_id: Option<Uuid>,
    error_message: Option<&str>,
) -> Result<(), String> {
    let status = if error_message.is_some() {
        "Failed"
    } else {
        "Processed"
    };
    sqlx::query(
        r#"
        UPDATE payment_webhook_events
        SET processing_status = $2::webhook_processing_status,
            related_payment_id = COALESCE($3, related_payment_id),
            error_message = $4,
            processed_at = now()
        WHERE id = $1
        "#,
    )
    .bind(webhook_event_id)
    .bind(status)
    .bind(related_payment_id)
    .bind(error_message)
    .execute(&mut **tx)
    .await
    .map_err(|e| format!("mark webhook processed failed: {e}"))?;
    Ok(())
}

fn extract_str(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

fn extract_uuid(v: &Value, key: &str) -> Option<Uuid> {
    extract_str(v, key).and_then(|s| Uuid::parse_str(&s).ok())
}

fn extract_amount(v: &Value) -> Option<f64> {
    let raw = v
        .get("amount")
        .or_else(|| v.get("data").and_then(|d| d.get("amount")))
        .and_then(Value::as_f64)
        .filter(|a| a.is_finite() && *a > 0.0)?;
    // Moyasar native payloads include `amount_format` alongside integer minor-unit halalas.
    let is_minor_units = v.get("amount_format").is_some()
        || v.get("data").and_then(|d| d.get("amount_format")).is_some();
    Some(if is_minor_units { raw / 100.0 } else { raw })
}
