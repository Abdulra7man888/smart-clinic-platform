//! Application Services for ZATCA VAT Ledger Reporting & Hybrid Consultant Doctor Payouts
//! (`SCR-039`, `SCR-053`, `FR-6.5`).

use crate::{
    middleware::guards::require_roles, services::checkout_payments::require_idempotency_key,
    state::AppState,
};
use chrono::{Duration, Utc};
use clinic_domain::{
    billing_insurance::reports_payouts::{
        parse_activity_month, DoctorActivityQuery, DoctorActivitySummary, DoctorOwnPayoutsResponse,
        DoctorPayoutListResponse, DoctorPayoutView, GenerateDoctorPayoutRequest,
        ListDoctorPayoutsQuery, MarkPayoutTransferredRequest, VatExportQuery, VatLedgerQuery,
        VatLedgerReport,
    },
    ehr_clinical::attachments::PresignedDownloadResponse,
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
    },
};
use clinic_infra::{
    db::emit_audit_log,
    repos::{insurance_policy_repo, vat_payout_repo},
};
use serde_json::json;
use uuid::Uuid;

const EXPORT_PRESIGN_TTL_SECS: u64 = 300;

pub async fn get_vat_ledger_report(
    state: &AppState,
    ctx: &RequestContext,
    query: VatLedgerQuery,
) -> Result<VatLedgerReport, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    query.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let (tz, currency) =
        vat_payout_repo::resolve_clinic_tz_and_currency(&mut tx, clinic_id).await?;
    let report = vat_payout_repo::compute_vat_ledger(
        &mut tx,
        clinic_id,
        &tz,
        &currency,
        query.period_start,
        query.period_end,
    )
    .await?;
    let _ = tx.rollback().await;
    Ok(report)
}

pub async fn export_vat_ledger(
    state: &AppState,
    ctx: &RequestContext,
    query: VatExportQuery,
) -> Result<PresignedDownloadResponse, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    let fmt = query.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let storage_key = format!(
        "clinics/{clinic_id}/reports/vat-ledger-{}-{}.{fmt}",
        query.period_start, query.period_end
    );
    let download_url = state
        .adapters
        .storage
        .presign_get(&storage_key, EXPORT_PRESIGN_TTL_SECS)
        .await?;

    let mut tx = state.db.begin_tx(ctx).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "PHIExport",
        "Info",
        "VatLedgerReport",
        None,
        None,
        "Success",
        json!({
            "period_start": query.period_start.to_string(),
            "period_end": query.period_end.to_string(),
            "format": fmt,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    let content_type = if fmt == "pdf" {
        "application/pdf"
    } else {
        "text/csv"
    };
    Ok(PresignedDownloadResponse {
        download_url,
        expires_at: Utc::now() + Duration::seconds(EXPORT_PRESIGN_TTL_SECS as i64),
        content_type: Some(content_type.to_string()),
    })
}

pub async fn list_clinic_doctor_payouts(
    state: &AppState,
    ctx: &RequestContext,
    query: ListDoctorPayoutsQuery,
) -> Result<DoctorPayoutListResponse, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    query.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let (data, meta) = vat_payout_repo::list_clinic_payouts(&mut tx, clinic_id, &query).await?;
    let _ = tx.rollback().await;
    Ok(DoctorPayoutListResponse { data, meta })
}

