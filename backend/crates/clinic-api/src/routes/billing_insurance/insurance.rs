//! Thin HTTP adapters for Insurance Policies, Eligibility Queue & CPT/ICD-10 Claims
//! (`SCR-025`, `SCR-051`, `SCR-052`).

use crate::{error::ApiError, middleware::auth::AuthContext, services::insurance, state::AppState};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use clinic_domain::{
    billing_insurance::insurance::{
        AdjudicateClaimRequest, AppealClaimRequest, CreateInsuranceClaimRequest,
        InsuranceClaimListResponse, InsuranceClaimView, InsurancePolicyInput,
        InsurancePolicyListResponse, InsurancePolicyView, ListEligibilityQueueQuery,
        ListInsuranceClaimsQuery, RebillPatientRequest, VerifyEligibilityRequest,
    },
    ehr_clinical::attachments::PresignedDownloadResponse,
};
use serde_json::{json, Value};
use uuid::Uuid;

pub async fn list_patient_insurance_policies(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(patient_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let data = insurance::list_patient_insurance_policies(&state, &ctx, patient_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(json!({ "data": data })))
}

pub async fn create_insurance_policy(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(patient_id): Path<Uuid>,
    Json(req): Json<InsurancePolicyInput>,
) -> Result<(StatusCode, Json<InsurancePolicyView>), ApiError> {
    let created = insurance::create_insurance_policy(&state, &ctx, patient_id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_insurance_policy(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path((patient_id, policy_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<InsurancePolicyInput>,
) -> Result<Json<InsurancePolicyView>, ApiError> {
    let updated = insurance::update_insurance_policy(&state, &ctx, patient_id, policy_id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(updated))
}

pub async fn list_insurance_eligibility_queue(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(query): Query<ListEligibilityQueueQuery>,
) -> Result<Json<InsurancePolicyListResponse>, ApiError> {
    let resp = insurance::list_insurance_eligibility_queue(&state, &ctx, query)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

pub async fn verify_insurance_eligibility(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<VerifyEligibilityRequest>,
) -> Result<Json<InsurancePolicyView>, ApiError> {
    let updated = insurance::verify_insurance_eligibility(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(updated))
}

pub async fn list_insurance_claims(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(query): Query<ListInsuranceClaimsQuery>,
) -> Result<Json<InsuranceClaimListResponse>, ApiError> {
    let resp = insurance::list_insurance_claims(&state, &ctx, query)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

pub async fn submit_insurance_claim(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<CreateInsuranceClaimRequest>,
) -> Result<(StatusCode, Json<InsuranceClaimView>), ApiError> {
    let created = insurance::submit_insurance_claim(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn get_claim_eob_url(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<PresignedDownloadResponse>, ApiError> {
    let resp = insurance::get_claim_eob_url(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

pub async fn adjudicate_insurance_claim(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<AdjudicateClaimRequest>,
) -> Result<Json<InsuranceClaimView>, ApiError> {
    let updated = insurance::adjudicate_insurance_claim(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(updated))
}

pub async fn appeal_denied_claim(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<AppealClaimRequest>,
) -> Result<Json<InsuranceClaimView>, ApiError> {
    let updated = insurance::appeal_denied_claim(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(updated))
}

pub async fn rebill_denied_claim_to_patient(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<RebillPatientRequest>,
) -> Result<Json<InsuranceClaimView>, ApiError> {
    let updated = insurance::rebill_denied_claim_to_patient(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(updated))
}
