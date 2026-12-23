//! Application Services for Patient Subscriptions & Cloud KMS AEAD Saved Payment Methods
//! (`SCR-013`, `SCR-025`).

use crate::{
    middleware::guards::{enforce_patient_rebac, require_mandatory_consents, require_roles},
    services::checkout_payments::require_idempotency_key,
    state::AppState,
};
use clinic_domain::{
    billing_insurance::catalog::{
        CreateSavedPaymentMethodRequest, EnrollSubscriptionRequest, EnrollSubscriptionResponse,
        PatientSubscriptionView, SavedPaymentMethodView,
    },
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
        outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
    },
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::{billing_subscription_repo, checkout_repo, saved_payment_method_repo},
};
use serde_json::json;
use uuid::Uuid;

pub async fn list_patient_subscriptions(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
) -> Result<Vec<PatientSubscriptionView>, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::BillingSpecialist,
            ActorRole::Receptionist,
            ActorRole::Admin,
        ],
    )?;
    let mut tx = state.db.begin_tx(ctx).await?;
    enforce_patient_rebac(state, &mut tx, ctx, patient_id, true).await?;
    let rows = billing_subscription_repo::list_patient_subscriptions(&mut tx, patient_id).await?;
    let _ = tx.rollback().await;
    Ok(rows)
}

pub async fn enroll_patient_subscription(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
    req: EnrollSubscriptionRequest,
) -> Result<EnrollSubscriptionResponse, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::BillingSpecialist,
            ActorRole::Receptionist,
            ActorRole::Admin,
        ],
    )?;
    let idempotency_key = require_idempotency_key(ctx)?;
    let mut tx = state.db.begin_tx(ctx).await?;
    if ctx.role == Some(ActorRole::Patient) {
        require_mandatory_consents(&mut tx, ctx).await?;
    }
    enforce_patient_rebac(state, &mut tx, ctx, patient_id, false).await?;

    if let Some((subscription, invoice)) =
        billing_subscription_repo::find_subscription_enrollment_by_idempotency(
            &mut tx,
            &idempotency_key,
        )
        .await?
    {
        let _ = tx.rollback().await;
        if subscription.patient_id != patient_id
            || subscription.subscription_plan_id != req.subscription_plan_id
        {
            return Err(DomainError::IdempotencyConflict(
                "Idempotency-Key was already used for a different subscription enrollment"
                    .to_string(),
            ));
        }
        return Ok(EnrollSubscriptionResponse {
            subscription,
            invoice,
        });
    }

    if let Some(spm_id) = req.saved_payment_method_id {
        let exists = saved_payment_method_repo::get_encrypted_token(&mut tx, patient_id, spm_id)
            .await?
            .is_some();
        if !exists {
            let _ = tx.rollback().await;
            return Err(DomainError::NotFound(
                "Saved payment method not found for this patient".to_string(),
            ));
        }
    }

    let expected_clinic_id = if ctx.role == Some(ActorRole::Patient) {
        None
    } else {
        Some(ctx.require_clinic_id()?)
    };
    let is_vat_exempt = checkout_repo::get_patient_vat_exempt(&mut tx, patient_id).await?;
    let (subscription, invoice) =
        billing_subscription_repo::enroll_patient_subscription_with_invoice(
            &mut tx,
            patient_id,
            req.subscription_plan_id,
            expected_clinic_id,
            req.auto_renew,
            is_vat_exempt,
            &idempotency_key,
        )
        .await?;

    let payload = OutboxPayloadEnvelope::v1(
        Some(ctx.request_id),
        json!({ "invoice_id": invoice.id, "clinic_id": invoice.clinic_id }),
    );
    enqueue_outbox(
        &mut tx,
        &NewOutboxEvent {
            clinic_id: Some(invoice.clinic_id),
            topic: topics::BILLING_INVOICE_ISSUED.to_string(),
            payload: serde_json::to_value(payload)
                .map_err(|e| DomainError::Internal(e.to_string()))?,
            idempotency_key: Some(format!("zatca:invoice:{}", invoice.id)),
        },
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "InvoiceIssued",
        "Info",
        "PatientSubscription",
        Some(subscription.id),
        Some(patient_id),
        "Success",
        json!({ "invoice_id": invoice.id, "plan_id": req.subscription_plan_id }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(EnrollSubscriptionResponse {
        subscription,
        invoice,
    })
}

pub async fn cancel_patient_subscription(
    state: &AppState,
    ctx: &RequestContext,
    subscription_id: Uuid,
) -> Result<PatientSubscriptionView, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::BillingSpecialist,
            ActorRole::Admin,
        ],
    )?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let cancelled =
        billing_subscription_repo::cancel_patient_subscription(&mut tx, subscription_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Patient subscription not found".to_string()))?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "PatientSubscription",
        Some(cancelled.id),
        Some(cancelled.patient_id),
        "Success",
        json!({ "action": "cancelled" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(cancelled)
}

pub async fn list_saved_payment_methods(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<Vec<SavedPaymentMethodView>, DomainError> {
    require_roles(ctx, &[ActorRole::Patient])?;
    let patient_id = ctx
        .patient_id
        .ok_or_else(|| DomainError::Validation("Active patient profile required".to_string()))?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let rows = saved_payment_method_repo::list_saved_payment_methods(&mut tx, patient_id).await?;
    let _ = tx.rollback().await;
    Ok(rows)
}

pub async fn add_saved_payment_method(
    state: &AppState,
    ctx: &RequestContext,
    req: CreateSavedPaymentMethodRequest,
) -> Result<SavedPaymentMethodView, DomainError> {
    require_roles(ctx, &[ActorRole::Patient])?;
    req.validate()?;
    let patient_id = ctx
        .patient_id
        .ok_or_else(|| DomainError::Validation("Active patient profile required".to_string()))?;
    let encrypted_token = state
        .adapters
        .cipher
        .encrypt(req.gateway_token.trim().as_bytes(), 1)?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let created = saved_payment_method_repo::create_saved_payment_method(
        &mut tx,
        patient_id,
        &encrypted_token,
        1,
        &req,
    )
    .await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "SavedPaymentMethod",
        Some(created.id),
        Some(patient_id),
        "Success",
        json!({ "action": "added", "provider": created.gateway_provider, "last4": created.last4 }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(created)
}

pub async fn delete_saved_payment_method(
    state: &AppState,
    ctx: &RequestContext,
    method_id: Uuid,
) -> Result<(), DomainError> {
    require_roles(ctx, &[ActorRole::Patient])?;
    let patient_id = ctx
        .patient_id
        .ok_or_else(|| DomainError::Validation("Active patient profile required".to_string()))?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let removed =
        saved_payment_method_repo::deactivate_saved_payment_method(&mut tx, patient_id, method_id)
            .await?;
    if !removed {
        let _ = tx.rollback().await;
        return Err(DomainError::NotFound(
            "Saved payment method not found".to_string(),
        ));
    }
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "SavedPaymentMethod",
        Some(method_id),
        Some(patient_id),
        "Success",
        json!({ "action": "removed" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(())
}
