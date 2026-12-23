//! Thin HTTP adapters for Lab & Imaging Orders, Structured Biomarker Results,
//! Priority Abnormal Review Queue & External Lab PDF OCR Registration (`SCR-023`, `SCR-034`).

use crate::{
    error::ApiError,
    middleware::{auth::AuthContext, guards::attach_break_glass_header},
    services::{labs, labs_results},
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use clinic_domain::{
    ehr_clinical::{attachments::MedicalAttachmentView, chart::LabOrderView},
    prescriptions_labs::labs::{
        CancelLabOrderInput, IngestLabResultsInput, IngestLabResultsResponse, LabOrderInput,
        LabResultView, RegisterExternalLabUploadInput, ReviewLabOrderInput, SampleCollectedInput,
    },
    shared::pagination::CursorPageMeta,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/encounters/:id/lab-orders",
            get(list_encounter_lab_orders).post(create_lab_order),
        )
        .route("/lab-orders", get(list_doctor_lab_orders))
        .route("/lab-orders/:id/cancel", post(cancel_lab_order))
        .route(
            "/lab-orders/:id/results",
            get(list_lab_order_results).post(ingest_lab_order_results),
        )
        .route("/lab-orders/:id/review", post(mark_lab_order_reviewed))
        .route(
            "/lab-orders/:id/sample-collected",
            post(mark_lab_order_sample_collected),
        )
        .route(
            "/patients/:patientId/external-lab-uploads",
            post(register_external_lab_upload),
        )
        .route(
            "/patients/:patientId/lab-orders",
            get(list_patient_lab_orders),
        )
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
struct DoctorLabQueueQuery {
    status: Option<String>,
    abnormal_only: Option<bool>,
    cursor: Option<Uuid>,
    limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct CursorQuery {
    cursor: Option<Uuid>,
    limit: Option<i64>,
}

async fn list_encounter_lab_orders(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ListEnvelope<LabOrderView>>, ApiError> {
    let data = labs::list_encounter_lab_orders(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}

async fn create_lab_order(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<LabOrderInput>,
) -> Result<(StatusCode, Json<LabOrderView>), ApiError> {
    let order = labs::create_lab_order(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(order)))
}

async fn list_doctor_lab_orders(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<DoctorLabQueueQuery>,
) -> Result<Json<CursorPageEnvelope<LabOrderView>>, ApiError> {
    let (data, meta) = labs::list_doctor_lab_orders(
        &state,
        &ctx,
        q.status.as_deref(),
        q.abnormal_only.unwrap_or(false),
        q.cursor,
        q.limit.unwrap_or(20),
    )
    .await
    .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(CursorPageEnvelope { data, meta }))
}

async fn cancel_lab_order(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<CancelLabOrderInput>,
) -> Result<Json<LabOrderView>, ApiError> {
    let order = labs::cancel_lab_order(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(order))
}

async fn list_lab_order_results(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let data: Vec<LabResultView> = labs_results::list_lab_order_results(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(ListEnvelope { data }).into_response();
    attach_break_glass_header(&ctx, &mut resp);
    Ok(resp)
}

async fn ingest_lab_order_results(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<IngestLabResultsInput>,
) -> Result<(StatusCode, Json<IngestLabResultsResponse>), ApiError> {
    let res = labs_results::ingest_lab_order_results(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(res)))
}

async fn mark_lab_order_reviewed(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    body: Option<Json<ReviewLabOrderInput>>,
) -> Result<Json<LabOrderView>, ApiError> {
    let input = body.map(|Json(v)| v).unwrap_or_default();
    let order = labs::mark_lab_order_reviewed(&state, &ctx, id, input)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(order))
}

async fn mark_lab_order_sample_collected(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    body: Option<Json<SampleCollectedInput>>,
) -> Result<Json<LabOrderView>, ApiError> {
    let input = body.map(|Json(v)| v).unwrap_or_default();
    let order = labs::mark_sample_collected(&state, &ctx, id, input)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(order))
}

async fn register_external_lab_upload(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(patient_id): Path<Uuid>,
    Json(req): Json<RegisterExternalLabUploadInput>,
) -> Result<(StatusCode, Json<MedicalAttachmentView>), ApiError> {
    let att = labs_results::register_external_lab_upload(&state, &ctx, patient_id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::ACCEPTED, Json(att)))
}

async fn list_patient_lab_orders(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(patient_id): Path<Uuid>,
    Query(q): Query<CursorQuery>,
) -> Result<Response, ApiError> {
    let (data, meta) =
        labs::list_patient_lab_orders(&state, &ctx, patient_id, q.cursor, q.limit.unwrap_or(20))
            .await
            .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(CursorPageEnvelope { data, meta }).into_response();
    attach_break_glass_header(&ctx, &mut resp);
    Ok(resp)
}
