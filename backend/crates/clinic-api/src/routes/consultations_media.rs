//! Route skeleton for `consultations_media` — generated 1:1 from `api/openapi.yaml`.
//! Every OpenAPI operation is pre-registered so no endpoint is missed across Milestones 1–4.

use crate::{
    error::ApiError,
    middleware::auth::{AuthContext, VideoAuthContext},
    services::{
        async_consultations, follow_up, guest_invites, video_chat, video_session_termination,
        video_sessions, waiting_room,
    },
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, patch, post},
    Json, Router,
};
use clinic_domain::consultations_media::{
    async_visits::{
        AsyncConsultationStatus, AsyncConsultationView, CreateAsyncConsultationRequest,
        RespondAsyncConsultationRequest,
    },
    follow_up::{
        FollowUpMessageView, FollowUpMessagesListResponse, FollowUpThreadSummaryView,
        SendFollowUpMessageRequest,
    },
    video::{
        AbortVideoSessionRequest, ChatMessageView, InviteParticipantRequest,
        InviteParticipantResponse, SendChatMessageRequest, SubmitRecordingConsentRequest,
        SwitchSessionModeRequest,
    },
    waiting_room::{
        LiveKitJoinCredentialsView, UpdateWaitingRoomStatusRequest, VideoSessionView,
        WaitingRoomQueueItemView, WaitingRoomViewKind,
    },
};
use clinic_domain::scheduling::models::WaitingRoomEntryView;
use clinic_domain::shared::pagination::CursorPageMeta;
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

#[derive(Debug, Deserialize)]
struct ChatListQuery {
    cursor: Option<Uuid>,
    limit: Option<i64>,
}

#[derive(Debug, Serialize)]
struct ChatListResponse {
    data: Vec<ChatMessageView>,
    meta: CursorPageMeta,
}

#[derive(Debug, Deserialize)]
struct AsyncConsultationsQuery {
    assigned_to: Option<String>,
    status: Option<AsyncConsultationStatus>,
    cursor: Option<Uuid>,
    limit: Option<i64>,
}

#[derive(Debug, Serialize)]
struct AsyncConsultationsListResponse {
    data: Vec<AsyncConsultationView>,
    meta: CursorPageMeta,
}

#[derive(Debug, Serialize)]
struct FollowUpThreadsListResponse {
    data: Vec<FollowUpThreadSummaryView>,
    meta: CursorPageMeta,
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
/// GET /async-consultations — List store-and-forward E-Visits for Patient or Doctor queue (SCR-018, SCR-035)
async fn list_async_consultations(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<AsyncConsultationsQuery>,
) -> Result<Json<AsyncConsultationsListResponse>, ApiError> {
    let (data, meta) = async_consultations::list_async_consultations(
        &state,
        &ctx,
        q.assigned_to.as_deref(),
        q.status,
        q.cursor,
        q.limit,
    )
    .await
    .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(AsyncConsultationsListResponse { data, meta }))
}

