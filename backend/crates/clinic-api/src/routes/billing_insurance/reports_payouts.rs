//! Thin HTTP adapters for ZATCA VAT Reports & Hybrid Consultant Doctor Payouts
//! (`SCR-039`, `SCR-053`).

use crate::{
    error::ApiError, middleware::auth::AuthContext, services::vat_payouts, state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use clinic_domain::{
    billing_insurance::reports_payouts::{
        DoctorActivityQuery, DoctorActivitySummary, DoctorOwnPayoutsResponse,
        DoctorPayoutListResponse, DoctorPayoutView, GenerateDoctorPayoutRequest,
        ListDoctorPayoutsQuery, MarkPayoutTransferredRequest, VatExportQuery, VatLedgerQuery,
        VatLedgerReport,
    },
    ehr_clinical::attachments::PresignedDownloadResponse,
};
use uuid::Uuid;

pub async fn get_vat_ledger_report(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(query): Query<VatLedgerQuery>,
) -> Result<Json<VatLedgerReport>, ApiError> {
    let report = vat_payouts::get_vat_ledger_report(&state, &ctx, query)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(report))
}

pub async fn export_vat_ledger(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(query): Query<VatExportQuery>,
) -> Result<Json<PresignedDownloadResponse>, ApiError> {
    let resp = vat_payouts::export_vat_ledger(&state, &ctx, query)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

pub async fn list_clinic_doctor_payouts(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(query): Query<ListDoctorPayoutsQuery>,
) -> Result<Json<DoctorPayoutListResponse>, ApiError> {
    let resp = vat_payouts::list_clinic_doctor_payouts(&state, &ctx, query)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

pub async fn generate_doctor_payout_batch(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<GenerateDoctorPayoutRequest>,
) -> Result<(StatusCode, Json<DoctorPayoutView>), ApiError> {
    let created = vat_payouts::generate_doctor_payout_batch(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn approve_doctor_payout(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<DoctorPayoutView>, ApiError> {
    let updated = vat_payouts::approve_doctor_payout(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(updated))
}

pub async fn mark_doctor_payout_transferred(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<MarkPayoutTransferredRequest>,
) -> Result<Json<DoctorPayoutView>, ApiError> {
    let updated = vat_payouts::mark_doctor_payout_transferred(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(updated))
}

pub async fn get_doctor_payout_statement_url(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<PresignedDownloadResponse>, ApiError> {
    let resp = vat_payouts::get_doctor_payout_statement_url(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

pub async fn list_doctor_own_payouts(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<DoctorOwnPayoutsResponse>, ApiError> {
    let resp = vat_payouts::list_doctor_own_payouts(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

pub async fn get_doctor_activity_summary(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(query): Query<DoctorActivityQuery>,
) -> Result<Json<DoctorActivitySummary>, ApiError> {
    let summary = vat_payouts::get_doctor_activity_summary(&state, &ctx, query)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(summary))
}
