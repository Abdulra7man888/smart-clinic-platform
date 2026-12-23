//! Application Services for Patient Insurance Policies, NPHIES Eligibility Verification,
//! and CPT/ICD-10 Insurance Claims Adjudication / Appeals / Rebilling (`SCR-025`, `051`, `052`).

use crate::{
    middleware::guards::{enforce_patient_rebac, require_mandatory_consents, require_roles},
    services::checkout_payments::require_idempotency_key,
    state::AppState,
};
use chrono::{Duration, Utc};
use clinic_domain::{
    billing_insurance::insurance::{
        AdjudicateClaimRequest, AppealClaimRequest, CreateInsuranceClaimRequest,
        InsuranceClaimListResponse, InsuranceClaimView, InsurancePolicyInput,
        InsurancePolicyListResponse, InsurancePolicyView, ListEligibilityQueueQuery,
        ListInsuranceClaimsQuery, RebillPatientRequest, VerifyEligibilityRequest,
    },
    ehr_clinical::attachments::PresignedDownloadResponse,
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
        outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
    },
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::{insurance_claim_repo, insurance_policy_repo},
};
use serde_json::json;
use uuid::Uuid;

const EOB_PRESIGN_TTL_SECS: u64 = 300;

pub async fn list_patient_insurance_policies(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
) -> Result<Vec<InsurancePolicyView>, DomainError> {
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
    let rows = insurance_policy_repo::list_patient_policies(
        &mut tx,
        state.adapters.cipher.as_ref(),
        patient_id,
    )
    .await?;
    let _ = tx.rollback().await;
    Ok(rows)
}

pub async fn create_insurance_policy(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
    input: InsurancePolicyInput,
) -> Result<InsurancePolicyView, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::BillingSpecialist,
            ActorRole::Admin,
        ],
    )?;
    input.validate()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    if ctx.role == Some(ActorRole::Patient) {
        require_mandatory_consents(&mut tx, ctx).await?;
    }
    enforce_patient_rebac(state, &mut tx, ctx, patient_id, false).await?;

    let created = insurance_policy_repo::create_policy(
        &mut tx,
        state.adapters.cipher.as_ref(),
        patient_id,
        &input,
    )
    .await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "PHICreate",
        "Info",
        "InsurancePolicy",
        Some(created.id),
        Some(patient_id),
        "Success",
        json!({ "insurer_name": created.insurer_name, "is_primary": created.is_primary }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(created)
}

pub async fn update_insurance_policy(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
    policy_id: Uuid,
    input: InsurancePolicyInput,
) -> Result<InsurancePolicyView, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::BillingSpecialist,
            ActorRole::Admin,
        ],
    )?;
    input.validate()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    if ctx.role == Some(ActorRole::Patient) {
        require_mandatory_consents(&mut tx, ctx).await?;
    }
    enforce_patient_rebac(state, &mut tx, ctx, patient_id, false).await?;

    let updated = insurance_policy_repo::update_policy(
        &mut tx,
        state.adapters.cipher.as_ref(),
        patient_id,
        policy_id,
        &input,
    )
    .await?
    .ok_or_else(|| DomainError::NotFound("Insurance policy not found".to_string()))?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "InsurancePolicy",
        Some(updated.id),
        Some(patient_id),
        "Success",
        json!({ "insurer_name": updated.insurer_name, "is_primary": updated.is_primary }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(updated)
}

pub async fn list_insurance_eligibility_queue(
    state: &AppState,
    ctx: &RequestContext,
    query: ListEligibilityQueueQuery,
) -> Result<InsurancePolicyListResponse, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::BillingSpecialist,
            ActorRole::Receptionist,
            ActorRole::Admin,
        ],
    )?;
    query.validate()?;
    let _ = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let (data, meta) = insurance_policy_repo::list_eligibility_queue(
        &mut tx,
        state.adapters.cipher.as_ref(),
        &query,
    )
    .await?;
    let _ = tx.rollback().await;
    Ok(InsurancePolicyListResponse { data, meta })
}

