//! Thin HTTP adapters for Pre-Visit Triage, Nurse Vitals & Quarantined Attachments
//! (`SCR-015`, `SCR-041`, `SCR-042`, `SCR-020`, `SCR-023`).

use crate::{
    error::ApiError,
    middleware::{auth::AuthContext, guards::attach_break_glass_header},
    services::{attachments, triage},
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use clinic_domain::ehr_clinical::{
    attachments::{
        MedicalAttachmentView, PresignAttachmentUploadRequest, PresignAttachmentUploadResponse,
    },
    triage::{NurseTriageUpdateInput, TriageIntakeInput, TriageQuestionnaireView},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/triage/questionnaires",
            get(list_active_triage_questionnaires),
        )
        .route(
            "/appointments/:id/triage",
            get(get_appointment_triage)
                .post(submit_patient_triage)
                .patch(nurse_update_triage_vitals),
        )
        .route(
            "/attachments/presign-upload",
            post(presign_attachment_upload),
        )
        .route(
            "/attachments/:id/confirm-upload",
            post(confirm_attachment_upload),
        )
        .route("/attachments/:id", get(get_attachment_status))
        .route(
            "/attachments/:id/download-url",
            get(get_attachment_download_url),
        )
}

#[derive(Debug, Deserialize)]
struct QuestionnairesQuery {
    department_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
struct ListEnvelope<T> {
    data: Vec<T>,
}

/// GET /triage/questionnaires — Fetch active dynamic pre-visit triage questionnaire schema (SCR-015).
async fn list_active_triage_questionnaires(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<QuestionnairesQuery>,
) -> Result<Json<ListEnvelope<TriageQuestionnaireView>>, ApiError> {
    let data = triage::list_active_questionnaires(&state, &ctx, q.department_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}

/// GET /appointments/{id}/triage — Read TriageIntake with weak ETag & optional Break-Glass header.
async fn get_appointment_triage(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let (intake, etag) = triage::get_appointment_triage(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(intake).into_response();
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, hv);
    }
    attach_break_glass_header(&ctx, &mut resp);
    Ok(resp)
}

/// POST /appointments/{id}/triage — Patient submits pre-visit TriageIntake & self-reported vitals (SCR-015).
async fn submit_patient_triage(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<TriageIntakeInput>,
) -> Result<Response, ApiError> {
    let (intake, etag) = triage::submit_patient_triage(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = (StatusCode::CREATED, Json(intake)).into_response();
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, hv);
    }
    Ok(resp)
}

/// PATCH /appointments/{id}/triage — Nurse verifies/records clinical vitals with If-Match ETag guard (SCR-042).
async fn nurse_update_triage_vitals(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<NurseTriageUpdateInput>,
) -> Result<Response, ApiError> {
    let (intake, etag) = triage::nurse_update_triage_vitals(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(intake).into_response();
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, hv);
    }
    Ok(resp)
}

/// POST /attachments/presign-upload — Mint 5-minute presigned PUT URL into quarantine/ prefix.
async fn presign_attachment_upload(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<PresignAttachmentUploadRequest>,
) -> Result<Json<PresignAttachmentUploadResponse>, ApiError> {
    let resp = attachments::presign_attachment_upload(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

/// POST /attachments/{id}/confirm-upload — Confirm S3 PUT and enqueue ClamAV scan via outbox_events.
async fn confirm_attachment_upload(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<MedicalAttachmentView>), ApiError> {
    let view = attachments::confirm_attachment_upload(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::ACCEPTED, Json(view)))
}

/// GET /attachments/{id} — Inspect MedicalAttachment metadata, ClamAV scan_status & AI ocr_status.
async fn get_attachment_status(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let view = attachments::get_attachment_status(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(view).into_response();
    attach_break_glass_header(&ctx, &mut resp);
    Ok(resp)
}

/// GET /attachments/{id}/download-url — Mint 3-minute presigned GET URL after Clean scan & PHIRead audit.
async fn get_attachment_download_url(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let dl = attachments::get_attachment_download_url(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(dl).into_response();
    attach_break_glass_header(&ctx, &mut resp);
    Ok(resp)
}
