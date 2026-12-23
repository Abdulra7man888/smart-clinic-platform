//! Thin HTTP adapters for Formulary Autocomplete, Real-Time CDS, E-Prescriptions,
//! Digital Signing, Revocation, Pharmacy Selection, Dispensing & PDF URLs (`SCR-022`, `SCR-033`).

use crate::{
    error::ApiError,
    middleware::{auth::AuthContext, guards::attach_break_glass_header},
    services::{clinical_catalogs, prescriptions, prescriptions_fulfillment},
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
    ehr_clinical::chart::{PrescriptionItemView, PrescriptionView},
    prescriptions_labs::{
        cds::{CdsCheckRequest, CdsCheckResponse},
        formulary::FormularyDrugView,
        prescriptions::{
            CreateDraftPrescriptionInput, DispensePrescriptionInput, PrescriptionItemInput,
            RevokePrescriptionInput, RevokePrescriptionResponse, SelectPharmacyInput,
            SignPrescriptionInput,
        },
    },
    shared::pagination::CursorPageMeta,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/formulary/drugs", get(search_formulary_drugs))
        .route("/prescriptions/cds-check", post(run_prescription_cds_check))
        .route(
            "/encounters/:id/prescriptions",
            post(create_draft_prescription),
        )
        .route("/prescriptions/:id/items", post(add_prescription_item))
        .route("/prescriptions/:id/sign", post(sign_prescription))
        .route("/prescriptions/:id/revoke", post(revoke_prescription))
        .route(
            "/prescriptions/:id/pharmacy",
            patch(select_prescription_pharmacy),
        )
        .route(
            "/prescriptions/:id/dispense",
            post(mark_prescription_dispensed),
        )
        .route(
            "/patients/:patientId/prescriptions",
            get(list_patient_prescriptions),
        )
        .route("/prescriptions/:id/pdf-url", get(get_prescription_pdf_url))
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
struct FormularySearchQuery {
    q: String,
    limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct CursorQuery {
    cursor: Option<Uuid>,
    limit: Option<i64>,
}

async fn search_formulary_drugs(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<FormularySearchQuery>,
) -> Result<Json<ListEnvelope<FormularyDrugView>>, ApiError> {
    let data = clinical_catalogs::search_formulary_drugs(&state, &ctx, &q.q, q.limit.unwrap_or(20))
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}

async fn run_prescription_cds_check(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<CdsCheckRequest>,
) -> Result<Json<CdsCheckResponse>, ApiError> {
    let res = prescriptions::run_cds_check(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(res))
}

async fn create_draft_prescription(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    body: Option<Json<CreateDraftPrescriptionInput>>,
) -> Result<(StatusCode, Json<PrescriptionView>), ApiError> {
    let input = body.map(|Json(v)| v).unwrap_or_default();
    let rx = prescriptions::create_draft_prescription(&state, &ctx, id, input)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(rx)))
}

async fn add_prescription_item(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<PrescriptionItemInput>,
) -> Result<(StatusCode, Json<PrescriptionItemView>), ApiError> {
    let item = prescriptions::add_prescription_item(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(item)))
}

async fn sign_prescription(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    body: Option<Json<SignPrescriptionInput>>,
) -> Result<Json<PrescriptionView>, ApiError> {
    let input = body.map(|Json(v)| v).unwrap_or_default();
    let rx = prescriptions::sign_prescription(&state, &ctx, id, input)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(rx))
}

async fn revoke_prescription(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<RevokePrescriptionInput>,
) -> Result<Json<RevokePrescriptionResponse>, ApiError> {
    let res = prescriptions::revoke_prescription(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(res))
}

async fn select_prescription_pharmacy(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<SelectPharmacyInput>,
) -> Result<Json<PrescriptionView>, ApiError> {
    let rx = prescriptions_fulfillment::select_prescription_pharmacy(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(rx))
}

async fn mark_prescription_dispensed(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<DispensePrescriptionInput>,
) -> Result<Json<PrescriptionView>, ApiError> {
    let rx = prescriptions_fulfillment::mark_prescription_dispensed(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(rx))
}

async fn list_patient_prescriptions(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(patient_id): Path<Uuid>,
    Query(q): Query<CursorQuery>,
) -> Result<Response, ApiError> {
    let (data, meta) = prescriptions_fulfillment::list_patient_prescriptions(
        &state,
        &ctx,
        patient_id,
        q.cursor,
        q.limit.unwrap_or(20),
    )
    .await
    .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(CursorPageEnvelope { data, meta }).into_response();
    attach_break_glass_header(&ctx, &mut resp);
    Ok(resp)
}

async fn get_prescription_pdf_url(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let dl = prescriptions_fulfillment::get_prescription_pdf_url(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(dl).into_response();
    attach_break_glass_header(&ctx, &mut resp);
    Ok(resp)
}
