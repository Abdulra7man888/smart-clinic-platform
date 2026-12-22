//! Appointments Booking & Lifecycle HTTP Adapters (`SCR-013`, `SCR-014`, `SCR-044`, `SCR-045`, `SCR-046`).

use super::CursorPageEnvelope;
use crate::{
    error::ApiError,
    middleware::auth::AuthContext,
    services::{admission, appointments, booking},
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use clinic_domain::consultations_media::waiting_room::AdmissionResponseView;
use clinic_domain::scheduling::{
    fsm::AppointmentStatus,
    models::{
        AppointmentCancellationResult, AppointmentCheckoutRequest, AppointmentCheckoutResponse,
        AppointmentView, AssignRoomRequest, AssistedBookingRequest, CancelAppointmentRequest,
        CheckInRequest, FollowUpBookingRequest, MarkNoShowRequest, RescheduleAppointmentRequest,
        WaitingRoomEntryView,
    },
};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub(super) struct AppointmentsQuery {
    status: Option<AppointmentStatus>,
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
    cursor: Option<Uuid>,
    limit: Option<i64>,
}

pub(super) async fn list_appointments(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<AppointmentsQuery>,
) -> Result<Json<CursorPageEnvelope<AppointmentView>>, ApiError> {
    let (data, meta) = appointments::list_appointments(
        &state,
        &ctx,
        q.status,
        q.from,
        q.to,
        q.cursor,
        q.limit.unwrap_or(20),
    )
    .await
    .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(CursorPageEnvelope { data, meta }))
}

pub(super) async fn get_appointment(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<AppointmentView>, ApiError> {
    let appt = appointments::get_appointment(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(appt))
}

pub(super) async fn checkout_appointment(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<AppointmentCheckoutRequest>,
) -> Result<(StatusCode, Json<AppointmentCheckoutResponse>), ApiError> {
    let resp = booking::checkout_appointment(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(resp)))
}

pub(super) async fn assisted_book_appointment(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<AssistedBookingRequest>,
) -> Result<(StatusCode, Json<AppointmentCheckoutResponse>), ApiError> {
    let resp = booking::assisted_book_appointment(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(resp)))
}

pub(super) async fn create_follow_up_appointment(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<FollowUpBookingRequest>,
) -> Result<(StatusCode, Json<AppointmentView>), ApiError> {
    let appt = booking::create_follow_up_appointment(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(appt)))
}

pub(super) async fn reschedule_appointment(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<RescheduleAppointmentRequest>,
) -> Result<Json<AppointmentView>, ApiError> {
    let appt = appointments::reschedule_appointment(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(appt))
}

pub(super) async fn cancel_appointment(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<CancelAppointmentRequest>,
) -> Result<Json<AppointmentCancellationResult>, ApiError> {
    let res = appointments::cancel_appointment(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(res))
}

pub(super) async fn check_in_appointment(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    req: Option<Json<CheckInRequest>>,
) -> Result<Json<WaitingRoomEntryView>, ApiError> {
    let entry =
        appointments::check_in_appointment(&state, &ctx, id, req.map(|j| j.0).unwrap_or_default())
            .await
            .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(entry))
}

/// POST /appointments/{id}/admit — Doctor atomically admits CheckedIn patient (SCR-030).
pub(super) async fn admit_appointment(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<AdmissionResponseView>, ApiError> {
    let resp = admission::admit_appointment(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

pub(super) async fn mark_appointment_no_show(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    req: Option<Json<MarkNoShowRequest>>,
) -> Result<Json<AppointmentView>, ApiError> {
    let appt = appointments::mark_appointment_no_show(
        &state,
        &ctx,
        id,
        req.map(|j| j.0).unwrap_or_default(),
    )
    .await
    .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(appt))
}

pub(super) async fn assign_appointment_room(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<AssignRoomRequest>,
) -> Result<Json<AppointmentView>, ApiError> {
    let appt = appointments::assign_appointment_room(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(appt))
}

pub(super) async fn checkout_appointment_room(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<AppointmentView>, ApiError> {
    let appt = appointments::checkout_appointment_room(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(appt))
}
