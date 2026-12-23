//! Route handlers for `identity_tenancy` — aligned 1:1 with `api/openapi.yaml`.
//! Slice 1 implements `/users/me*` and `/consents/*`. Slice 2 implements Patients, Dependents,
//! Walk-In Registration, and Doctor Profiles/Dashboards.

use crate::{
    error::ApiError,
    middleware::{
        auth::AuthContext,
        guards::{attach_break_glass_header, enforce_patient_rebac},
    },
    services::{doctor_staff, patients},
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use clinic_domain::identity_tenancy::{
    auth_models::{UpdateCurrentUserRequest, UserProfile, UserSessionsResponse},
    consent_models::{
        ConsentRecordView, ConsentRecordsPageResponse, CreateConsentRecordRequest,
        PendingConsentsResponse,
    },
    doctor_staff_models::{
        DoctorDashboardView, DoctorDetailView, SubmitDoctorCredentialsRequest,
        UpdateDoctorProfileRequest,
    },
    patient_models::{
        CreateDependentRequest, PatientDashboardView, PatientProfileView, PatientSummaryView,
        UpdatePatientRequest, WalkInPatientRequest,
    },
};
use clinic_domain::shared::{error::DomainError, pagination::CursorPageMeta};
use clinic_infra::{
    db::emit_audit_log,
    repos::{consent_repo, session_repo, user_repo},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/consents/pending", get(get_pending_consents))
        .route(
            "/consents/records",
            get(list_consent_records).post(create_consent_record),
        )
        .route("/consents/records/:id/revoke", post(revoke_consent_record))
        .route(
            "/doctors/me",
            get(get_doctor_self_profile).patch(update_doctor_self_profile),
        )
        .route(
            "/doctors/me/credentials/submit",
            post(submit_doctor_credentials),
        )
        .route("/doctors/me/dashboard", get(get_doctor_dashboard))
        .route("/doctors/me/patients", get(list_doctor_rebac_patients))
        .route(
            "/patients/:patientId",
            get(get_patient_profile).patch(update_patient_profile),
        )
        .route("/patients/me/dashboard", get(get_patient_dashboard))
        .route(
            "/patients/me/dependents",
            get(list_dependents).post(create_dependent),
        )
        .route("/patients/search", get(search_clinic_patients))
        .route("/patients/walk-in", post(register_walk_in_patient))
        .route(
            "/privacy/requests",
            get(list_privacy_requests).post(create_privacy_request),
        )
        .route(
            "/privacy/requests/:id/download-url",
            get(get_privacy_export_download_url),
        )
        .route(
            "/users/me",
            get(get_current_user).patch(update_current_user),
        )
        .route("/users/me/sessions", get(list_user_sessions))
        .route("/users/me/sessions/:sessionId", delete(revoke_user_session))
}

#[derive(Debug, Deserialize)]
struct CursorQuery {
    cursor: Option<Uuid>,
    limit: Option<i64>,
}

/// GET /users/me [Milestone 1] — Authenticated user profile, preferences, and accessible clinics/roles (SCR-008).
async fn get_current_user(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<UserProfile>, ApiError> {
    let req_id = ctx.request_id;
    let user_id = ctx
        .require_user_id()
        .map_err(|e| ApiError::new(e, req_id))?;

    let mut tx = state
        .db
        .begin_tx(&ctx)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;
    let user = user_repo::find_user_by_id(&mut tx, user_id)
        .await
        .map_err(|e| ApiError::new(e, req_id))?
        .ok_or_else(|| {
            ApiError::new(DomainError::NotFound("User not found".to_string()), req_id)
        })?;
    let login_ctx = user_repo::resolve_login_context(&mut tx, user.id, user.role)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;
    let _ = tx.rollback().await;

    Ok(Json(user_repo::user_record_to_profile(
        &user,
        Some(&login_ctx),
    )))
}

/// PATCH /users/me [Milestone 1] — Update locale (en/ar), timezone, Light/Dark theme, and notification prefs.
async fn update_current_user(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<UpdateCurrentUserRequest>,
) -> Result<Json<UserProfile>, ApiError> {
    let req_id = ctx.request_id;
    let user_id = ctx
        .require_user_id()
        .map_err(|e| ApiError::new(e, req_id))?;
    if let Some(theme) = req.theme_preference.as_deref() {
        if !matches!(theme, "System" | "Light" | "Dark") {
            return Err(ApiError::new(
                DomainError::validation_field(
                    "theme_preference",
                    "INVALID_THEME",
                    "theme_preference must be System, Light, or Dark",
                ),
                req_id,
            ));
        }
    }

    let mut tx = state
        .db
        .begin_tx(&ctx)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;
    let user = user_repo::update_current_user(&mut tx, user_id, &req)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;
    let login_ctx = user_repo::resolve_login_context(&mut tx, user.id, user.role)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;
    tx.commit()
        .await
        .map_err(|e| ApiError::new(DomainError::Internal(e.to_string()), req_id))?;

    Ok(Json(user_repo::user_record_to_profile(
        &user,
        Some(&login_ctx),
    )))
}

/// GET /users/me/sessions [Milestone 1] — List active device sessions (SCR-008).
async fn list_user_sessions(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<UserSessionsResponse>, ApiError> {
    let req_id = ctx.request_id;
    let user_id = ctx
        .require_user_id()
        .map_err(|e| ApiError::new(e, req_id))?;

    let mut tx = state
        .db
        .begin_tx(&ctx)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;
    let data = session_repo::list_user_sessions(&mut tx, user_id, ctx.session_id)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;
    let _ = tx.rollback().await;

    Ok(Json(UserSessionsResponse { data }))
}

/// DELETE /users/me/sessions/{sessionId} [Milestone 1] — Revoke specific device session immediately (SCR-008).
async fn revoke_user_session(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(session_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let req_id = ctx.request_id;
    let user_id = ctx
        .require_user_id()
        .map_err(|e| ApiError::new(e, req_id))?;

    let mut tx = state
        .db
        .begin_tx(&ctx)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;
    let revoked = session_repo::revoke_session_by_id(&mut tx, session_id)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;
    if !revoked {
        let _ = tx.rollback().await;
        return Err(ApiError::new(
            DomainError::NotFound("Session not found".to_string()),
            req_id,
        ));
    }

    emit_audit_log(
        &mut tx,
        &ctx,
        "AuthLogout",
        "Info",
        "UserSession",
        Some(session_id),
        ctx.patient_id,
        "Success",
        json!({ "revoked_by_user_id": user_id }),
    )
    .await
    .map_err(|e| ApiError::new(e, req_id))?;
    tx.commit()
        .await
        .map_err(|e| ApiError::new(DomainError::Internal(e.to_string()), req_id))?;

    // Immediately invalidate active 15-min Access JWTs tied to this revoked device session
    state
        .cache
        .revoke_session(session_id, state.tokens.access_ttl_seconds())
        .await;

    Ok(StatusCode::NO_CONTENT)
}

/// GET /consents/pending [Milestone 1] — Mandatory active ConsentTemplates pending signature (SCR-004).
async fn get_pending_consents(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<PendingConsentsResponse>, ApiError> {
    let req_id = ctx.request_id;
    let Some(patient_id) = ctx.patient_id else {
        return Ok(Json(PendingConsentsResponse {
            pending_templates: Vec::new(),
        }));
    };

    let mut tx = state
        .db
        .begin_tx(&ctx)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;
    let pending_templates =
        consent_repo::get_pending_mandatory_consents(&mut tx, patient_id, ctx.clinic_id)
            .await
            .map_err(|e| ApiError::new(e, req_id))?;
    let _ = tx.rollback().await;

    Ok(Json(PendingConsentsResponse { pending_templates }))
}

/// GET /consents/records [Milestone 1] — Cursor-paginated signed digital consent history (SCR-008).
async fn list_consent_records(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<CursorQuery>,
) -> Result<Json<ConsentRecordsPageResponse>, ApiError> {
    let req_id = ctx.request_id;
    let patient_id = ctx.patient_id.ok_or_else(|| {
        ApiError::new(
            DomainError::Validation(
                "Active patient profile required to list consent records".to_string(),
            ),
            req_id,
        )
    })?;

    let mut tx = state
        .db
        .begin_tx(&ctx)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;
    let (data, meta) =
        consent_repo::list_consent_records(&mut tx, patient_id, q.cursor, q.limit.unwrap_or(20))
            .await
            .map_err(|e| ApiError::new(e, req_id))?;
    let _ = tx.rollback().await;

    Ok(Json(ConsentRecordsPageResponse { data, meta }))
}

/// POST /consents/records [Milestone 1] — Append-only digital consent signature (SCR-004, SCR-027, SCR-048).
async fn create_consent_record(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<CreateConsentRecordRequest>,
) -> Result<(StatusCode, Json<ConsentRecordView>), ApiError> {
    let req_id = ctx.request_id;
    let user_id = ctx
        .require_user_id()
        .map_err(|e| ApiError::new(e, req_id))?;

    let mut tx = state
        .db
        .begin_tx(&ctx)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;

    enforce_patient_rebac(&state, &mut tx, &ctx, req.patient_id, false)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;

    let record = consent_repo::create_consent_record(
        &mut tx,
        ctx.clinic_id,
        req.patient_id,
        user_id,
        req.consent_template_id,
        req.accepted,
        ctx.ip_address.as_deref(),
        ctx.user_agent.as_deref(),
    )
    .await
    .map_err(|e| ApiError::new(e, req_id))?;

    emit_audit_log(
        &mut tx,
        &ctx,
        "ConsentSigned",
        "Info",
        "ConsentRecord",
        Some(record.id),
        Some(record.patient_id),
        "Success",
        json!({
            "consent_type": record.consent_type,
            "policy_version": record.policy_version,
            "accepted": record.accepted,
        }),
    )
    .await
    .map_err(|e| ApiError::new(e, req_id))?;

    tx.commit()
        .await
        .map_err(|e| ApiError::new(DomainError::Internal(e.to_string()), req_id))?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// POST /consents/records/{id}/revoke [Milestone 1] — One-time consent revocation (SCR-008).
async fn revoke_consent_record(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ConsentRecordView>, ApiError> {
    let req_id = ctx.request_id;
    let mut tx = state
        .db
        .begin_tx(&ctx)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;

    let record = consent_repo::revoke_consent_record(&mut tx, id)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;

    emit_audit_log(
        &mut tx,
        &ctx,
        "ConsentSigned",
        "Warning",
        "ConsentRecord",
        Some(record.id),
        Some(record.patient_id),
        "Success",
        json!({ "action": "revoked", "consent_type": record.consent_type }),
    )
    .await
    .map_err(|e| ApiError::new(e, req_id))?;

    tx.commit()
        .await
        .map_err(|e| ApiError::new(DomainError::Internal(e.to_string()), req_id))?;

    Ok(Json(record))
}

#[derive(Debug, Deserialize)]
struct PatientSearchQuery {
    q: Option<String>,
    cursor: Option<Uuid>,
    limit: Option<i64>,
}

#[derive(Debug, Serialize)]
struct PatientSearchPageResponse {
    data: Vec<PatientSummaryView>,
    meta: CursorPageMeta,
}

#[derive(Debug, Serialize)]
struct DependentsListResponse {
    data: Vec<PatientProfileView>,
}

async fn get_doctor_self_profile(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<DoctorDetailView>, ApiError> {
    let doc = doctor_staff::get_doctor_self(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(doc))
}

async fn update_doctor_self_profile(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<UpdateDoctorProfileRequest>,
) -> Result<Json<DoctorDetailView>, ApiError> {
    let doc = doctor_staff::update_doctor_self(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(doc))
}

async fn submit_doctor_credentials(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<SubmitDoctorCredentialsRequest>,
) -> Result<Json<DoctorDetailView>, ApiError> {
    let doc = doctor_staff::submit_doctor_credentials(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(doc))
}

async fn get_doctor_dashboard(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<DoctorDashboardView>, ApiError> {
    let dash = doctor_staff::get_doctor_dashboard(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(dash))
}

async fn list_doctor_rebac_patients(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<PatientSearchQuery>,
) -> Result<Json<PatientSearchPageResponse>, ApiError> {
    let (data, meta) =
        patients::list_doctor_rebac_patients(&state, &ctx, q.q, q.cursor, q.limit.unwrap_or(20))
            .await
            .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(PatientSearchPageResponse { data, meta }))
}

async fn get_patient_profile(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(patient_id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let (profile, etag) = patients::get_patient_profile(&state, &ctx, patient_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(profile).into_response();
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, hv);
    }
    attach_break_glass_header(&ctx, &mut resp);
    Ok(resp)
}

async fn update_patient_profile(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(patient_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<UpdatePatientRequest>,
) -> Result<Response, ApiError> {
    let if_match = headers.get(header::IF_MATCH).and_then(|v| v.to_str().ok());
    let (profile, etag) = patients::update_patient_profile(&state, &ctx, patient_id, if_match, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    let mut resp = Json(profile).into_response();
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, hv);
    }
    Ok(resp)
}

async fn get_patient_dashboard(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<PatientDashboardView>, ApiError> {
    let dash = patients::get_patient_dashboard(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(dash))
}

async fn list_dependents(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<DependentsListResponse>, ApiError> {
    let data = patients::list_dependents(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(DependentsListResponse { data }))
}

async fn create_dependent(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<CreateDependentRequest>,
) -> Result<(StatusCode, Json<PatientProfileView>), ApiError> {
    let dependent = patients::create_dependent(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(dependent)))
}

async fn search_clinic_patients(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<PatientSearchQuery>,
) -> Result<Json<PatientSearchPageResponse>, ApiError> {
    let (data, meta) =
        patients::search_clinic_patients(&state, &ctx, q.q, q.cursor, q.limit.unwrap_or(20))
            .await
            .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(PatientSearchPageResponse { data, meta }))
}

async fn register_walk_in_patient(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<WalkInPatientRequest>,
) -> Result<(StatusCode, Json<PatientProfileView>), ApiError> {
    let patient = patients::register_walk_in_patient(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(patient)))
}
async fn list_privacy_requests(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<clinic_domain::engagement_compliance::privacy::PrivacyRequestListResponse>, ApiError>
{
    crate::services::privacy::list_privacy_requests(&state, &ctx)
        .await
        .map(Json)
        .map_err(|e| ApiError::new(e, ctx.request_id))
}

async fn create_privacy_request(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<clinic_domain::engagement_compliance::privacy::CreatePrivacyRequest>,
) -> Result<
    (
        StatusCode,
        Json<clinic_domain::engagement_compliance::privacy::PrivacyRequestView>,
    ),
    ApiError,
> {
    crate::services::privacy::create_privacy_request(&state, &ctx, req)
        .await
        .map(|v| (StatusCode::CREATED, Json(v)))
        .map_err(|e| ApiError::new(e, ctx.request_id))
}

async fn get_privacy_export_download_url(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<clinic_domain::ehr_clinical::attachments::PresignedDownloadResponse>, ApiError> {
    crate::services::privacy::get_privacy_export_download_url(&state, &ctx, id)
        .await
        .map(Json)
        .map_err(|e| ApiError::new(e, ctx.request_id))
}