pub async fn verify_insurance_eligibility(
    state: &AppState,
    ctx: &RequestContext,
    policy_id: Uuid,
    req: VerifyEligibilityRequest,
) -> Result<InsurancePolicyView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    req.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let user_id = ctx.require_user_id()?;

    // 1. Read & decrypt policy metadata in a short read-only tx (never hold locks during external NPHIES HTTP I/O)
    let mut read_tx = state.db.begin_tx(ctx).await?;
    let target = insurance_policy_repo::get_policy_for_verification(
        &mut read_tx,
        state.adapters.cipher.as_ref(),
        policy_id,
    )
    .await?
    .ok_or_else(|| DomainError::NotFound("Insurance policy not found".to_string()))?;
    let _ = read_tx.rollback().await;

    // 2. Resolve eligibility outside any DB transaction
    let resolved_status = if req.mode == "ManualOverride" {
        req.eligibility_status
            .as_deref()
            .unwrap_or("Eligible")
            .to_string()
    } else if target.coverage_end_date < Utc::now().date_naive() {
        "Expired".to_string()
    } else {
        let eligible = state
            .adapters
            .nphies
            .verify_eligibility(&target.insurer_code, &target.decrypted_member_id)
            .await?;
        if eligible {
            "Eligible".to_string()
        } else {
            "Ineligible".to_string()
        }
    };

    // 3. Persist verification result + audit log in an atomic write tx
    let mut tx = state.db.begin_tx(ctx).await?;
    let staff_id =
        insurance_policy_repo::resolve_staff_member_id(&mut tx, user_id, clinic_id).await?;
    let updated = insurance_policy_repo::apply_eligibility_result(
        &mut tx,
        state.adapters.cipher.as_ref(),
        policy_id,
        staff_id,
        &resolved_status,
        &req,
    )
    .await?
    .ok_or_else(|| DomainError::NotFound("Insurance policy not found".to_string()))?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "InsurancePolicy",
        Some(updated.id),
        Some(target.patient_id),
        "Success",
        json!({ "mode": req.mode, "eligibility_status": updated.eligibility_status }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(updated)
}

// -----------------------------------------------------------------------------
// Insurance Claims (`SCR-052`)
// -----------------------------------------------------------------------------

pub async fn list_insurance_claims(
    state: &AppState,
    ctx: &RequestContext,
    query: ListInsuranceClaimsQuery,
) -> Result<InsuranceClaimListResponse, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::BillingSpecialist,
            ActorRole::Receptionist,
            ActorRole::Admin,
        ],
    )?;
    query.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let (data, meta) = insurance_claim_repo::list_claims(&mut tx, clinic_id, &query).await?;
    let _ = tx.rollback().await;
    Ok(InsuranceClaimListResponse { data, meta })
}

pub async fn submit_insurance_claim(
    state: &AppState,
    ctx: &RequestContext,
    req: CreateInsuranceClaimRequest,
) -> Result<InsuranceClaimView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    req.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let user_id = ctx.require_user_id()?;
    let idempotency_key = require_idempotency_key(ctx)?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let staff_id =
        insurance_policy_repo::resolve_staff_member_id(&mut tx, user_id, clinic_id).await?;
    let claim =
        insurance_claim_repo::submit_claim(&mut tx, clinic_id, staff_id, &idempotency_key, &req)
            .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "InvoiceIssued",
        "Info",
        "InsuranceClaim",
        Some(claim.id),
        Some(claim.patient_id),
        "Success",
        json!({ "claim_number": claim.claim_number, "claimed_amount": claim.claimed_amount }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(claim)
}

