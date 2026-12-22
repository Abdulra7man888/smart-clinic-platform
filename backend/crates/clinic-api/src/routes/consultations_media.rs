//! Route skeleton for `consultations_media` — generated 1:1 from `api/openapi.yaml`.
//! Every OpenAPI operation is pre-registered so no endpoint is missed across Milestones 1–4.

use crate::{
    error::ApiError, middleware::auth::AuthContext, services::waiting_room, state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    routing::{get, patch, post},
    Json, Router,
};
use clinic_domain::consultations_media::waiting_room::{
    UpdateWaitingRoomStatusRequest, WaitingRoomQueueItemView, WaitingRoomViewKind,
};
use clinic_domain::scheduling::models::WaitingRoomEntryView;
use clinic_domain::shared::error::DomainError;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
struct WaitingRoomListQuery {
    view: Option<WaitingRoomViewKind>,
    branch_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
struct WaitingRoomListResponse {
    data: Vec<WaitingRoomQueueItemView>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/appointments/:id/waiting-room",
            get(get_patient_waiting_room_state),
        )
        .route(
            "/appointments/:id/waiting-room/leave",
            post(leave_waiting_room),
        )
        .route(
            "/async-consultations",
            get(list_async_consultations).post(submit_async_consultation),
        )
        .route("/async-consultations/:id", get(get_async_consultation))
        .route(
            "/async-consultations/:id/cancel",
            post(cancel_async_consultation),
        )
        .route(
            "/async-consultations/:id/respond",
            post(respond_async_consultation),
        )
        .route(
            "/doctors/me/follow-up-threads",
            get(list_doctor_follow_up_threads),
        )
        .route(
            "/encounters/:id/follow-up-messages",
            get(list_follow_up_messages).post(send_follow_up_message),
        )
        .route(
            "/encounters/:id/follow-up-messages/read",
            post(mark_follow_up_messages_read),
        )
        .route(
            "/video-sessions/:id/abort",
            post(abort_video_session_tech_fail),
        )
        .route(
            "/video-sessions/:id/chat",
            get(list_in_call_chat_messages).post(send_in_call_chat_message),
        )
        .route("/video-sessions/:id/end", post(end_video_session))
        .route("/video-sessions/:id/mode", post(switch_video_session_mode))
        .route(
            "/video-sessions/:id/participants/invite",
            post(invite_multi_party_participant),
        )
        .route(
            "/video-sessions/:id/recording-consent",
            post(submit_recording_consent),
        )
        .route("/video-sessions/:id/token", post(mint_live_kit_token))
        .route("/waiting-room", get(list_waiting_room))
        .route(
            "/waiting-room/:entryId/mark-ready",
            post(mark_waiting_room_triage_ready),
        )
        .route(
            "/waiting-room/:entryId/status",
            patch(update_waiting_room_status),
        )
}