/// POST /async-consultations — Patient submits asynchronous E-Visit with symptoms and uploaded photos (SCR-018)
async fn submit_async_consultation(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<CreateAsyncConsultationRequest>,
) -> Result<(StatusCode, Json<AsyncConsultationView>), ApiError> {
    let created = async_consultations::submit_async_consultation(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// GET /async-consultations/{id} — View Async E-Visit details, photos, and doctor response (SCR-018, SCR-035)
async fn get_async_consultation(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<AsyncConsultationView>, ApiError> {
    let item = async_consultations::get_async_consultation(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(item))
}

/// POST /async-consultations/{id}/cancel — Cancel pending Async E-Visit before clinical completion (SCR-018)
async fn cancel_async_consultation(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<AsyncConsultationView>, ApiError> {
    let cancelled = async_consultations::cancel_async_consultation(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(cancelled))
}

/// POST /async-consultations/{id}/respond — Doctor responds to Async E-Visit and creates/links Encounter (SCR-035)
async fn respond_async_consultation(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<RespondAsyncConsultationRequest>,
) -> Result<Json<AsyncConsultationView>, ApiError> {
    let updated = async_consultations::respond_async_consultation(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(updated))
}

/// GET /doctors/me/follow-up-threads — Doctor post-visit follow-up chat inbox with unread counts and window expiry (SCR-038)
async fn list_doctor_follow_up_threads(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<ChatListQuery>,
) -> Result<Json<FollowUpThreadsListResponse>, ApiError> {
    let (data, meta) = follow_up::list_doctor_follow_up_threads(&state, &ctx, q.cursor, q.limit)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(FollowUpThreadsListResponse { data, meta }))
}

/// GET /encounters/{id}/follow-up-messages — List post-visit follow-up messages + remaining patient message quota & window expiry (SCR-019, SCR-038)
async fn list_follow_up_messages(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Query(q): Query<ChatListQuery>,
) -> Result<Json<FollowUpMessagesListResponse>, ApiError> {
    let resp = follow_up::list_follow_up_messages(&state, &ctx, id, q.cursor, q.limit)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

/// POST /encounters/{id}/follow-up-messages — Send post-visit follow-up message (time/count capped by DB trigger trg_01_follow_up_messages_limits) (SCR-019, SCR-038)
async fn send_follow_up_message(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<SendFollowUpMessageRequest>,
) -> Result<(StatusCode, Json<FollowUpMessageView>), ApiError> {
    let msg = follow_up::send_follow_up_message(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(msg)))
}

/// POST /encounters/{id}/follow-up-messages/read — Mark unread follow-up messages in encounter thread as read (SCR-038)
async fn mark_follow_up_messages_read(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    follow_up::mark_follow_up_messages_read(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(StatusCode::NO_CONTENT)
}
/// POST /video-sessions/{id}/abort — Doctor aborts call due to unrecoverable tech failure (InProgress -> Cancelled + auto-refund/reschedule policy) (SCR-031)
async fn abort_video_session_tech_fail(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<AbortVideoSessionRequest>,
) -> Result<Json<VideoSessionView>, ApiError> {
    let session = video_session_termination::abort_session(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(session))
}

/// GET /video-sessions/{id}/chat — Fetch AEAD-decrypted in-call chat & shared file history (SCR-017, SCR-031)
async fn list_in_call_chat_messages(
    State(state): State<AppState>,
    VideoAuthContext(ctx): VideoAuthContext,
    Path(id): Path<Uuid>,
    Query(q): Query<ChatListQuery>,
) -> Result<Json<ChatListResponse>, ApiError> {
    let (data, meta) = video_chat::list_chat_messages(&state, &ctx, id, q.cursor, q.limit)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ChatListResponse { data, meta }))
}

/// POST /video-sessions/{id}/chat — Send encrypted in-call text message or presigned file attachment (SCR-017, SCR-031)
async fn send_in_call_chat_message(
    State(state): State<AppState>,
    VideoAuthContext(ctx): VideoAuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<SendChatMessageRequest>,
) -> Result<(StatusCode, Json<ChatMessageView>), ApiError> {
    let msg = video_chat::send_chat_message(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(msg)))
}

/// POST /video-sessions/{id}/end — Doctor cleanly ends live video session & revokes active LiveKit media tokens (SCR-031)
async fn end_video_session(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<VideoSessionView>, ApiError> {
    let session = video_session_termination::end_session(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(session))
}

/// POST /video-sessions/{id}/mode — Switch participant or session between Video and AudioOnlyFallback (SCR-017, SCR-031)
async fn switch_video_session_mode(
    State(state): State<AppState>,
    VideoAuthContext(ctx): VideoAuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<SwitchSessionModeRequest>,
) -> Result<Json<VideoSessionView>, ApiError> {
    let session = video_sessions::switch_mode(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(session))
}

/// POST /video-sessions/{id}/participants/invite — Doctor invites Specialist, Medical Interpreter, or Family Caregiver via scoped token (SCR-031 -> SCR-006)
async fn invite_multi_party_participant(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<InviteParticipantRequest>,
) -> Result<(StatusCode, Json<InviteParticipantResponse>), ApiError> {
    let resp = guest_invites::invite_participant(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(resp)))
}

/// POST /video-sessions/{id}/recording-consent — Submit explicit two-party SessionRecording or AIScribe consent; starts recording ONLY when both parties accept (FR-3.5, SCR-017, SCR-031)
async fn submit_recording_consent(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<SubmitRecordingConsentRequest>,
) -> Result<Json<VideoSessionView>, ApiError> {
    let session = video_sessions::submit_recording_consent(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(session))
}

/// POST /video-sessions/{id}/token — Mint short-lived (<=15m) DTLS-SRTP LiveKit SFU room token for initial join or reconnect (SCR-017, SCR-031)
async fn mint_live_kit_token(
    State(state): State<AppState>,
    VideoAuthContext(ctx): VideoAuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<LiveKitJoinCredentialsView>, ApiError> {
    let creds = video_sessions::mint_token(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(creds))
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
