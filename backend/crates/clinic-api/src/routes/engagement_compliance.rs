//! Route handlers for `engagement_compliance` — aligned 1:1 with `api/openapi.yaml`.
//! Slice 1 implements all 4 Break-Glass compliance endpoints (SCR-007 -> SCR-037B -> SCR-061).

use crate::{
    error::ApiError,
    middleware::{auth::AuthContext, guards::require_roles},
    services::{admin_governance, engagement},
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use clinic_domain::engagement_compliance::{
    break_glass::{
        ActivateBreakGlassRequest, BreakGlassEventView, BreakGlassLookupRequest,
        BreakGlassLookupResponse, ReviewBreakGlassRequest,
    },
    engagement::{
        AiTranscriptView, ListNotificationsQuery, NotificationListResponse, ReviewView,
        SubmitReviewRequest,
    },
};
use clinic_domain::shared::{auth::ActorRole, error::DomainError};
use clinic_infra::{db::emit_audit_log, repos::break_glass_repo};
use serde_json::json;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/compliance/break-glass",
            post(activate_break_glass_override),
        )
        .route(
            "/compliance/break-glass/:id/review",
            post(review_break_glass_event),
        )
        .route(
            "/compliance/break-glass/:id/revoke",
            post(revoke_break_glass_early),
        )
        .route(
            "/compliance/break-glass/lookup",
            post(break_glass_emergency_lookup),
        )
        .route("/encounters/:id/review", post(submit_encounter_review))
        .route("/notifications", get(list_notifications))
        .route("/notifications/:id/read", post(mark_notification_read))
        .route("/notifications/read-all", post(mark_all_notifications_read))
        .route(
            "/video-sessions/:id/ai-scribe/start",
            post(start_ai_ambient_scribe),
        )
        .route("/video-sessions/:id/ai-transcript", get(get_ai_transcript))
        .route(
            "/video-sessions/:id/ai-transcript/discard",
            post(discard_ai_transcript_draft),
        )
}

/// POST /compliance/break-glass/lookup [Milestone 1] — Clinician-only (Doctor/Nurse),
/// strictly rate-limited (10/min) & audit-logged exact MRN or National ID lookup.
async fn break_glass_emergency_lookup(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<BreakGlassLookupRequest>,
) -> Result<Json<BreakGlassLookupResponse>, ApiError> {
    let req_id = ctx.request_id;
    require_roles(&ctx, &[ActorRole::Doctor, ActorRole::Nurse])
        .map_err(|e| ApiError::new(e, req_id))?;
    let user_id = ctx
        .require_user_id()
        .map_err(|e| ApiError::new(e, req_id))?;
    let _clinic_id = ctx
        .require_clinic_id()
        .map_err(|e| ApiError::new(e, req_id))?;

    // Strict 10/min GCRA rate limit specifically on emergency Break-Glass patient lookup (AD-12)
    let rl = state
        .rate_limiter
        .check_gcra(&format!("bg_lookup:{user_id}"), 10, 60, 5)
        .await;
    if !rl.allowed {
        return Err(ApiError::new(
            DomainError::RateLimited {
                retry_after_seconds: rl.retry_after_seconds,
            },
            req_id,
        ));
    }

    req.validate().map_err(|e| ApiError::new(e, req_id))?;
    let national_id_hash = match req.national_id_value.as_deref() {
        Some(v) if !v.trim().is_empty() => Some(
            state
                .adapters
                .cipher
                .blind_index_hmac(v)
                .map_err(|e| ApiError::new(e, req_id))?,
        ),
        _ => None,
    };

    let mut tx = state
        .db
        .begin_tx(&ctx)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;

    let found = break_glass_repo::lookup_patient_for_break_glass(
        &mut tx,
        req.mrn.as_deref(),
        national_id_hash.as_deref(),
    )
    .await
    .map_err(|e| ApiError::new(e, req_id))?;

    // Every emergency lookup is audit-logged regardless of hit or miss
    emit_audit_log(
        &mut tx,
        &ctx,
        "PHIRead",
        "Warning",
        "BreakGlassLookup",
        found.as_ref().map(|p| p.patient_id),
        found.as_ref().map(|p| p.patient_id),
        if found.is_some() { "Success" } else { "Denied" },
        json!({
            "lookup_by": if req.mrn.is_some() { "mrn" } else { "national_id_hmac" },
            "matched": found.is_some(),
        }),
    )
    .await
    .map_err(|e| ApiError::new(e, req_id))?;

    tx.commit()
        .await
        .map_err(|e| ApiError::new(DomainError::Internal(e.to_string()), req_id))?;

    let match_res = found.ok_or_else(|| {
        ApiError::new(
            DomainError::NotFound("No active patient matched the provided identifier".to_string()),
            req_id,
        )
    })?;

    Ok(Json(match_res))
}

