//! Multiplexed Real-Time WebSocket Gateway (`/ws/v1`) aligned 1:1 with `api/asyncapi.yaml` (v1.1.1).
//!
//! Security & Backpressure Invariants:
//! 1. Zero tokens in query strings (rejects `?token=` / `?access_token=` at upgrade time).
//! 2. Authenticates via `Sec-WebSocket-Protocol: agy.v1, bearer.<jwt>` OR first-frame `auth.authenticate`
//!    within `WS_AUTH_TIMEOUT_SECONDS` (5 seconds).
//! 3. Supports mid-call `auth.refresh` without dropping active channel subscriptions.
//! 4. Enforces strict per-channel RBAC/ReBAC on every `channel.subscribe`.
//! 5. Replays missed events via bounded 5-minute Redis Streams (`last_event_id` UUIDv7 cursor).
//! 6. Enforces bounded per-socket `mpsc(64)` backpressure (`WS_OUTBOUND_BUFFER_CAPACITY = 64`):
//!    slow clients that overflow the buffer are cleanly disconnected so they reconnect and replay.

pub mod authz;
pub mod follow_up_commands;
pub mod protocol;
pub mod video_commands;

use crate::state::AppState;
use crate::ws::authz::{authenticate_ws_token, authorize_channel_subscription, WsAuthState};
use crate::ws::protocol::{
    parse_subprotocol_header, query_contains_forbidden_token, AuthAuthenticatedFrame,
    AuthRefreshedFrame, ChannelSubscribedFrame, ControlCommand, HeartbeatPongFrame,
    ProtocolErrorFrame, WS_AUTH_TIMEOUT_SECONDS, WS_HEARTBEAT_INTERVAL_SECONDS,
};
use axum::{
    extract::{
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
        State,
    },
    http::{header, HeaderMap, StatusCode, Uri},
    response::IntoResponse,
    routing::get,
    Router,
};
use chrono::Utc;
use clinic_domain::consultations_media::realtime::{WsChannel, WsErrorCode};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, mpsc, Notify};
use tokio::task::JoinHandle;
use tracing::{debug, warn};
use uuid::Uuid;

/// Bounded per-socket outbound buffer so slow mobile clients never backpressure Redis Pub/Sub pods.
pub const WS_OUTBOUND_BUFFER_CAPACITY: usize = 64;
/// Maximum multiplexed channel subscriptions per single WebSocket connection.
const MAX_SUBSCRIPTIONS_PER_SOCKET: usize = 32;

/// All 9 canonical AsyncAPI 3.0.0 WebSocket channels.
pub mod channels {
    pub const WS_CONTROL: &str = "ws.control";
    pub const WAITING_ROOM: &str = "waiting_room.{appointmentId}";
    pub const DOCTOR_QUEUE: &str = "doctor.{doctorId}.queue";
    pub const BRANCH_TRIAGE_BOARD: &str = "branch.{branchId}.triage_board";
    pub const BRANCH_ROOM_BOARD: &str = "branch.{branchId}.room_board";
    pub const VIDEO_SESSION: &str = "video_session.{sessionId}";
    pub const FOLLOW_UP_CHAT: &str = "follow_up.{encounterId}";
    pub const USER_NOTIFICATIONS: &str = "user.{userId}.notifications";
    pub const CLINIC_COMPLIANCE_ALERTS: &str = "clinic.{clinicId}.compliance_alerts";

    pub const ALL_CHANNELS: [&str; 9] = [
        WS_CONTROL,
        WAITING_ROOM,
        DOCTOR_QUEUE,
        BRANCH_TRIAGE_BOARD,
        BRANCH_ROOM_BOARD,
        VIDEO_SESSION,
        FOLLOW_UP_CHAT,
        USER_NOTIFICATIONS,
        CLINIC_COMPLIANCE_ALERTS,
    ];
}

pub fn router() -> Router<AppState> {
    Router::new().route("/ws/v1", get(ws_upgrade))
}

async fn ws_upgrade(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    if query_contains_forbidden_token(uri.query()) {
        return (
            StatusCode::BAD_REQUEST,
            "Access tokens are forbidden in WebSocket query strings; use Sec-WebSocket-Protocol or auth.authenticate",
        )
            .into_response();
    }

    let raw_proto = headers
        .get(header::SEC_WEBSOCKET_PROTOCOL)
        .and_then(|v| v.to_str().ok());
    let (selected_proto, initial_bearer) = parse_subprotocol_header(raw_proto);

    let ws = match selected_proto {
        Some(proto) => ws.protocols([proto]),
        None => ws,
    };

    ws.on_upgrade(move |socket| handle_socket(socket, state, initial_bearer))
        .into_response()
}

