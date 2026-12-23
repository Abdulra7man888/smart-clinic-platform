//! Application Services for Payments Ledger, Payment Retry, Idempotent Refunds (+ Auto ZATCA
//! CreditNote), and Clinic-Scoped Payment Gateway Webhooks (`SCR-049`, `SCR-050`, `NFR-3.2`).

use crate::{
    middleware::guards::require_roles,
    services::checkout_payments::{self, require_idempotency_key},
    state::AppState,
};
use clinic_domain::{
    billing_insurance::ledger::{
        IssueRefundRequest, ListPaymentsQuery, PaymentListResponse, PaymentWebhookAck,
    },
    scheduling::models::{CapturePaymentRequest, PaymentView},
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
        outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
    },
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::{billing_refund_webhook_repo, payment_repo},
};
use serde_json::{json, Value};
use uuid::Uuid;

pub async fn list_payments_ledger(
    state: &AppState,
    ctx: &RequestContext,
    query: ListPaymentsQuery,
) -> Result<PaymentListResponse, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    query.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let (data, meta) =
        billing_refund_webhook_repo::list_payments_ledger(&mut tx, clinic_id, &query).await?;
    let _ = tx.rollback().await;
    Ok(PaymentListResponse { data, meta })
}

pub async fn retry_invoice_payment(
    state: &AppState,
    ctx: &RequestContext,
    invoice_id: Uuid,
    req: CapturePaymentRequest,
) -> Result<PaymentView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    checkout_payments::capture_invoice_payment(state, ctx, invoice_id, req).await
}

