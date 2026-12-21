//! Route skeleton for `engagement_compliance` — generated 1:1 from `api/openapi.yaml`.
//! Every OpenAPI operation is pre-registered so no endpoint is missed across Milestones 1–4.

use crate::{error::ApiError, state::AppState};
use axum::{
    routing::{get, post},
    Router,
};
use clinic_domain::shared::error::DomainError;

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

/// POST /compliance/break-glass [Milestone 1] — Clinician-only (Doctor/Nurse) Break-Glass emergency override writing 1:1 Critical AuditLog + 30m default Read-Only EHR window & immediate Admin alert (SCR-007 -> SCR-037B)
async fn activate_break_glass_override() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /compliance/break-glass",
    }))
}
/// POST /compliance/break-glass/{id}/review [Milestone 1] — Admin completes mandatory post-incident audit review of a BreakGlassEvent (SCR-061)
async fn review_break_glass_event() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /compliance/break-glass/{id}/review",
    }))
}
/// POST /compliance/break-glass/{id}/revoke [Milestone 1] — Clinician ends active Break-Glass session early from SCR-037B red banner (AD-12)
async fn revoke_break_glass_early() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /compliance/break-glass/{id}/revoke",
    }))
}
/// POST /compliance/break-glass/lookup [Milestone 1] — Clinician-only (Doctor/Nurse), strictly rate-limited & audit-logged exact MRN or National ID lookup via break_glass_lookup_patient() to resolve target patient_id before SCR-007 Break-Glass
async fn break_glass_emergency_lookup() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /compliance/break-glass/lookup",
    }))
}
/// POST /encounters/{id}/review [Milestone 4] — Patient submits post-visit 1-5 star rating & feedback (triggers live Doctor rating roll-up) (SCR-019)
async fn submit_encounter_review() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /encounters/{id}/review",
    }))
}
/// GET /notifications [Milestone 4] — Global Notification Center feed across all 6 roles (SCR-009)
async fn list_notifications() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /notifications",
    }))
}
/// POST /notifications/{id}/read [Milestone 4] — Mark single notification read (SCR-009)
async fn mark_notification_read() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /notifications/{id}/read",
    }))
}
/// POST /notifications/read-all [Milestone 4] — Mark all notifications read for authenticated user (SCR-009)
async fn mark_all_notifications_read() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /notifications/read-all",
    }))
}
/// POST /video-sessions/{id}/ai-scribe/start [Milestone 4] — Activate AI Ambient Scribe (strictly blocked unless two active AIScribe ConsentRecords exist) (SCR-031)
async fn start_ai_ambient_scribe() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /video-sessions/{id}/ai-scribe/start",
    }))
}
/// GET /video-sessions/{id}/ai-transcript [Milestone 4] — Retrieve AI Scribe status and draft SOAP JSON for doctor review (SCR-031)
async fn get_ai_transcript() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /video-sessions/{id}/ai-transcript",
    }))
}
/// POST /video-sessions/{id}/ai-transcript/discard [Milestone 4] — Doctor explicitly discards AI Scribe SOAP draft (DraftReady -> Discarded) (SCR-031)
async fn discard_ai_transcript_draft() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /video-sessions/{id}/ai-transcript/discard",
    }))
}
