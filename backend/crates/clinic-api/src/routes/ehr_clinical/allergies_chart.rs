//! Thin HTTP adapters for Longitudinal Patient Allergies, EHR Chart & Timeline
//! (`SCR-020`, `SCR-026`, `SCR-031`, `SCR-037B`, `SCR-042`).

use crate::{
    error::ApiError,
    middleware::{auth::AuthContext, guards::attach_break_glass_header},
    services::{allergies, ehr_chart},
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, patch},
    Json, Router,
};
use clinic_domain::ehr_clinical::allergies::AllergyInput;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/patients/:patientId/allergies",
            get(list_patient_allergies).post(create_patient_allergy),
        )
        .route(
            "/patients/:patientId/allergies/:allergyId",
            patch(update_patient_allergy).delete(refute_patient_allergy),
        )
        .route(
            "/patients/:patientId/chart",
            get(get_patient_longitudinal_chart),
        )
        .route("/patients/:patientId/timeline", get(get_patient_timeline))
}

#[derive(Debug, Serialize)]
struct ListEnvelope<T> {
    data: Vec<T>,
}

#[derive(Debug, Deserialize)]
struct TimelineQuery {
    item_type: Option<String>,
    cursor: Option<String>,
    limit: Option<i64>,
}

/// GET /patients/{patientId}/allergies — List longitudinal Allergy baseline with weak ETag.
async fn list_patient_allergies(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(patient_id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let (data, etag) = allergies::list_patient_allergies(&state, &ctx, patient_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(ListEnvelope { data }).into_response();
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, hv);
    }
    attach_break_glass_header(&ctx, &mut resp);
    Ok(resp)
}

/// POST /patients/{patientId}/allergies — Record a patient Allergy.
async fn create_patient_allergy(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(patient_id): Path<Uuid>,
    Json(req): Json<AllergyInput>,
) -> Result<Response, ApiError> {
    let (allergy, etag) = allergies::create_patient_allergy(&state, &ctx, patient_id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = (StatusCode::CREATED, Json(allergy)).into_response();
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, hv);
    }
    Ok(resp)
}

/// PATCH /patients/{patientId}/allergies/{allergyId} — Update allergy with optional If-Match guard.
async fn update_patient_allergy(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path((patient_id, allergy_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<AllergyInput>,
) -> Result<Response, ApiError> {
    let (allergy, etag) =
        allergies::update_patient_allergy(&state, &ctx, patient_id, allergy_id, req)
            .await
            .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(allergy).into_response();
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, hv);
    }
    Ok(resp)
}

/// DELETE /patients/{patientId}/allergies/{allergyId} — Soft-refute allergy preserving audit trail.
async fn refute_patient_allergy(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path((patient_id, allergy_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    allergies::refute_patient_allergy(&state, &ctx, patient_id, allergy_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(StatusCode::NO_CONTENT)
}

/// GET /patients/{patientId}/chart — Unified Longitudinal Patient Chart (normal ReBAC or Break-Glass).
async fn get_patient_longitudinal_chart(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(patient_id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let chart = ehr_chart::get_patient_longitudinal_chart(&state, &ctx, patient_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(chart).into_response();
    attach_break_glass_header(&ctx, &mut resp);
    Ok(resp)
}

/// GET /patients/{patientId}/timeline — Chronological keyset-paginated patient EHR timeline.
async fn get_patient_timeline(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(patient_id): Path<Uuid>,
    Query(q): Query<TimelineQuery>,
) -> Result<Response, ApiError> {
    let timeline = ehr_chart::get_patient_timeline(
        &state,
        &ctx,
        patient_id,
        q.item_type.as_deref(),
        q.cursor.as_deref(),
        q.limit.unwrap_or(20),
    )
    .await
    .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(timeline).into_response();
    attach_break_glass_header(&ctx, &mut resp);
    Ok(resp)
}
