//! Thin HTTP adapters for Encounters, Immutable Signed Clinical Notes,
//! Append-Only Note Amendments, Diagnoses & Encounter Finalization (`SCR-031`, `SCR-032`).

use crate::{
    error::ApiError,
    middleware::{auth::AuthContext, guards::attach_break_glass_header},
    services::encounters_notes,
    state::AppState,
};
use axum::{
    extract::{Path, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
    Json, Router,
};
use clinic_domain::ehr_clinical::{
    chart::{DiagnosisView, EncounterDetailView, NoteAmendmentView},
    notes_encounters::{
        ClinicalNoteInput, DiagnosisInput, FinalizeEncounterInput, NoteAmendmentInput,
    },
};
use serde::Serialize;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/encounters/:id", get(get_encounter))
        .route(
            "/encounters/:id/clinical-notes",
            post(create_clinical_note_draft),
        )
        .route("/clinical-notes/:id", patch(update_clinical_note_draft))
        .route("/clinical-notes/:id/sign", post(sign_clinical_note))
        .route(
            "/clinical-notes/:id/amendments",
            get(list_note_amendments).post(append_note_amendment),
        )
        .route("/encounters/:id/diagnoses", post(add_encounter_diagnosis))
        .route("/encounters/:id/finalize", post(finalize_encounter))
}

#[derive(Debug, Serialize)]
struct ListEnvelope<T> {
    data: Vec<T>,
}

async fn get_encounter(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let detail = encounters_notes::get_encounter(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(detail).into_response();
    attach_break_glass_header(&ctx, &mut resp);
    Ok(resp)
}

async fn create_clinical_note_draft(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ClinicalNoteInput>,
) -> Result<Response, ApiError> {
    let (note, etag) = encounters_notes::create_clinical_note_draft(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = (StatusCode::CREATED, Json(note)).into_response();
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, hv);
    }
    Ok(resp)
}

async fn update_clinical_note_draft(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ClinicalNoteInput>,
) -> Result<Response, ApiError> {
    let (note, etag) = encounters_notes::update_clinical_note_draft(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(note).into_response();
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, hv);
    }
    Ok(resp)
}

async fn sign_clinical_note(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let (note, etag) = encounters_notes::sign_clinical_note(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(note).into_response();
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, hv);
    }
    Ok(resp)
}

async fn list_note_amendments(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let data = encounters_notes::list_note_amendments(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(ListEnvelope { data }).into_response();
    attach_break_glass_header(&ctx, &mut resp);
    Ok(resp)
}

async fn append_note_amendment(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<NoteAmendmentInput>,
) -> Result<(StatusCode, Json<NoteAmendmentView>), ApiError> {
    let amendment = encounters_notes::append_note_amendment(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(amendment)))
}

async fn add_encounter_diagnosis(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<DiagnosisInput>,
) -> Result<(StatusCode, Json<DiagnosisView>), ApiError> {
    let diagnosis = encounters_notes::add_encounter_diagnosis(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(diagnosis)))
}

async fn finalize_encounter(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    body: Option<Json<FinalizeEncounterInput>>,
) -> Result<Json<EncounterDetailView>, ApiError> {
    let input = body.map(|Json(v)| v).unwrap_or_default();
    let detail = encounters_notes::finalize_encounter(&state, &ctx, id, input)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(detail))
}
