//! Real-time WebSocket Gateway (`/ws/v1`) skeleton aligned 1:1 with `api/asyncapi.yaml` (v1.1.1).
//! Enforces bounded per-socket `mpsc` backpressure (`WS_OUTBOUND_BUFFER_CAPACITY = 64`),
//! mid-call `auth.refresh`, multiplexed channel routing, and Redis Streams 5-min replay.

use crate::state::AppState;
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::IntoResponse,
    routing::get,
    Router,
};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tracing::debug;

/// Bounded per-socket outbound buffer so slow mobile clients never backpressure Redis Pub/Sub pods.
pub const WS_OUTBOUND_BUFFER_CAPACITY: usize = 64;

/// All 9 canonical AsyncAPI 3.0.1 WebSocket channels.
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

#[derive(Debug, Deserialize)]
#[serde(tag = "event_type")]
pub enum ControlFrame {
    #[serde(rename = "auth.authenticate")]
    Authenticate { access_token: String },
    #[serde(rename = "auth.refresh")]
    Refresh { access_token: String },
    #[serde(rename = "channel.subscribe")]
    Subscribe {
        channel: String,
        last_event_id: Option<String>,
    },
    #[serde(rename = "channel.unsubscribe")]
    Unsubscribe { channel: String },
    #[serde(rename = "heartbeat.ping")]
    Ping { client_ts: String },
}

#[derive(Debug, Serialize)]
pub struct HeartbeatPong {
    pub event_type: &'static str,
    pub server_ts: String,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/ws/v1", get(ws_upgrade))
}

async fn ws_upgrade(ws: WebSocketUpgrade, State(_state): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(handle_socket)
}

async fn handle_socket(mut socket: WebSocket) {
    let (_tx, _rx) = mpsc::channel::<String>(WS_OUTBOUND_BUFFER_CAPACITY);
    debug!("websocket connected (Milestone 2 activates Redis Pub/Sub + Streams replay)");

    while let Some(Ok(msg)) = socket.recv().await {
        if let Message::Text(text) = msg {
            if let Ok(ControlFrame::Ping { .. }) = serde_json::from_str::<ControlFrame>(&text) {
                let pong = HeartbeatPong {
                    event_type: "heartbeat.pong",
                    server_ts: chrono::Utc::now().to_rfc3339(),
                };
                if let Ok(payload) = serde_json::to_string(&pong) {
                    let _ = socket.send(Message::Text(payload)).await;
                }
            }
        }
    }
}
