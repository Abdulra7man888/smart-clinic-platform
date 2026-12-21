//! Route handlers for `identity_tenancy` — aligned 1:1 with `api/openapi.yaml`.
//! Slice 1 implements `/users/me*` and `/consents/*`. Slice 2 implements Patients, Dependents,
//! Walk-In Registration, and Doctor Profiles/Dashboards.

use crate::{
    error::ApiError,
    middleware::{auth::AuthContext, guards::enforce_patient_rebac},
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{delete, get, post},
    Json, Router,
};
use clinic_domain::identity_tenancy::{
    auth_models::{UpdateCurrentUserRequest, UserProfile, UserSessionsResponse},
    consent_models::{
        ConsentRecordView, ConsentRecordsPageResponse, CreateConsentRecordRequest,
        PendingConsentsResponse,
    },
};
use clinic_domain::shared::error::DomainError;
use clinic_infra::{
    db::emit_audit_log,
    repos::{consent_repo, session_repo, user_repo},
};
use serde::Deserialize;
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

/// GET /doctors/me [Milestone 1 — Slice 2]
async fn get_doctor_self_profile() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /doctors/me",
    }))
}
/// PATCH /doctors/me [Milestone 1 — Slice 2]
async fn update_doctor_self_profile() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "PATCH /doctors/me",
    }))
}
/// POST /doctors/me/credentials/submit [Milestone 1 — Slice 2]
async fn submit_doctor_credentials() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /doctors/me/credentials/submit",
    }))
}
/// GET /doctors/me/dashboard [Milestone 1 — Slice 2]
async fn get_doctor_dashboard() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /doctors/me/dashboard",
    }))
}
/// GET /doctors/me/patients [Milestone 1 — Slice 2]
async fn list_doctor_rebac_patients() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /doctors/me/patients",
    }))
}
/// GET /patients/{patientId} [Milestone 1 — Slice 2]
async fn get_patient_profile() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /patients/{patientId}",
    }))
}
/// PATCH /patients/{patientId} [Milestone 1 — Slice 2]
async fn update_patient_profile() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "PATCH /patients/{patientId}",
    }))
}
/// GET /patients/me/dashboard [Milestone 1 — Slice 2]
async fn get_patient_dashboard() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /patients/me/dashboard",
    }))
}
/// GET /patients/me/dependents [Milestone 1 — Slice 2]
async fn list_dependents() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /patients/me/dependents",
    }))
}
/// POST /patients/me/dependents [Milestone 1 — Slice 2]
async fn create_dependent() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /patients/me/dependents",
    }))
}
/// GET /patients/search [Milestone 1 — Slice 2]
async fn search_clinic_patients() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /patients/search",
    }))
}
/// POST /patients/walk-in [Milestone 1 — Slice 2]
async fn register_walk_in_patient() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /patients/walk-in",
    }))
}
/// GET /privacy/requests [Milestone 4]
async fn list_privacy_requests() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /privacy/requests",
    }))
}
/// POST /privacy/requests [Milestone 4]
async fn create_privacy_request() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /privacy/requests",
    }))
}
/// GET /privacy/requests/{id}/download-url [Milestone 4]
async fn get_privacy_export_download_url() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /privacy/requests/{id}/download-url",
    }))
}
