//! Waitlist Queue HTTP Adapters (`SCR-012`, `SCR-047`).

use super::CursorPageEnvelope;
use crate::{error::ApiError, middleware::auth::AuthContext, services::waitlist, state::AppState};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use clinic_domain::scheduling::{
    fsm::WaitlistStatus,
    models::{
        AppointmentCheckoutResponse, CreateWaitlistRequest, OfferWaitlistSlotRequest,
        WaitlistEntryView,
    },
};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub(super) struct WaitlistQuery {
    doctor_id: Option<Uuid>,
    status: Option<WaitlistStatus>,
    cursor: Option<Uuid>,
    limit: Option<i64>,
}

pub(super) async fn list_waitlist_entries(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<WaitlistQuery>,
) -> Result<Response, ApiError> {
    let (data, meta, etag) = waitlist::list_waitlist_entries(
        &state,
        &ctx,
        q.doctor_id,
        q.status,
        q.cursor,
        q.limit.unwrap_or(20),
    )
    .await
    .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(CursorPageEnvelope { data, meta }).into_response();
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, hv);
    }
    Ok(resp)
}

pub(super) async fn join_waitlist(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<CreateWaitlistRequest>,
) -> Result<(StatusCode, Json<WaitlistEntryView>), ApiError> {
    let entry = waitlist::join_waitlist(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(entry)))
}

pub(super) async fn offer_waitlist_slot(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<OfferWaitlistSlotRequest>,
) -> Result<Response, ApiError> {
    let if_match = headers.get(header::IF_MATCH).and_then(|v| v.to_str().ok());
    let (entry, etag) = waitlist::offer_waitlist_slot(&state, &ctx, id, req, if_match)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(entry).into_response();
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, hv);
    }
    Ok(resp)
}

pub(super) async fn book_waitlist_offer(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<AppointmentCheckoutResponse>), ApiError> {
    let resp = waitlist::book_waitlist_offer(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(resp)))
}

pub(super) async fn cancel_waitlist_entry(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<WaitlistEntryView>, ApiError> {
    let entry = waitlist::cancel_waitlist_entry(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(entry))
}