async fn handle_socket(mut socket: WebSocket, state: AppState, initial_bearer: Option<String>) {
    // 1. Authenticate via Sec-WebSocket-Protocol if supplied, else wait up to 5s for auth.authenticate.
    let mut auth = if let Some(tok) = initial_bearer {
        match authenticate_ws_token(&state, &tok, None, None).await {
            Ok(st) => {
                if send_authenticated(&mut socket, &st).await.is_err() {
                    return;
                }
                st
            }
            Err(err) => {
                let _ = send_error_direct(&mut socket, err.code, err.message, None).await;
                let _ = socket.close().await;
                return;
            }
        }
    } else {
        match wait_for_initial_auth(&mut socket, &state).await {
            Some(st) => {
                if send_authenticated(&mut socket, &st).await.is_err() {
                    return;
                }
                st
            }
            None => {
                let _ = socket.close().await;
                return;
            }
        }
    };

    // Bounded per-socket outbound queue (`WS_OUTBOUND_BUFFER_CAPACITY = 64`)
    let (out_tx, mut out_rx) = mpsc::channel::<String>(WS_OUTBOUND_BUFFER_CAPACITY);
    let backpressure_close = Arc::new(Notify::new());
    let mut subscriptions: HashMap<String, JoinHandle<()>> = HashMap::new();
    let mut expiry_check = tokio::time::interval(Duration::from_secs(15));
    expiry_check.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    debug!(user_id = ?auth.ctx.user_id, role = ?auth.role, "ws client authenticated");

    loop {
        tokio::select! {
            _ = backpressure_close.notified() => {
                let _ = socket.send(Message::Close(Some(CloseFrame {
                    code: 4429,
                    reason: "BACKPRESSURE_DISCONNECT".into(),
                }))).await;
                break;
            }
            _ = expiry_check.tick() => {
                if Utc::now() >= auth.token_expires_at {
                    let _ = send_error_direct(&mut socket, WsErrorCode::TokenExpired, "Access token expired; send auth.refresh before expiry", None).await;
                    let _ = socket.send(Message::Close(Some(CloseFrame {
                        code: 4401,
                        reason: "TOKEN_EXPIRED".into(),
                    }))).await;
                    break;
                }
            }
            outbound = out_rx.recv() => {
                let Some(text) = outbound else { break; };
                if socket.send(Message::Text(text)).await.is_err() {
                    break;
                }
            }
            inbound = socket.recv() => {
                match inbound {
                    Some(Ok(Message::Text(text))) => {
                        if !handle_control_text(&state, &mut auth, &out_tx, &backpressure_close, &mut subscriptions, &text).await {
                            while let Ok(pending) = out_rx.try_recv() {
                                let _ = socket.send(Message::Text(pending)).await;
                            }
                            let _ = socket.close().await;
                            break;
                        }
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        if socket.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(err)) => {
                        debug!(error = %err, "ws socket read error");
                        break;
                    }
                }
            }
        }
    }

    for (_, handle) in subscriptions.drain() {
        handle.abort();
    }
}

async fn wait_for_initial_auth(socket: &mut WebSocket, state: &AppState) -> Option<WsAuthState> {
    let deadline = tokio::time::sleep(Duration::from_secs(WS_AUTH_TIMEOUT_SECONDS));
    tokio::pin!(deadline);

    loop {
        tokio::select! {
            _ = &mut deadline => {
                let _ = send_error_direct(
                    socket,
                    WsErrorCode::Unauthorized,
                    "Authentication timeout: send auth.authenticate within 5 seconds",
                    None,
                ).await;
                return None;
            }
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        match serde_json::from_str::<ControlCommand>(&text) {
                            Ok(ControlCommand::Authenticate { access_token, clinic_id, patient_profile_id }) => {
                                match authenticate_ws_token(state, &access_token, clinic_id, patient_profile_id).await {
                                    Ok(st) => return Some(st),
                                    Err(err) => {
                                        let _ = send_error_direct(socket, err.code, err.message, None).await;
                                        return None;
                                    }
                                }
                            }
                            Ok(ControlCommand::Ping { .. }) => {
                                let pong = HeartbeatPongFrame {
                                    event_type: "heartbeat.pong",
                                    server_ts: Utc::now(),
                                };
                                if let Ok(s) = serde_json::to_string(&pong) {
                                    let _ = socket.send(Message::Text(s)).await;
                                }
                            }
                            _ => {
                                let _ = send_error_direct(
                                    socket,
                                    WsErrorCode::Unauthorized,
                                    "First frame must be auth.authenticate",
                                    None,
                                ).await;
                                return None;
                            }
                        }
                    }
                    Some(Ok(Message::Ping(p))) => {
                        let _ = socket.send(Message::Pong(p)).await;
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return None,
                    Some(Ok(_)) => {}
                }
            }
        }
    }
}

