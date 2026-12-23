//! Thin HTTP adapters for `admin_governance` — aligned 1:1 with `api/openapi.yaml`.
//! Business rules live in `services::org`, `services::doctor_staff`, and `services::clinical_catalogs`.

mod clinical_catalogs;

use crate::{
    error::ApiError,
    middleware::auth::AuthContext,
    services::{doctor_staff, org},
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{delete, get, patch, post},
    Json, Router,
};
use clinic_domain::identity_tenancy::{
    consent_models::ConsentTemplateView,
    doctor_staff_models::{
        AssignClinicDoctorRequest, ClinicDoctorAssignmentView, CreateStaffMemberRequest,
        DoctorDetailView, RejectDoctorRequest, StaffMemberView, UpdateStaffMemberRequest,
    },
    org_models::{
        BranchInput, BranchView, ClinicInput, ClinicSettingsUpdate, ClinicView,
        ConsentTemplateInput, DepartmentInput, DepartmentView, RoomInput, RoomView,
    },
};
use clinic_domain::shared::pagination::HybridPageMeta;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(clinical_catalogs::router())
        .route("/admin/analytics/kpis", get(get_admin_kpis))
        .route("/admin/audit-logs", get(search_audit_logs))
        .route("/admin/audit-logs/export", get(export_audit_logs))
        .route(
            "/admin/branches",
            get(list_admin_branches).post(create_branch),
        )
        .route("/admin/branches/:id", patch(update_branch))
        .route("/admin/break-glass-events", get(list_break_glass_events))
        .route(
            "/admin/break-glass-events/:id",
            get(get_break_glass_event_detail),
        )
        .route(
            "/admin/clinic-doctors",
            get(list_clinic_doctors).post(assign_doctor_to_clinic_branch),
        )
        .route(
            "/admin/clinic-doctors/:id",
            delete(unassign_doctor_from_clinic_branch),
        )
        .route(
            "/admin/clinics",
            get(list_admin_clinics).post(create_clinic),
        )
        .route(
            "/admin/clinics/:clinicId/settings",
            get(get_clinic_settings).patch(update_clinic_settings),
        )
        .route(
            "/admin/consent-templates",
            get(list_admin_consent_templates).post(publish_consent_template_version),
        )
        .route(
            "/admin/departments",
            get(list_admin_departments).post(create_department),
        )
        .route("/admin/departments/:id", patch(update_department))
        .route(
            "/admin/doctors/:doctorId/approve",
            post(approve_doctor_verification),
        )
        .route(
            "/admin/doctors/:doctorId/reject",
            post(reject_doctor_verification),
        )
        .route(
            "/admin/doctors/verification-queue",
            get(list_doctor_verification_queue),
        )
        .route("/admin/privacy-requests", get(list_admin_privacy_requests))
        .route(
            "/admin/privacy-requests/:id/process",
            post(process_admin_privacy_request),
        )
        .route("/admin/rooms", get(list_admin_rooms).post(create_room))
        .route("/admin/rooms/:id", patch(update_room).delete(delete_room))
        .route(
            "/admin/staff-members",
            get(list_staff_members).post(provision_staff_member),
        )
        .route("/admin/staff-members/:id", patch(update_staff_member))
}

#[derive(Debug, Serialize)]
struct ListEnvelope<T> {
    data: Vec<T>,
}

#[derive(Debug, Serialize)]
struct OffsetPageEnvelope<T> {
    data: Vec<T>,
    meta: HybridPageMeta,
}

