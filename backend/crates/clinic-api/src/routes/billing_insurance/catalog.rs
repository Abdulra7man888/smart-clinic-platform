//! Thin HTTP adapters for Service Pricings, Promo Codes, Subscription Plans,
//! Patient Subscriptions & Saved Payment Methods (`SCR-013`, `025`, `054`).

use crate::{
    error::ApiError,
    middleware::auth::{AuthContext, PublicContext},
    services::{billing_catalog, billing_subscriptions},
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use clinic_domain::billing_insurance::catalog::{
    CreateSavedPaymentMethodRequest, EnrollSubscriptionRequest, EnrollSubscriptionResponse,
    PatientSubscriptionView, PromoCodeInput, PromoCodeView, SavedPaymentMethodView,
    ServicePricingInput, ServicePricingView, SubscriptionPlanInput, SubscriptionPlanView,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct PublicPlansQuery {
    pub clinic_id: Option<Uuid>,
}

pub async fn list_service_pricings(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<Value>, ApiError> {
    let data = billing_catalog::list_service_pricings(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(json!({ "data": data })))
}

pub async fn create_service_pricing(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<ServicePricingInput>,
) -> Result<(StatusCode, Json<ServicePricingView>), ApiError> {
    let created = billing_catalog::create_service_pricing(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_service_pricing(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ServicePricingInput>,
) -> Result<Json<ServicePricingView>, ApiError> {
    let updated = billing_catalog::update_service_pricing(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(updated))
}

pub async fn delete_service_pricing(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    billing_catalog::delete_service_pricing(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_promo_codes(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<Value>, ApiError> {
    let data = billing_catalog::list_promo_codes(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(json!({ "data": data })))
}

pub async fn create_promo_code(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<PromoCodeInput>,
) -> Result<(StatusCode, Json<PromoCodeView>), ApiError> {
    let created = billing_catalog::create_promo_code(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_promo_code(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<PromoCodeInput>,
) -> Result<Json<PromoCodeView>, ApiError> {
    let updated = billing_catalog::update_promo_code(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(updated))
}

pub async fn delete_promo_code(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    billing_catalog::delete_promo_code(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_clinic_subscription_plans(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<Value>, ApiError> {
    let data = billing_catalog::list_clinic_subscription_plans(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(json!({ "data": data })))
}

pub async fn list_public_subscription_plans(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Query(query): Query<PublicPlansQuery>,
) -> Result<Json<Value>, ApiError> {
    let data = billing_catalog::list_public_subscription_plans(&state, query.clinic_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(json!({ "data": data })))
}

pub async fn create_subscription_plan(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<SubscriptionPlanInput>,
) -> Result<(StatusCode, Json<SubscriptionPlanView>), ApiError> {
    let created = billing_catalog::create_subscription_plan(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_subscription_plan(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<SubscriptionPlanInput>,
) -> Result<Json<SubscriptionPlanView>, ApiError> {
    let updated = billing_catalog::update_subscription_plan(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(updated))
}

pub async fn list_patient_subscriptions(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(patient_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let data = billing_subscriptions::list_patient_subscriptions(&state, &ctx, patient_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(json!({ "data": data })))
}

pub async fn enroll_patient_subscription(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(patient_id): Path<Uuid>,
    Json(req): Json<EnrollSubscriptionRequest>,
) -> Result<(StatusCode, Json<EnrollSubscriptionResponse>), ApiError> {
    let resp = billing_subscriptions::enroll_patient_subscription(&state, &ctx, patient_id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(resp)))
}

pub async fn cancel_patient_subscription(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<PatientSubscriptionView>, ApiError> {
    let sub = billing_subscriptions::cancel_patient_subscription(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(sub))
}

pub async fn list_saved_payment_methods(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<Value>, ApiError> {
    let data = billing_subscriptions::list_saved_payment_methods(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(json!({ "data": data })))
}

pub async fn add_saved_payment_method(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<CreateSavedPaymentMethodRequest>,
) -> Result<(StatusCode, Json<SavedPaymentMethodView>), ApiError> {
    let created = billing_subscriptions::add_saved_payment_method(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn delete_saved_payment_method(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    billing_subscriptions::delete_saved_payment_method(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(StatusCode::NO_CONTENT)
}