/// POST /compliance/break-glass [Milestone 1] — Clinician-only (Doctor/Nurse) Break-Glass
/// emergency override writing 1:1 Critical AuditLog + clinic TTL Read-Only window & Admin alert.
async fn activate_break_glass_override(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<ActivateBreakGlassRequest>,
) -> Result<(StatusCode, Json<BreakGlassEventView>), ApiError> {
    let req_id = ctx.request_id;
    require_roles(&ctx, &[ActorRole::Doctor, ActorRole::Nurse])
        .map_err(|e| ApiError::new(e, req_id))?;
    let clinician_user_id = ctx
        .require_user_id()
        .map_err(|e| ApiError::new(e, req_id))?;
    let clinic_id = ctx
        .require_clinic_id()
        .map_err(|e| ApiError::new(e, req_id))?;
    req.validate().map_err(|e| ApiError::new(e, req_id))?;

    let mut tx = state
        .db
        .begin_tx(&ctx)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;

    let event = break_glass_repo::activate_break_glass(
        &mut tx,
        &ctx,
        clinic_id,
        clinician_user_id,
        req.patient_id,
        &req.clinical_justification,
    )
    .await
    .map_err(|e| ApiError::new(e, req_id))?;

    let clinician_name: String = sqlx::query_scalar("SELECT full_name FROM users WHERE id = $1")
        .bind(clinician_user_id)
        .fetch_optional(&mut *tx)
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| "Clinician".to_string());

    tx.commit()
        .await
        .map_err(|e| ApiError::new(DomainError::Internal(e.to_string()), req_id))?;

    let role_str = match ctx.role {
        Some(ActorRole::Nurse) => "Nurse",
        _ => "Doctor",
    };
    admin_governance::publish_break_glass_triggered(
        &state,
        &event,
        &clinician_name,
        role_str,
        Some(req_id),
    )
    .await;

    Ok((StatusCode::CREATED, Json(event)))
}