pub async fn get_claim_eob_url(
    state: &AppState,
    ctx: &RequestContext,
    claim_id: Uuid,
) -> Result<PresignedDownloadResponse, DomainError> {
    let _ = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::BillingSpecialist,
            ActorRole::Receptionist,
            ActorRole::Admin,
        ],
    )?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let meta = insurance_claim_repo::get_claim_eob_meta(&mut tx, claim_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Insurance claim not found".to_string()))?;
    enforce_patient_rebac(state, &mut tx, ctx, meta.patient_id, true).await?;

    let download_url = state
        .adapters
        .storage
        .presign_get(&meta.eob_storage_key, EOB_PRESIGN_TTL_SECS)
        .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIExport",
        "Info",
        "InsuranceClaim",
        Some(meta.id),
        Some(meta.patient_id),
        "Success",
        json!({ "claim_number": meta.claim_number, "document": "EOB" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(PresignedDownloadResponse {
        download_url,
        expires_at: Utc::now() + Duration::seconds(EOB_PRESIGN_TTL_SECS as i64),
        content_type: Some("application/pdf".to_string()),
    })
}

pub async fn adjudicate_insurance_claim(
    state: &AppState,
    ctx: &RequestContext,
    claim_id: Uuid,
    req: AdjudicateClaimRequest,
) -> Result<InsuranceClaimView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    req.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let idempotency_key = require_idempotency_key(ctx)?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let claim = insurance_claim_repo::adjudicate_claim(
        &mut tx,
        clinic_id,
        claim_id,
        &idempotency_key,
        &req,
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PaymentProcessed",
        "Info",
        "InsuranceClaim",
        Some(claim.id),
        Some(claim.patient_id),
        "Success",
        json!({
            "claim_number": claim.claim_number,
            "status": claim.status,
            "approved_amount": claim.approved_amount,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(claim)
}

pub async fn appeal_denied_claim(
    state: &AppState,
    ctx: &RequestContext,
    claim_id: Uuid,
    req: AppealClaimRequest,
) -> Result<InsuranceClaimView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    req.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let _ = require_idempotency_key(ctx)?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let claim = insurance_claim_repo::appeal_claim(&mut tx, clinic_id, claim_id, &req).await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "InsuranceClaim",
        Some(claim.id),
        Some(claim.patient_id),
        "Success",
        json!({ "claim_number": claim.claim_number, "action": "appealed" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(claim)
}

pub async fn rebill_denied_claim_to_patient(
    state: &AppState,
    ctx: &RequestContext,
    claim_id: Uuid,
    req: RebillPatientRequest,
) -> Result<InsuranceClaimView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    req.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let idempotency_key = require_idempotency_key(ctx)?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let (claim, currency) =
        insurance_claim_repo::rebill_claim_to_patient(&mut tx, clinic_id, claim_id, &req).await?;

    if req.notify_patient {
        let payload = OutboxPayloadEnvelope::v1(
            Some(ctx.request_id),
            json!({
                "event": "invoice_payment_link",
                "invoice_id": claim.invoice_id,
                "invoice_number": claim.claim_number,
                "patient_id": claim.patient_id,
                "channel": "Email",
                "amount": req.transfer_amount,
                "currency": currency,
                "checkout_url": format!("{}/patient/billing/invoices?invoice={}", state.config.web_app_url, claim.invoice_id),
                "category": "InvoiceReceipt",
            }),
        );
        enqueue_outbox(
            &mut tx,
            &NewOutboxEvent {
                clinic_id: Some(claim.clinic_id),
                topic: topics::NOTIFICATION_DISPATCH.to_string(),
                payload: serde_json::to_value(payload)
                    .map_err(|e| DomainError::Internal(e.to_string()))?,
                idempotency_key: Some(format!("rebill_notify:{idempotency_key}")),
            },
        )
        .await?;
    }

    emit_audit_log(
        &mut tx,
        ctx,
        "InvoiceIssued",
        "Warning",
        "InsuranceClaim",
        Some(claim.id),
        Some(claim.patient_id),
        "Success",
        json!({
            "claim_number": claim.claim_number,
            "action": "rebilled_to_patient",
            "transfer_amount": req.transfer_amount,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(claim)
}
