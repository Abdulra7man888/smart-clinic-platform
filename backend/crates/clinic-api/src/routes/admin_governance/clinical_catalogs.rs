//! Thin HTTP adapters for Admin Clinical Catalogs (`SCR-059`):
//! Formulary Drugs, Clinical Note Templates, and Triage Questionnaires.

use crate::{
    error::ApiError, middleware::auth::AuthContext, services::clinical_catalogs, state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, patch},
    Json, Router,
};
use clinic_domain::{
    ehr_clinical::{
        catalogs::{ClinicalNoteTemplateInput, ClinicalNoteTemplateView, TriageQuestionnaireInput},
        triage::TriageQuestionnaireView,
    },
    prescriptions_labs::formulary::{FormularyDrugInput, FormularyDrugView},
    shared::pagination::CursorPageMeta,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/admin/formulary-drugs",
            get(list_admin_formulary_drugs).post(create_formulary_drug),
        )
        .route("/admin/formulary-drugs/:id", patch(update_formulary_drug))
        .route(
            "/admin/clinical-note-templates",
            get(list_clinical_note_templates).post(create_clinical_note_template),
        )
        .route(
            "/admin/clinical-note-templates/:id",
            patch(update_clinical_note_template).delete(delete_clinical_note_template),
        )
        .route(
            "/admin/triage-questionnaires",
            get(list_admin_triage_questionnaires).post(create_triage_questionnaire),
        )
        .route(
            "/admin/triage-questionnaires/:id",
            patch(update_triage_questionnaire).delete(delete_triage_questionnaire),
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
struct CursorQuery {
    cursor: Option<Uuid>,
    limit: Option<i64>,
}

async fn list_admin_formulary_drugs(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<CursorQuery>,
) -> Result<Json<CursorPageEnvelope<FormularyDrugView>>, ApiError> {
    let (data, meta) = clinical_catalogs::list_admin_formulary_drugs(
        &state,
        &ctx,
        q.cursor,
        q.limit.unwrap_or(50),
    )
    .await
    .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(CursorPageEnvelope { data, meta }))
}

async fn create_formulary_drug(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<FormularyDrugInput>,
) -> Result<(StatusCode, Json<FormularyDrugView>), ApiError> {
    let drug = clinical_catalogs::create_formulary_drug(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(drug)))
}

async fn update_formulary_drug(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<FormularyDrugInput>,
) -> Result<Json<FormularyDrugView>, ApiError> {
    let drug = clinical_catalogs::update_formulary_drug(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(drug))
}

async fn list_clinical_note_templates(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<ListEnvelope<ClinicalNoteTemplateView>>, ApiError> {
    let data = clinical_catalogs::list_clinical_note_templates(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}

async fn create_clinical_note_template(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<ClinicalNoteTemplateInput>,
) -> Result<(StatusCode, Json<ClinicalNoteTemplateView>), ApiError> {
    let tmpl = clinical_catalogs::create_clinical_note_template(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(tmpl)))
}

async fn update_clinical_note_template(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ClinicalNoteTemplateInput>,
) -> Result<Json<ClinicalNoteTemplateView>, ApiError> {
    let tmpl = clinical_catalogs::update_clinical_note_template(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(tmpl))
}

async fn delete_clinical_note_template(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    clinical_catalogs::delete_clinical_note_template(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_admin_triage_questionnaires(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<ListEnvelope<TriageQuestionnaireView>>, ApiError> {
    let data = clinical_catalogs::list_admin_triage_questionnaires(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}

async fn create_triage_questionnaire(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<TriageQuestionnaireInput>,
) -> Result<(StatusCode, Json<TriageQuestionnaireView>), ApiError> {
    let q = clinical_catalogs::create_triage_questionnaire(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(q)))
}

async fn update_triage_questionnaire(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<TriageQuestionnaireInput>,
) -> Result<Json<TriageQuestionnaireView>, ApiError> {
    let q = clinical_catalogs::update_triage_questionnaire(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(q))
}

async fn delete_triage_questionnaire(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    clinical_catalogs::delete_triage_questionnaire(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(StatusCode::NO_CONTENT)
}