/// POST /compliance/break-glass/{id}/revoke [Milestone 1] — Clinician ends Break-Glass early.
async fn revoke_break_glass_early(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<BreakGlassEventView>, ApiError> {
    let req_id = ctx.request_id;
    require_roles(&ctx, &[ActorRole::Doctor, ActorRole::Nurse])
        .map_err(|e| ApiError::new(e, req_id))?;
    let clinician_user_id = ctx
        .require_user_id()
        .map_err(|e| ApiError::new(e, req_id))?;
    let _clinic_id = ctx
        .require_clinic_id()
        .map_err(|e| ApiError::new(e, req_id))?;

    let mut tx = state
        .db
        .begin_tx(&ctx)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;

    let event = break_glass_repo::revoke_break_glass_early(&mut tx, id, clinician_user_id)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;

    emit_audit_log(
        &mut tx,
        &ctx,
        "BreakGlassOverride",
        "Info",
        "BreakGlassEvent",
        Some(event.id),
        Some(event.patient_id),
        "Success",
        json!({ "action": "early_revoke" }),
    )
    .await
    .map_err(|e| ApiError::new(e, req_id))?;

    tx.commit()
        .await
        .map_err(|e| ApiError::new(DomainError::Internal(e.to_string()), req_id))?;

    let remaining_ttl = (event.expires_at - Utc::now()).num_seconds().max(60) as u64;
    state
        .cache
        .mark_break_glass_revoked(event.id, remaining_ttl)
        .await;
    admin_governance::publish_break_glass_revoked(&state, &event, Some(req_id)).await;

    Ok(Json(event))
}

/// POST /compliance/break-glass/{id}/review [Milestone 1] — Admin post-incident review (SCR-061).
async fn review_break_glass_event(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ReviewBreakGlassRequest>,
) -> Result<Json<BreakGlassEventView>, ApiError> {
    let req_id = ctx.request_id;
    require_roles(&ctx, &[ActorRole::Admin]).map_err(|e| ApiError::new(e, req_id))?;
    let admin_user_id = ctx
        .require_user_id()
        .map_err(|e| ApiError::new(e, req_id))?;
    let _clinic_id = ctx
        .require_clinic_id()
        .map_err(|e| ApiError::new(e, req_id))?;
    req.validate().map_err(|e| ApiError::new(e, req_id))?;

    let mut tx = state
        .db
        .begin_tx(&ctx)
        .await
        .map_err(|e| ApiError::new(e, req_id))?;

    let event = break_glass_repo::review_break_glass_event(
        &mut tx,
        id,
        admin_user_id,
        &req.admin_review_status,
        &req.admin_review_notes,
    )
    .await
    .map_err(|e| ApiError::new(e, req_id))?;

    emit_audit_log(
        &mut tx,
        &ctx,
        "SystemConfigChanged",
        "High",
        "BreakGlassEvent",
        Some(event.id),
        Some(event.patient_id),
        "Success",
        json!({ "admin_review_status": event.admin_review_status }),
    )
    .await
    .map_err(|e| ApiError::new(e, req_id))?;

    tx.commit()
        .await
        .map_err(|e| ApiError::new(DomainError::Internal(e.to_string()), req_id))?;

    admin_governance::publish_break_glass_reviewed(&state, &event, Some(req_id)).await;

    Ok(Json(event))
}

/// POST /encounters/{id}/review — Patient submits post-visit doctor rating & review.
async fn submit_encounter_review(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<SubmitReviewRequest>,
) -> Result<(StatusCode, Json<ReviewView>), ApiError> {
    let created = engagement::submit_encounter_review(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// GET /notifications — Keyset cursor notification feed with unread count (`SCR-009`).
async fn list_notifications(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(query): Query<ListNotificationsQuery>,
) -> Result<Json<NotificationListResponse>, ApiError> {
    let resp = engagement::list_notifications(&state, &ctx, query)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

/// POST /notifications/{id}/read — Mark one notification as read + push WS unread count.
async fn mark_notification_read(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    engagement::mark_notification_read(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(StatusCode::NO_CONTENT)
}

/// POST /notifications/read-all — Mark all unread notifications as read + push WS unread count.
async fn mark_all_notifications_read(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<StatusCode, ApiError> {
    engagement::mark_all_notifications_read(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(StatusCode::NO_CONTENT)
}

/// POST /video-sessions/{id}/ai-scribe/start — Start consented AI Ambient Scribe (`SCR-031`).
async fn start_ai_ambient_scribe(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<AiTranscriptView>), ApiError> {
    let transcript = engagement::start_ai_ambient_scribe(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::ACCEPTED, Json(transcript)))
}

/// GET /video-sessions/{id}/ai-transcript — Fetch AI transcript / SOAP draft status (`SCR-031`).
async fn get_ai_transcript(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<AiTranscriptView>, ApiError> {
    let transcript = engagement::get_ai_transcript(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(transcript))
}

/// POST /video-sessions/{id}/ai-transcript/discard — Discard AI SOAP draft (`SCR-031`).
async fn discard_ai_transcript_draft(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<AiTranscriptView>, ApiError> {
    let transcript = engagement::discard_ai_transcript_draft(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(transcript))
}