#[derive(Debug, Deserialize)]
struct BranchFilterQuery {
    branch_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
struct VerificationQueueQuery {
    status: Option<String>,
    page: Option<i64>,
    per_page: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct OffsetPageQuery {
    page: Option<i64>,
    per_page: Option<i64>,
}

async fn list_admin_clinics(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<ListEnvelope<ClinicView>>, ApiError> {
    let data = org::list_clinics(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}

async fn create_clinic(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<ClinicInput>,
) -> Result<(StatusCode, Json<ClinicView>), ApiError> {
    let clinic = org::create_clinic(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(clinic)))
}

async fn get_clinic_settings(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(clinic_id): Path<Uuid>,
) -> Result<Json<ClinicView>, ApiError> {
    let clinic = org::get_clinic_settings(&state, &ctx, clinic_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(clinic))
}

async fn update_clinic_settings(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(clinic_id): Path<Uuid>,
    Json(req): Json<ClinicSettingsUpdate>,
) -> Result<Json<ClinicView>, ApiError> {
    let clinic = org::update_clinic_settings(&state, &ctx, clinic_id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(clinic))
}

async fn list_admin_branches(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<ListEnvelope<BranchView>>, ApiError> {
    let data = org::list_branches(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}

async fn create_branch(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<BranchInput>,
) -> Result<(StatusCode, Json<BranchView>), ApiError> {
    let branch = org::create_branch(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(branch)))
}

async fn update_branch(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<BranchInput>,
) -> Result<Json<BranchView>, ApiError> {
    let branch = org::update_branch(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(branch))
}

async fn list_admin_departments(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<BranchFilterQuery>,
) -> Result<Json<ListEnvelope<DepartmentView>>, ApiError> {
    let data = org::list_departments(&state, &ctx, q.branch_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}

async fn create_department(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<DepartmentInput>,
) -> Result<(StatusCode, Json<DepartmentView>), ApiError> {
    let dept = org::create_department(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(dept)))
}

async fn update_department(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<DepartmentInput>,
) -> Result<Json<DepartmentView>, ApiError> {
    let dept = org::update_department(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(dept))
}

async fn list_admin_rooms(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<BranchFilterQuery>,
) -> Result<Json<ListEnvelope<RoomView>>, ApiError> {
    let data = org::list_rooms(&state, &ctx, q.branch_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}

async fn create_room(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<RoomInput>,
) -> Result<(StatusCode, Json<RoomView>), ApiError> {
    let room = org::create_room(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(room)))
}

async fn update_room(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<RoomInput>,
) -> Result<Json<RoomView>, ApiError> {
    let room = org::update_room(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(room))
}

async fn delete_room(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    org::delete_room(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_admin_consent_templates(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<ListEnvelope<ConsentTemplateView>>, ApiError> {
    let data = org::list_consent_templates(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}

async fn publish_consent_template_version(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<ConsentTemplateInput>,
) -> Result<(StatusCode, Json<ConsentTemplateView>), ApiError> {
    let tmpl = org::publish_consent_template(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(tmpl)))
}

async fn list_doctor_verification_queue(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<VerificationQueueQuery>,
) -> Result<Json<OffsetPageEnvelope<DoctorDetailView>>, ApiError> {
    let (data, meta) = doctor_staff::list_verification_queue(
        &state,
        &ctx,
        q.status,
        q.page.unwrap_or(1),
        q.per_page.unwrap_or(20),
    )
    .await
    .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(OffsetPageEnvelope { data, meta }))
}

async fn approve_doctor_verification(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(doctor_id): Path<Uuid>,
) -> Result<Json<DoctorDetailView>, ApiError> {
    let doc = doctor_staff::approve_doctor(&state, &ctx, doctor_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(doc))
}

async fn reject_doctor_verification(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(doctor_id): Path<Uuid>,
    Json(req): Json<RejectDoctorRequest>,
) -> Result<Json<DoctorDetailView>, ApiError> {
    let doc = doctor_staff::reject_doctor(&state, &ctx, doctor_id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(doc))
}

async fn list_staff_members(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<OffsetPageQuery>,
) -> Result<Json<OffsetPageEnvelope<StaffMemberView>>, ApiError> {
    let (data, meta) = doctor_staff::list_staff_members(
        &state,
        &ctx,
        q.page.unwrap_or(1),
        q.per_page.unwrap_or(20),
    )
    .await
    .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(OffsetPageEnvelope { data, meta }))
}

async fn provision_staff_member(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<CreateStaffMemberRequest>,
) -> Result<(StatusCode, Json<StaffMemberView>), ApiError> {
    let staff = doctor_staff::provision_staff_member(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(staff)))
}

async fn update_staff_member(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateStaffMemberRequest>,
) -> Result<Json<StaffMemberView>, ApiError> {
    let staff = doctor_staff::update_staff_member(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(staff))
}

async fn list_clinic_doctors(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<ListEnvelope<ClinicDoctorAssignmentView>>, ApiError> {
    let data = doctor_staff::list_clinic_doctors(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}

async fn assign_doctor_to_clinic_branch(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<AssignClinicDoctorRequest>,
) -> Result<(StatusCode, Json<ClinicDoctorAssignmentView>), ApiError> {
    let assignment = doctor_staff::assign_clinic_doctor(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(assignment)))
}

async fn unassign_doctor_from_clinic_branch(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    doctor_staff::unassign_clinic_doctor(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(StatusCode::NO_CONTENT)
}

// --- Admin Analytics, Immutable AuditLog Explorer, Break-Glass Forensics & Privacy Processing ---

async fn get_admin_kpis(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(query): Query<clinic_domain::engagement_compliance::admin_governance::AdminKpisQuery>,
) -> Result<Json<clinic_domain::engagement_compliance::admin_governance::AdminKpisResponse>, ApiError>
{
    crate::services::admin_governance::get_admin_kpis(&state, &ctx, query)
        .await
        .map(Json)
        .map_err(|e| ApiError::new(e, ctx.request_id))
}

async fn search_audit_logs(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(query): Query<
        clinic_domain::engagement_compliance::admin_governance::SearchAuditLogsQuery,
    >,
) -> Result<
    Json<clinic_domain::engagement_compliance::admin_governance::AuditLogListResponse>,
    ApiError,
> {
    crate::services::admin_governance::search_audit_logs(&state, &ctx, query)
        .await
        .map(Json)
        .map_err(|e| ApiError::new(e, ctx.request_id))
}

async fn export_audit_logs(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(query): Query<
        clinic_domain::engagement_compliance::admin_governance::ExportAuditLogsQuery,
    >,
) -> Result<Json<clinic_domain::ehr_clinical::attachments::PresignedDownloadResponse>, ApiError> {
    crate::services::admin_governance::export_audit_logs(&state, &ctx, query)
        .await
        .map(Json)
        .map_err(|e| ApiError::new(e, ctx.request_id))
}

async fn list_break_glass_events(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(query): Query<
        clinic_domain::engagement_compliance::admin_governance::ListBreakGlassQuery,
    >,
) -> Result<
    Json<clinic_domain::engagement_compliance::admin_governance::BreakGlassEventListResponse>,
    ApiError,
> {
    crate::services::admin_governance::list_break_glass_events(&state, &ctx, query)
        .await
        .map(Json)
        .map_err(|e| ApiError::new(e, ctx.request_id))
}

async fn get_break_glass_event_detail(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<
    Json<clinic_domain::engagement_compliance::admin_governance::BreakGlassEventDetailResponse>,
    ApiError,
> {
    crate::services::admin_governance::get_break_glass_event_detail(&state, &ctx, id)
        .await
        .map(Json)
        .map_err(|e| ApiError::new(e, ctx.request_id))
}

async fn list_admin_privacy_requests(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(query): Query<
        clinic_domain::engagement_compliance::admin_governance::ListAdminPrivacyRequestsQuery,
    >,
) -> Result<
    Json<clinic_domain::engagement_compliance::admin_governance::AdminPrivacyRequestListResponse>,
    ApiError,
> {
    crate::services::admin_governance::list_admin_privacy_requests(&state, &ctx, query)
        .await
        .map(Json)
        .map_err(|e| ApiError::new(e, ctx.request_id))
}

async fn process_admin_privacy_request(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<
        clinic_domain::engagement_compliance::admin_governance::ProcessPrivacyRequestInput,
    >,
) -> Result<Json<clinic_domain::engagement_compliance::privacy::PrivacyRequestView>, ApiError> {
    crate::services::admin_governance::process_admin_privacy_request(&state, &ctx, id, req)
        .await
        .map(Json)
        .map_err(|e| ApiError::new(e, ctx.request_id))
}