async fn handle_control_text(
    state: &AppState,
    auth: &mut WsAuthState,
    out_tx: &mpsc::Sender<String>,
    backpressure_close: &Arc<Notify>,
    subscriptions: &mut HashMap<String, JoinHandle<()>>,
    raw: &str,
) -> bool {
    if let Some(keep_open) =
        video_commands::try_handle_video_command(state, auth, out_tx, subscriptions, raw).await
    {
        return keep_open;
    }
    if let Some(keep_open) =
        follow_up_commands::try_handle_follow_up_command(state, auth, out_tx, subscriptions, raw)
            .await
    {
        return keep_open;
    }

    let cmd = match serde_json::from_str::<ControlCommand>(raw) {
        Ok(c) => c,
        Err(_) => {
            return try_enqueue_json(
                out_tx,
                &ProtocolErrorFrame::new(
                    WsErrorCode::InvalidPayload,
                    "Malformed control frame",
                    None,
                ),
            );
        }
    };

    match cmd {
        ControlCommand::Ping { .. } => try_enqueue_json(
            out_tx,
            &HeartbeatPongFrame {
                event_type: "heartbeat.pong",
                server_ts: Utc::now(),
            },
        ),

        ControlCommand::Authenticate {
            access_token,
            clinic_id,
            patient_profile_id,
        } => match authenticate_ws_token(state, &access_token, clinic_id, patient_profile_id).await
        {
            Ok(updated) => {
                *auth = updated;
                try_enqueue_json(
                    out_tx,
                    &AuthAuthenticatedFrame {
                        event_type: "auth.authenticated",
                        user_id: auth.ctx.user_id,
                        role: auth.role,
                        heartbeat_interval_seconds: WS_HEARTBEAT_INTERVAL_SECONDS,
                        token_expires_at: auth.token_expires_at,
                    },
                )
            }
            Err(err) => try_enqueue_json(
                out_tx,
                &ProtocolErrorFrame::new(err.code, err.message, None),
            ),
        },

        ControlCommand::Refresh { access_token } => {
            let current_clinic = auth.ctx.clinic_id;
            let current_patient = auth.ctx.patient_id;
            match authenticate_ws_token(state, &access_token, current_clinic, current_patient).await
            {
                Ok(refreshed) => {
                    if refreshed.ctx.user_id != auth.ctx.user_id
                        || refreshed.ctx.participant_id != auth.ctx.participant_id
                        || refreshed.ctx.video_session_id != auth.ctx.video_session_id
                    {
                        let _ = try_enqueue_json(
                            out_tx,
                            &ProtocolErrorFrame::new(
                                WsErrorCode::Unauthorized,
                                "Refreshed token subject does not match authenticated socket user",
                                None,
                            ),
                        );
                        return false;
                    }
                    *auth = refreshed;
                    try_enqueue_json(
                        out_tx,
                        &AuthRefreshedFrame {
                            event_type: "auth.refreshed",
                            token_expires_at: auth.token_expires_at,
                        },
                    )
                }
                Err(err) => {
                    let _ = try_enqueue_json(
                        out_tx,
                        &ProtocolErrorFrame::new(err.code, err.message, None),
                    );
                    false
                }
            }
        }

        ControlCommand::Subscribe {
            channel,
            last_event_id,
        } => {
            let Some(parsed_channel) = WsChannel::parse(&channel) else {
                return try_enqueue_json(
                    out_tx,
                    &ProtocolErrorFrame::new(
                        WsErrorCode::ChannelNotFound,
                        "Unknown or malformed WebSocket channel address",
                        Some(channel),
                    ),
                );
            };

            if let Err(err) = authorize_channel_subscription(state, auth, parsed_channel).await {
                return try_enqueue_json(
                    out_tx,
                    &ProtocolErrorFrame::new(err.code, err.message, Some(channel)),
                );
            }

            if !subscriptions.contains_key(&channel)
                && subscriptions.len() >= MAX_SUBSCRIPTIONS_PER_SOCKET
            {
                return try_enqueue_json(
                    out_tx,
                    &ProtocolErrorFrame::new(
                        WsErrorCode::RateLimited,
                        "Maximum concurrent channel subscriptions reached for this socket",
                        Some(channel),
                    ),
                );
            }

            // Subscribe BEFORE replay so zero live events slip between stream read and live stream.
            let mut rx = state.realtime.subscribe(&channel);
            let mut replayed_count = 0usize;
            let mut max_replayed_id: Option<Uuid> = None;

            if let Some(raw_id) = last_event_id.as_deref().filter(|s| !s.trim().is_empty()) {
                let Ok(cursor) = Uuid::parse_str(raw_id.trim()) else {
                    return try_enqueue_json(
                        out_tx,
                        &ProtocolErrorFrame::new(
                            WsErrorCode::InvalidPayload,
                            "last_event_id must be a valid UUIDv7",
                            Some(channel),
                        ),
                    );
                };
                let missed = state.realtime.replay_since(&channel, cursor).await;
                replayed_count = missed.len();
                for ev in missed {
                    max_replayed_id = Some(ev.event_id);
                    if !try_enqueue_json(out_tx, &ev) {
                        return false;
                    }
                }
            }

            if let Some(old) = subscriptions.remove(&channel) {
                old.abort();
            }

            let tx_clone = out_tx.clone();
            let bp_notify = backpressure_close.clone();
            let ch_name = channel.clone();
            let handle = tokio::spawn(async move {
                loop {
                    match rx.recv().await {
                        Ok(ev) => {
                            if max_replayed_id.is_some_and(|mid| ev.event_id <= mid) {
                                continue;
                            }
                            if let Ok(json_str) = serde_json::to_string(&ev) {
                                match tx_clone.try_send(json_str) {
                                    Ok(()) => {}
                                    Err(mpsc::error::TrySendError::Full(_)) => {
                                        warn!(channel = %ch_name, "ws outbound buffer full (64); disconnecting slow client");
                                        bp_notify.notify_one();
                                        break;
                                    }
                                    Err(mpsc::error::TrySendError::Closed(_)) => break,
                                }
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(n)) => {
                            warn!(channel = %ch_name, skipped = n, "ws subscriber lagged behind channel hub");
                        }
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
            subscriptions.insert(channel.clone(), handle);

            try_enqueue_json(
                out_tx,
                &ChannelSubscribedFrame {
                    event_type: "channel.subscribed",
                    channel,
                    replayed_count,
                },
            )
        }

        ControlCommand::Unsubscribe { channel } => {
            if let Some(handle) = subscriptions.remove(&channel) {
                handle.abort();
            }
            true
        }
    }
}

fn try_enqueue_json<T: serde::Serialize>(out_tx: &mpsc::Sender<String>, msg: &T) -> bool {
    let Ok(payload) = serde_json::to_string(msg) else {
        return true;
    };
    out_tx.try_send(payload).is_ok()
}

async fn send_authenticated(socket: &mut WebSocket, auth: &WsAuthState) -> Result<(), ()> {
    let frame = AuthAuthenticatedFrame {
        event_type: "auth.authenticated",
        user_id: auth.ctx.user_id,
        role: auth.role,
        heartbeat_interval_seconds: WS_HEARTBEAT_INTERVAL_SECONDS,
        token_expires_at: auth.token_expires_at,
    };
    let text = serde_json::to_string(&frame).map_err(|_| ())?;
    socket.send(Message::Text(text)).await.map_err(|_| ())
}

async fn send_error_direct(
    socket: &mut WebSocket,
    code: WsErrorCode,
    message: impl Into<String>,
    channel: Option<String>,
) -> Result<(), ()> {
    let frame = ProtocolErrorFrame::new(code, message, channel);
    let text = serde_json::to_string(&frame).map_err(|_| ())?;
    socket.send(Message::Text(text)).await.map_err(|_| ())
}
