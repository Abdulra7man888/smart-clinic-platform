//! Thin HTTP adapters for Care Plans, Nurse/Patient Care Plan Tasks,
//! and Specialist Referrals (`SCR-021`, `SCR-036`, `SCR-043`).

use crate::{
    error::ApiError,
    middleware::{auth::AuthContext, guards::attach_break_glass_header},
    services::care_plans_referrals,
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, patch, post},
    Json, Router,
};
use clinic_domain::{
    ehr_clinical::{
        care_plans_referrals::{CarePlanInput, CarePlanTaskUpdateInput, ReferralInput},
        chart::{CarePlanTaskView, CarePlanView, ReferralView},
    },
    shared::pagination::CursorPageMeta,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/encounters/:id/care-plan",
            post(create_care_plan).patch(update_care_plan),
        )
        .route(
            "/patients/:patientId/care-plans",
            get(list_patient_care_plans),
        )
        .route("/care-plan-tasks", get(list_nurse_care_plan_tasks))
        .route("/care-plan-tasks/:taskId", patch(update_care_plan_task))
        .route("/encounters/:id/referrals", post(create_referral))
}

#[derive(Debug, Serialize)]
struct ListEnvelope<T> {
    data: Vec<T>,
}

#[derive(Debug, Serialize)]
struct CursorPageEnvelope<T> {
    data: Vec<T>,
    meta: CursorPageMeta,
}

#[derive(Debug, Deserialize)]
struct CarePlanTasksQuery {
    status: Option<String>,
    cursor: Option<Uuid>,
    limit: Option<i64>,
}

async fn create_care_plan(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<CarePlanInput>,
) -> Result<(StatusCode, Json<CarePlanView>), ApiError> {
    let plan = care_plans_referrals::create_care_plan(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(plan)))
}

async fn update_care_plan(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<CarePlanInput>,
) -> Result<Json<CarePlanView>, ApiError> {
    let plan = care_plans_referrals::update_care_plan(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(plan))
}

async fn list_patient_care_plans(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(patient_id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let data = care_plans_referrals::list_patient_care_plans(&state, &ctx, patient_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(ListEnvelope { data }).into_response();
    attach_break_glass_header(&ctx, &mut resp);
    Ok(resp)
}

async fn list_nurse_care_plan_tasks(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<CarePlanTasksQuery>,
) -> Result<Json<CursorPageEnvelope<CarePlanTaskView>>, ApiError> {
    let (data, meta) = care_plans_referrals::list_nurse_care_plan_tasks(
        &state,
        &ctx,
        q.status.as_deref(),
        q.cursor,
        q.limit.unwrap_or(50),
    )
    .await
    .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(CursorPageEnvelope { data, meta }))
}

async fn update_care_plan_task(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(task_id): Path<Uuid>,
    Json(req): Json<CarePlanTaskUpdateInput>,
) -> Result<Json<CarePlanTaskView>, ApiError> {
    let task = care_plans_referrals::update_care_plan_task(&state, &ctx, task_id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(task))
}

async fn create_referral(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ReferralInput>,
) -> Result<(StatusCode, Json<ReferralView>), ApiError> {
    let referral = care_plans_referrals::create_referral(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(referral)))
}
