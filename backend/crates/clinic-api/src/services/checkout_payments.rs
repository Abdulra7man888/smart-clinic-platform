//! Lean Checkout Invoice Read, Promo Preview, and Mock Payment Capture Service (`SCR-013`).
//! Enforces canonical lock ordering (`appointments -> invoices` FOR UPDATE) and `422 HOLD_EXPIRED`.

use crate::{middleware::guards::require_roles, state::AppState};
use chrono::Utc;
use clinic_domain::scheduling::{
    fsm::AppointmentStatus,
    models::{
        CapturePaymentRequest, InvoiceView, PaymentView, ValidatePromoCodeRequest,
        ValidatePromoCodeResponse,
    },
};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
};
use clinic_infra::{
    db::emit_audit_log,
    repos::{checkout_repo, payment_repo, saved_payment_method_repo, slot_cache},
};
use serde_json::json;
use uuid::Uuid;

pub async fn get_invoice(
    state: &AppState,
    ctx: &RequestContext,
    invoice_id: Uuid,
) -> Result<InvoiceView, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Receptionist,
            ActorRole::BillingSpecialist,
            ActorRole::Admin,
        ],
    )?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let inv = checkout_repo::get_invoice_by_id(&mut tx, invoice_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Invoice not found".to_string()))?;
    let _ = tx.rollback().await;
    Ok(inv)
}

pub async fn validate_promo_code(
    state: &AppState,
    ctx: &RequestContext,
    req: ValidatePromoCodeRequest,
) -> Result<ValidatePromoCodeResponse, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Receptionist,
            ActorRole::BillingSpecialist,
            ActorRole::Admin,
        ],
    )?;
    let mut tx = state.db.begin_public_read_only_tx().await?;
    let res =
        checkout_repo::lookup_promo_code(&mut tx, req.clinic_id, &req.code, req.subtotal_amount)
            .await?;
    let _ = tx.rollback().await;
    Ok(res)
}

pub async fn capture_invoice_payment(
    state: &AppState,
    ctx: &RequestContext,
    invoice_id: Uuid,
    req: CapturePaymentRequest,
) -> Result<PaymentView, DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Receptionist,
            ActorRole::BillingSpecialist,
            ActorRole::Admin,
        ],
    )?;
    req.validate()?;
    let idempotency_key = require_idempotency_key(ctx)?;
    let amount_dec = payment_repo::f64_to_decimal_2dp(req.amount)?;

    let mut tx = state.db.begin_tx(ctx).await?;

    if let Some(existing_pay) =
        payment_repo::find_payment_by_idempotency_key(&mut tx, &idempotency_key).await?
    {
        let _ = tx.rollback().await;
        if existing_pay.invoice_id != invoice_id {
            return Err(DomainError::IdempotencyConflict(
                "Idempotency-Key was already used for a different invoice".to_string(),
            ));
        }
        return Ok(existing_pay);
    }

    // Canonical deadlock-free lock order: appointments FIRST -> invoices SECOND
    let locked = payment_repo::lock_appointment_and_invoice_for_payment(&mut tx, invoice_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Invoice not found".to_string()))?;

    if role == ActorRole::Patient && ctx.patient_id != Some(locked.patient_id) {
        let _ = tx.rollback().await;
        return Err(DomainError::RebacForbidden {
            detail: "Cannot capture payment for another patient's invoice".to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }

    // Guard 422 HOLD_EXPIRED before calling gateway adapter
    if let Some(appt_status) = locked.appointment_status {
        let expired = appt_status == AppointmentStatus::Cancelled
            || (appt_status == AppointmentStatus::PendingPayment
                && locked
                    .payment_hold_expires_at
                    .is_some_and(|exp| exp <= Utc::now()));
        if expired {
            let _ = tx.rollback().await;
            return Err(DomainError::HoldExpired {
                detail: "Payment hold for this appointment has expired and the slot was released. Please select a new slot.".to_string(),
            });
        }
    }

    if !matches!(locked.invoice_status.as_str(), "Issued" | "PartiallyPaid") {
        let _ = tx.rollback().await;
        return Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Cannot capture payment on an invoice in {} status",
                locked.invoice_status
            ),
            internal_detail: format!("invoice status {}", locked.invoice_status),
        });
    }

    let decrypted_saved_token = if let Some(spm_id) = req.saved_payment_method_id {
        let Some((ciphertext, key_ver)) =
            saved_payment_method_repo::get_encrypted_token(&mut tx, locked.patient_id, spm_id)
                .await?
        else {
            let _ = tx.rollback().await;
            return Err(DomainError::NotFound(
                "Saved payment method not found".to_string(),
            ));
        };
        let bytes = state.adapters.cipher.decrypt(&ciphertext, key_ver)?;
        Some(String::from_utf8(bytes).map_err(|_| {
            DomainError::Internal("Decrypted payment token is not valid UTF-8".into())
        })?)
    } else {
        None
    };

    let source_token = req
        .gateway_source_token
        .as_deref()
        .or(decrypted_saved_token.as_deref())
        .unwrap_or("tok_mock_valid");
    let minor_units = payment_repo::decimal_to_minor_units(amount_dec);
    let gateway_tx_id = state
        .adapters
        .payment
        .capture_or_hold(
            &idempotency_key,
            minor_units,
            &locked.currency,
            source_token,
        )
        .await?;

    let payment_type = req.payment_type.as_deref().unwrap_or("Capture");
    let (payment, confirmed) = payment_repo::record_captured_payment_and_confirm_appointment(
        &mut tx,
        &locked,
        &idempotency_key,
        payment_type,
        &req.payment_method,
        req.saved_payment_method_id,
        state.adapters.payment.provider_name(),
        &gateway_tx_id,
        amount_dec,
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PaymentProcessed",
        "Info",
        "Payment",
        Some(payment.id),
        Some(locked.patient_id),
        "Success",
        json!({
            "invoice_id": invoice_id,
            "appointment_id": locked.appointment_id,
            "appointment_confirmed": confirmed,
            "payment_method": payment.payment_method,
            "amount": payment.amount,
        }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    if let Some(doc_id) = locked.doctor_id {
        slot_cache::invalidate_doctor_slots_cache(state.cache.as_ref(), doc_id).await;
    }

    Ok(payment)
}

pub(crate) fn require_idempotency_key(ctx: &RequestContext) -> Result<String, DomainError> {
    ctx.idempotency_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty() && k.len() <= 128)
        .map(ToString::to_string)
        .ok_or_else(|| {
            DomainError::validation_field(
                "Idempotency-Key",
                "IDEMPOTENCY_KEY_REQUIRED",
                "A unique Idempotency-Key header (1-128 chars) is required for this mutation",
            )
        })
}