pub async fn generate_doctor_payout_batch(
    state: &AppState,
    ctx: &RequestContext,
    req: GenerateDoctorPayoutRequest,
) -> Result<DoctorPayoutView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    req.validate()?;
    let _ = require_idempotency_key(ctx)?;
    let clinic_id = ctx.require_clinic_id()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let (tz, currency) =
        vat_payout_repo::resolve_clinic_tz_and_currency(&mut tx, clinic_id).await?;
    let payout =
        vat_payout_repo::generate_doctor_payout_batch(&mut tx, clinic_id, &tz, &currency, &req)
            .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PaymentProcessed",
        "Info",
        "DoctorPayout",
        Some(payout.id),
        None,
        "Success",
        json!({
            "batch_number": payout.payout_batch_number,
            "doctor_id": payout.doctor_id,
            "doctor_net_payout": payout.doctor_net_payout,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(payout)
}

pub async fn approve_doctor_payout(
    state: &AppState,
    ctx: &RequestContext,
    payout_id: Uuid,
) -> Result<DoctorPayoutView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    let _ = require_idempotency_key(ctx)?;
    let clinic_id = ctx.require_clinic_id()?;
    let user_id = ctx.require_user_id()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let staff_id =
        insurance_policy_repo::resolve_staff_member_id(&mut tx, user_id, clinic_id).await?;
    let payout = vat_payout_repo::approve_payout(&mut tx, clinic_id, payout_id, staff_id).await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PaymentProcessed",
        "High",
        "DoctorPayout",
        Some(payout.id),
        None,
        "Success",
        json!({ "action": "approved", "batch_number": payout.payout_batch_number }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(payout)
}

pub async fn mark_doctor_payout_transferred(
    state: &AppState,
    ctx: &RequestContext,
    payout_id: Uuid,
    req: MarkPayoutTransferredRequest,
) -> Result<DoctorPayoutView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    req.validate()?;
    let _ = require_idempotency_key(ctx)?;
    let clinic_id = ctx.require_clinic_id()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let payout = vat_payout_repo::mark_payout_transferred(
        &mut tx,
        clinic_id,
        payout_id,
        &req.bank_transfer_reference,
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PaymentProcessed",
        "High",
        "DoctorPayout",
        Some(payout.id),
        None,
        "Success",
        json!({
            "action": "transferred",
            "batch_number": payout.payout_batch_number,
            "bank_transfer_reference": payout.bank_transfer_reference,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(payout)
}

pub async fn get_doctor_payout_statement_url(
    state: &AppState,
    ctx: &RequestContext,
    payout_id: Uuid,
) -> Result<PresignedDownloadResponse, DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Doctor,
            ActorRole::BillingSpecialist,
            ActorRole::Admin,
        ],
    )?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let meta = vat_payout_repo::get_payout_statement_meta(&mut tx, clinic_id, payout_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Doctor payout statement not found".to_string()))?;

    if role == ActorRole::Doctor && ctx.doctor_id != Some(meta.doctor_id) {
        let _ = tx.rollback().await;
        return Err(DomainError::RebacForbidden {
            detail: "Cannot download another doctor's payout statement".to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }

    let download_url = state
        .adapters
        .storage
        .presign_get(&meta.statement_storage_key, EXPORT_PRESIGN_TTL_SECS)
        .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIExport",
        "Info",
        "DoctorPayout",
        Some(meta.id),
        None,
        "Success",
        json!({ "batch_number": meta.payout_batch_number, "document": "payout_statement" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(PresignedDownloadResponse {
        download_url,
        expires_at: Utc::now() + Duration::seconds(EXPORT_PRESIGN_TTL_SECS as i64),
        content_type: Some("application/pdf".to_string()),
    })
}

pub async fn list_doctor_own_payouts(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<DoctorOwnPayoutsResponse, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let clinic_id = ctx.require_clinic_id()?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| DomainError::RebacForbidden {
        detail: "Doctor profile required".to_string(),
        break_glass_eligible: false,
        target_patient_id: None,
    })?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let (compensation_model, data) =
        vat_payout_repo::get_doctor_comp_and_payouts(&mut tx, clinic_id, doctor_id).await?;
    let _ = tx.rollback().await;

    let salaried_excluded = compensation_model == "Salaried";
    Ok(DoctorOwnPayoutsResponse {
        compensation_model,
        salaried_excluded,
        data,
    })
}

pub async fn get_doctor_activity_summary(
    state: &AppState,
    ctx: &RequestContext,
    query: DoctorActivityQuery,
) -> Result<DoctorActivitySummary, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let clinic_id = ctx.require_clinic_id()?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| DomainError::RebacForbidden {
        detail: "Doctor profile required".to_string(),
        break_glass_eligible: false,
        target_patient_id: None,
    })?;
    let (month_label, start, next_start) = parse_activity_month(query.month.as_deref())?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let (tz, _) = vat_payout_repo::resolve_clinic_tz_and_currency(&mut tx, clinic_id).await?;
    let summary = vat_payout_repo::get_doctor_activity_summary(
        &mut tx,
        clinic_id,
        &tz,
        doctor_id,
        month_label,
        start,
        next_start,
    )
    .await?;
    let _ = tx.rollback().await;
    Ok(summary)
}
