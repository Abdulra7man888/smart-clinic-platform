//! Schedule Templates, Overrides, Physical Rooms, Room Board & Master Calendar HTTP Adapters
//! (`SCR-029`, `SCR-044`, `SCR-046`).

use super::ListEnvelope;
use crate::{error::ApiError, middleware::auth::AuthContext, services::schedules, state::AppState};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use clinic_domain::identity_tenancy::org_models::RoomView;
use clinic_domain::scheduling::models::{
    MasterCalendarResponse, ScheduleOverrideInput, ScheduleOverrideView, ScheduleTemplateInput,
    ScheduleTemplateView, UpdateRoomStatusRequest,
};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub(super) struct OverridesQuery {
    date_from: Option<NaiveDate>,
    date_to: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub(super) struct BranchRequiredQuery {
    branch_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub(super) struct CalendarQuery {
    branch_id: Uuid,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
    doctor_id: Option<Uuid>,
}

pub(super) async fn list_doctor_schedule_templates_for_staff(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(doctor_id): Path<String>,
) -> Result<Json<ListEnvelope<ScheduleTemplateView>>, ApiError> {
    let data = schedules::list_schedule_templates(&state, &ctx, &doctor_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}

pub(super) async fn create_schedule_template(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(doctor_id): Path<String>,
    Json(req): Json<ScheduleTemplateInput>,
) -> Result<(StatusCode, Json<ScheduleTemplateView>), ApiError> {
    let tmpl = schedules::create_schedule_template(&state, &ctx, &doctor_id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(tmpl)))
}

pub(super) async fn update_schedule_template(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path((doctor_id, id)): Path<(String, Uuid)>,
    Json(req): Json<ScheduleTemplateInput>,
) -> Result<Json<ScheduleTemplateView>, ApiError> {
    let tmpl = schedules::update_schedule_template(&state, &ctx, &doctor_id, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(tmpl))
}

pub(super) async fn delete_schedule_template(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path((doctor_id, id)): Path<(String, Uuid)>,
) -> Result<StatusCode, ApiError> {
    schedules::delete_schedule_template(&state, &ctx, &doctor_id, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn list_schedule_overrides(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<OverridesQuery>,
) -> Result<Json<ListEnvelope<ScheduleOverrideView>>, ApiError> {
    let data = schedules::list_schedule_overrides(&state, &ctx, q.date_from, q.date_to)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}

pub(super) async fn create_schedule_override(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<ScheduleOverrideInput>,
) -> Result<(StatusCode, Json<ScheduleOverrideView>), ApiError> {
    let ov = schedules::create_schedule_override(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(ov)))
}

pub(super) async fn delete_schedule_override(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    schedules::delete_schedule_override(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn list_rooms(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<BranchRequiredQuery>,
) -> Result<Json<ListEnvelope<RoomView>>, ApiError> {
    let data = schedules::list_rooms(&state, &ctx, q.branch_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}

pub(super) async fn update_room_status(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(room_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<UpdateRoomStatusRequest>,
) -> Result<Response, ApiError> {
    let if_match = headers.get(header::IF_MATCH).and_then(|v| v.to_str().ok());
    let (room, etag) =
        schedules::update_room_status(&state, &ctx, room_id, req.operational_status, if_match)
            .await
            .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(room).into_response();
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, hv);
    }
    Ok(resp)
}

pub(super) async fn get_room_board(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<BranchRequiredQuery>,
) -> Result<Response, ApiError> {
    let (board, etag) = schedules::get_room_board(&state, &ctx, q.branch_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(board).into_response();
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, hv);
    }
    Ok(resp)
}

pub(super) async fn get_master_calendar(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<CalendarQuery>,
) -> Result<Json<MasterCalendarResponse>, ApiError> {
    let cal = schedules::get_master_calendar(
        &state,
        &ctx,
        q.branch_id,
        q.start_at,
        q.end_at,
        q.doctor_id,
    )
    .await
    .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(cal))
}