/// GET /appointments/{id}/waiting-room — Patient waiting room queue position, ETA, and Nurse readiness badge (SCR-016)
async fn get_patient_waiting_room_state(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<WaitingRoomEntryView>, ApiError> {
    let entry = waiting_room::get_patient_waiting_room_state(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(entry))
}

/// POST /appointments/{id}/waiting-room/leave — Patient abandons waiting room queue (CheckedIn -> Cancelled, WaitingRoom -> LeftQueue) (SCR-016)
async fn leave_waiting_room(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<WaitingRoomEntryView>, ApiError> {
    let entry = waiting_room::leave_waiting_room(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(entry))
}
/// GET /async-consultations [Milestone 2] — List store-and-forward E-Visits for Patient or Doctor queue (SCR-018, SCR-035)
async fn list_async_consultations() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "GET /async-consultations",
    }))
}
/// POST /async-consultations [Milestone 2] — Patient submits asynchronous E-Visit with symptoms and uploaded photos (SCR-018)
async fn submit_async_consultation() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "POST /async-consultations",
    }))
}
/// GET /async-consultations/{id} [Milestone 2] — View Async E-Visit details, photos, and doctor response (SCR-018, SCR-035)
async fn get_async_consultation() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "GET /async-consultations/{id}",
    }))
}
/// POST /async-consultations/{id}/cancel [Milestone 2] — Cancel pending Async E-Visit before clinical completion (SCR-018)
async fn cancel_async_consultation() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "POST /async-consultations/{id}/cancel",
    }))
}
/// POST /async-consultations/{id}/respond [Milestone 2] — Doctor responds to Async E-Visit and creates/links Encounter (SCR-035)
async fn respond_async_consultation() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "POST /async-consultations/{id}/respond",
    }))
}
/// GET /doctors/me/follow-up-threads [Milestone 2] — Doctor post-visit follow-up chat inbox with unread counts and window expiry (SCR-038)
async fn list_doctor_follow_up_threads() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "GET /doctors/me/follow-up-threads",
    }))
}
/// GET /encounters/{id}/follow-up-messages [Milestone 2] — List post-visit follow-up messages + remaining patient message quota & window expiry (SCR-019, SCR-038)
async fn list_follow_up_messages() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "GET /encounters/{id}/follow-up-messages",
    }))
}
/// POST /encounters/{id}/follow-up-messages [Milestone 2] — Send post-visit follow-up message (time/count capped by DB trigger trg_01_follow_up_messages_limits) (SCR-019, SCR-038)
async fn send_follow_up_message() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "POST /encounters/{id}/follow-up-messages",
    }))
}
/// POST /encounters/{id}/follow-up-messages/read [Milestone 2] — Mark unread follow-up messages in encounter thread as read (SCR-038)
async fn mark_follow_up_messages_read() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "POST /encounters/{id}/follow-up-messages/read",
    }))
}
/// POST /video-sessions/{id}/abort [Milestone 2] — Doctor aborts call due to unrecoverable tech failure (InProgress -> Cancelled + auto-refund/reschedule policy) (SCR-031)
async fn abort_video_session_tech_fail() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "POST /video-sessions/{id}/abort",
    }))
}
/// GET /video-sessions/{id}/chat [Milestone 2] — Fetch AEAD-decrypted in-call chat & shared file history (SCR-017, SCR-031)
async fn list_in_call_chat_messages() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "GET /video-sessions/{id}/chat",
    }))
}
/// POST /video-sessions/{id}/chat [Milestone 2] — Send encrypted in-call text message or presigned file attachment (SCR-017, SCR-031)
async fn send_in_call_chat_message() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "POST /video-sessions/{id}/chat",
    }))
}
/// POST /video-sessions/{id}/end [Milestone 2] — Doctor cleanly ends live video session & revokes active LiveKit media tokens (SCR-031)
async fn end_video_session() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "POST /video-sessions/{id}/end",
    }))
}
/// POST /video-sessions/{id}/mode [Milestone 2] — Switch participant or session between Video and AudioOnlyFallback (SCR-017, SCR-031)
async fn switch_video_session_mode() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "POST /video-sessions/{id}/mode",
    }))
}
/// POST /video-sessions/{id}/participants/invite [Milestone 2] — Doctor invites Specialist, Medical Interpreter, or Family Caregiver via scoped token (SCR-031 -> SCR-006)
async fn invite_multi_party_participant() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "POST /video-sessions/{id}/participants/invite",
    }))
}
/// POST /video-sessions/{id}/recording-consent [Milestone 2] — Submit explicit two-party SessionRecording or AIScribe consent; starts recording ONLY when both parties accept (FR-3.5, SCR-017, SCR-031)
async fn submit_recording_consent() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "POST /video-sessions/{id}/recording-consent",
    }))
}
/// POST /video-sessions/{id}/token [Milestone 2] — Mint short-lived (<=15m) DTLS-SRTP LiveKit SFU room token for initial join or reconnect (SCR-017, SCR-031)
async fn mint_live_kit_token() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "POST /video-sessions/{id}/token",
    }))
}
/// GET /waiting-room — Unified role-aware Waiting Room feed (`view=doctor_queue` for SCR-028/030 or `view=nurse_board` for SCR-041)
async fn list_waiting_room(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<WaitingRoomListQuery>,
) -> Result<Json<WaitingRoomListResponse>, ApiError> {
    let data = waiting_room::list_waiting_room(&state, &ctx, q.view, q.branch_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(WaitingRoomListResponse { data }))
}

/// POST /waiting-room/{entryId}/mark-ready — Nurse marks patient ReadyForDoctor and notifies Doctor via WebSocket (SCR-042)
async fn mark_waiting_room_triage_ready(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(entry_id): Path<Uuid>,
) -> Result<Json<WaitingRoomEntryView>, ApiError> {
    let entry = waiting_room::mark_waiting_room_triage_ready(&state, &ctx, entry_id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(entry))
}

/// PATCH /waiting-room/{entryId}/status — Nurse updates waiting room Kanban column status (SCR-041)
async fn update_waiting_room_status(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(entry_id): Path<Uuid>,
    Json(req): Json<UpdateWaitingRoomStatusRequest>,
) -> Result<Json<WaitingRoomEntryView>, ApiError> {
    let entry = waiting_room::update_waiting_room_status(&state, &ctx, entry_id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(entry))
}