/// Idempotent full or partial gateway refund + automatic linked ZATCA `CreditNote` + outbox enqueue.
pub async fn issue_payment_refund(
    state: &AppState,
    ctx: &RequestContext,
    payment_id: Uuid,
    req: IssueRefundRequest,
) -> Result<PaymentView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    req.validate()?;
    let idempotency_key = require_idempotency_key(ctx)?;
    let refund_dec = payment_repo::f64_to_decimal_2dp(req.amount)?;

    let mut tx = state.db.begin_tx(ctx).await?;
    if let Some(existing) =
        payment_repo::find_payment_by_idempotency_key(&mut tx, &idempotency_key).await?
    {
        let _ = tx.rollback().await;
        if existing.parent_payment_id != Some(payment_id) {
            return Err(DomainError::IdempotencyConflict(
                "Idempotency-Key was already used for a different refund".to_string(),
            ));
        }
        return Ok(existing);
    }

    let target = billing_refund_webhook_repo::lock_payment_for_refund(&mut tx, payment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Payment not found".to_string()))?;

    if target.payment_type != "Capture"
        || !matches!(target.payment_status.as_str(), "Captured" | "Refunded")
    {
        let _ = tx.rollback().await;
        return Err(DomainError::StateMachineViolation {
            public_detail: "Only captured payments can be refunded".to_string(),
            internal_detail: format!(
                "payment {payment_id} type={} status={}",
                target.payment_type, target.payment_status
            ),
        });
    }

    let remaining_on_payment =
        (target.payment_amount - target.prior_refunds_on_payment).round_dp(2);
    let remaining_on_invoice =
        (target.invoice_amount_paid - target.invoice_amount_refunded).round_dp(2);
    let max_refundable = remaining_on_payment.min(remaining_on_invoice);
    if refund_dec > max_refundable {
        let _ = tx.rollback().await;
        return Err(DomainError::validation_field(
            "amount",
            "REFUND_EXCEEDS_CAPTURED_BALANCE",
            format!("Refund amount exceeds remaining refundable balance ({max_refundable})"),
        ));
    }

    let gw_tx_id = target
        .gateway_transaction_id
        .as_deref()
        .unwrap_or("offline_capture");
    let minor_units = payment_repo::decimal_to_minor_units(refund_dec);
    let refund_gw_id = state
        .adapters
        .payment
        .refund(&idempotency_key, gw_tx_id, minor_units)
        .await?;

    let (refund_payment, credit_note) = billing_refund_webhook_repo::record_refund_and_credit_note(
        &mut tx,
        &target,
        &idempotency_key,
        &refund_gw_id,
        refund_dec,
        &req.refund_reason,
    )
    .await?;

    let payload = OutboxPayloadEnvelope::v1(
        Some(ctx.request_id),
        json!({
            "invoice_id": credit_note.id,
            "parent_invoice_id": target.invoice_id,
            "refund_payment_id": refund_payment.id,
            "clinic_id": target.clinic_id,
        }),
    );
    enqueue_outbox(
        &mut tx,
        &NewOutboxEvent {
            clinic_id: Some(target.clinic_id),
            topic: topics::BILLING_CREDIT_NOTE_ISSUED.to_string(),
            payload: serde_json::to_value(payload)
                .map_err(|e| DomainError::Internal(e.to_string()))?,
            idempotency_key: Some(format!("zatca:credit_note:{}", credit_note.id)),
        },
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "RefundIssued",
        "High",
        "Payment",
        Some(refund_payment.id),
        Some(target.patient_id),
        "Success",
        json!({
            "parent_payment_id": payment_id,
            "invoice_id": target.invoice_id,
            "credit_note_id": credit_note.id,
            "amount": refund_payment.amount,
            "refund_reason": req.refund_reason.trim(),
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(refund_payment)
}

/// `POST /webhooks/payments/{provider}/{clinicId}` — Clinic-scoped HMAC verification,
/// idempotent persistence in `payment_webhook_events`, and async outbox handoff.
pub async fn ingest_payment_webhook(
    state: &AppState,
    ctx: &RequestContext,
    provider: &str,
    clinic_id: Uuid,
    signature_header: Option<&str>,
    raw_body: &[u8],
) -> Result<PaymentWebhookAck, DomainError> {
    let clean_provider = provider.trim().to_ascii_lowercase();
    if !matches!(clean_provider.as_str(), "moyasar" | "hyperpay" | "stripe") {
        return Err(DomainError::validation_field(
            "provider",
            "INVALID_PAYMENT_PROVIDER",
            "Payment webhook provider must be moyasar, hyperpay, or stripe",
        ));
    }

    let provided_sig = signature_header
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            DomainError::Unauthorized("Missing payment webhook signature header".to_string())
        })?;

    let body_str = std::str::from_utf8(raw_body).map_err(|_| {
        DomainError::Validation("Payment webhook payload must be valid UTF-8 JSON".to_string())
    })?;
    let expected_sig = state
        .adapters
        .cipher
        .blind_index_hmac(&format!("pay_wh:{clean_provider}:{clinic_id}:{body_str}"))?;
    if !constant_time_eq(provided_sig.as_bytes(), expected_sig.as_bytes()) {
        return Err(DomainError::Unauthorized(
            "Invalid payment webhook signature".to_string(),
        ));
    }

    let payload: Value = serde_json::from_slice(raw_body)
        .map_err(|_| DomainError::Validation("Malformed payment webhook JSON payload".into()))?;
    let event_id = payload
        .get("id")
        .or_else(|| payload.get("event_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 128)
        .ok_or_else(|| {
            DomainError::validation_field(
                "id",
                "MISSING_GATEWAY_EVENT_ID",
                "Webhook payload must include a non-empty event id",
            )
        })?;
    let event_type = payload
        .get("type")
        .or_else(|| payload.get("event_type"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 100)
        .unwrap_or("payment_paid");

    let tenant_ctx = RequestContext {
        request_id: ctx.request_id,
        clinic_id: Some(clinic_id),
        clinic_ids: vec![clinic_id],
        role: Some(ActorRole::Admin),
        ..Default::default()
    };

    let mut tx = state.db.begin_tx(&tenant_ctx).await?;
    let (webhook_event_id, is_duplicate) =
        billing_refund_webhook_repo::record_payment_webhook_event(
            &mut tx,
            clinic_id,
            &clean_provider,
            event_id,
            event_type,
            &payload,
        )
        .await?;

    if is_duplicate {
        tx.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        return Ok(PaymentWebhookAck {
            webhook_event_id,
            processing_status: "DuplicateIgnored".to_string(),
        });
    }

    let outbox_payload = OutboxPayloadEnvelope::v1(
        Some(ctx.request_id),
        json!({
            "webhook_event_id": webhook_event_id,
            "clinic_id": clinic_id,
            "provider": clean_provider,
            "event_type": event_type,
        }),
    );
    enqueue_outbox(
        &mut tx,
        &NewOutboxEvent {
            clinic_id: Some(clinic_id),
            topic: topics::BILLING_PAYMENT_WEBHOOK.to_string(),
            payload: serde_json::to_value(outbox_payload)
                .map_err(|e| DomainError::Internal(e.to_string()))?,
            idempotency_key: Some(format!("pay_wh_outbox:{webhook_event_id}")),
        },
    )
    .await?;

    emit_audit_log(
        &mut tx,
        &tenant_ctx,
        "PaymentProcessed",
        "Info",
        "PaymentWebhookEvent",
        Some(webhook_event_id),
        None,
        "Success",
        json!({ "provider": clean_provider, "event_id": event_id, "event_type": event_type }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(PaymentWebhookAck {
        webhook_event_id,
        processing_status: "Received".to_string(),
    })
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
