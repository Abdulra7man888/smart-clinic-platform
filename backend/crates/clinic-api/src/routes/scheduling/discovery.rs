//! Public & Authenticated Discovery HTTP Adapters (`SCR-011`, `SCR-012`).

use super::{CursorPageEnvelope, ListEnvelope};
use crate::{
    error::ApiError, middleware::auth::PublicContext, services::discovery, state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::NaiveDate;
use clinic_domain::identity_tenancy::{
    doctor_staff_models::DoctorDetailView,
    org_models::{BranchView, DepartmentView},
};
use clinic_domain::scheduling::{
    fsm::VisitType,
    models::{AvailableSlotsResponse, DoctorDiscoveryCardView, DoctorDiscoveryFilter, ReviewView},
};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub(super) struct BranchesQuery {
    clinic_id: Option<Uuid>,
    city: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct DepartmentsQuery {
    branch_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub(super) struct DoctorSearchQuery {
    q: Option<String>,
    department_id: Option<Uuid>,
    branch_id: Option<Uuid>,
    language: Option<String>,
    visit_type: Option<VisitType>,
    max_fee: Option<f64>,
    cursor: Option<Uuid>,
    limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub(super) struct SlotsQuery {
    branch_id: Uuid,
    visit_type: VisitType,
    date_from: NaiveDate,
    date_to: NaiveDate,
}

#[derive(Debug, Deserialize)]
pub(super) struct CursorQuery {
    cursor: Option<Uuid>,
    limit: Option<i64>,
}

pub(super) async fn list_discovery_branches(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Query(q): Query<BranchesQuery>,
) -> Result<Json<ListEnvelope<BranchView>>, ApiError> {
    let data = discovery::list_branches(&state, q.clinic_id, q.city.as_deref())
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}

pub(super) async fn list_discovery_departments(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Query(q): Query<DepartmentsQuery>,
) -> Result<Json<ListEnvelope<DepartmentView>>, ApiError> {
    let data = discovery::list_departments(&state, q.branch_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}

pub(super) async fn search_discovery_doctors(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Query(q): Query<DoctorSearchQuery>,
) -> Result<Json<CursorPageEnvelope<DoctorDiscoveryCardView>>, ApiError> {
    let filter = DoctorDiscoveryFilter {
        q: q.q,
        department_id: q.department_id,
        branch_id: q.branch_id,
        language: q.language,
        visit_type: q.visit_type,
        max_fee: q.max_fee,
        cursor: q.cursor,
        limit: q.limit.unwrap_or(20),
    };
    let (data, meta) = discovery::search_doctors(&state, &filter)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(CursorPageEnvelope { data, meta }))
}

pub(super) async fn get_discovery_doctor_profile(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Path(doctor_id): Path<Uuid>,
) -> Result<Json<DoctorDetailView>, ApiError> {
    let doc = discovery::get_doctor_profile(&state, doctor_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(doc))
}

pub(super) async fn list_doctor_reviews(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Path(doctor_id): Path<Uuid>,
    Query(q): Query<CursorQuery>,
) -> Result<Json<CursorPageEnvelope<ReviewView>>, ApiError> {
    let (data, meta) =
        discovery::list_doctor_reviews(&state, doctor_id, q.cursor, q.limit.unwrap_or(20))
            .await
            .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(CursorPageEnvelope { data, meta }))
}

pub(super) async fn get_doctor_available_slots(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Path(doctor_id): Path<Uuid>,
    Query(q): Query<SlotsQuery>,
) -> Result<Json<AvailableSlotsResponse>, ApiError> {
    let resp = discovery::get_doctor_available_slots(
        &state,
        doctor_id,
        q.branch_id,
        q.visit_type,
        q.date_from,
        q.date_to,
    )
    .await
    .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}
