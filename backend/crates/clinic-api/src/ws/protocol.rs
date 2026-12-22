//! AsyncAPI 3.0.0 (`ws.control`) Wire Protocol Frames & Subprotocol Header Parser.

use chrono::{DateTime, Utc};
use clinic_domain::consultations_media::realtime::WsErrorCode;
use clinic_domain::shared::auth::ActorRole;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Official WebSocket subprotocol identifier advertised by `/ws/v1` (`api/asyncapi.yaml`).
pub const WS_SUBPROTOCOL_V1: &str = "agy.v1";
/// Heartbeat interval advertised in `auth.authenticated` (seconds).
pub const WS_HEARTBEAT_INTERVAL_SECONDS: u64 = 25;
/// First-frame authentication timeout when no `Sec-WebSocket-Protocol` bearer token is supplied.
pub const WS_AUTH_TIMEOUT_SECONDS: u64 = 5;

#[derive(Debug, Deserialize)]
#[serde(tag = "event_type")]
pub enum ControlCommand {
    #[serde(rename = "auth.authenticate")]
    Authenticate {
        access_token: String,
        #[serde(default)]
        clinic_id: Option<Uuid>,
        #[serde(default)]
        patient_profile_id: Option<Uuid>,
    },
    #[serde(rename = "auth.refresh")]
    Refresh { access_token: String },
    #[serde(rename = "channel.subscribe")]
    Subscribe {
        channel: String,
        #[serde(default)]
        last_event_id: Option<String>,
    },
    #[serde(rename = "channel.unsubscribe")]
    Unsubscribe { channel: String },
    #[serde(rename = "heartbeat.ping")]
    Ping {
        #[allow(dead_code)]
        client_ts: String,
    },
}

#[derive(Debug, Serialize)]
pub struct AuthAuthenticatedFrame {
    pub event_type: &'static str,
    pub user_id: Option<Uuid>,
    pub role: ActorRole,
    pub heartbeat_interval_seconds: u64,
    pub token_expires_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct AuthRefreshedFrame {
    pub event_type: &'static str,
    pub token_expires_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct ChannelSubscribedFrame {
    pub event_type: &'static str,
    pub channel: String,
    pub replayed_count: usize,
}

#[derive(Debug, Serialize)]
pub struct HeartbeatPongFrame {
    pub event_type: &'static str,
    pub server_ts: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct ProtocolErrorFrame {
    pub event_type: &'static str,
    pub code: WsErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
}

impl ProtocolErrorFrame {
    pub fn new(code: WsErrorCode, message: impl Into<String>, channel: Option<String>) -> Self {
        Self {
            event_type: "ws.error",
            code,
            message: message.into(),
            channel,
        }
    }
}

/// Parses `Sec-WebSocket-Protocol: agy.v1, bearer.<jwt>` without leaking tokens into query strings.
/// Returns `(selected_subprotocol, optional_bearer_jwt)`.
/// Complexity: O(H) where H is header length, O(1) allocations.
pub fn parse_subprotocol_header(raw: Option<&str>) -> (Option<&'static str>, Option<String>) {
    let Some(header) = raw else {
        return (None, None);
    };
    let mut has_v1 = false;
    let mut bearer_token = None;

    for token in header.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if token == WS_SUBPROTOCOL_V1 {
            has_v1 = true;
        } else if let Some(jwt) = token.strip_prefix("bearer.") {
            if !jwt.is_empty() {
                bearer_token = Some(jwt.to_string());
            }
        }
    }

    (has_v1.then_some(WS_SUBPROTOCOL_V1), bearer_token)
}

/// Rejects query-string token leakage (`?token=...`, `?access_token=...`, `?jwt=...`).
pub fn query_contains_forbidden_token(query: Option<&str>) -> bool {
    let Some(q) = query else {
        return false;
    };
    q.split('&').any(|pair| {
        let key = pair.split('=').next().unwrap_or_default();
        matches!(
            key.to_ascii_lowercase().as_str(),
            "token" | "access_token" | "jwt" | "bearer" | "authorization"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subprotocol_parser_extracts_agy_v1_and_bearer_jwt() {
        let (proto, tok) =
            parse_subprotocol_header(Some("agy.v1, bearer.eyJhbGciOiJFZERTQSJ9.abc"));
        assert_eq!(proto, Some("agy.v1"));
        assert_eq!(tok.as_deref(), Some("eyJhbGciOiJFZERTQSJ9.abc"));

        let (proto_only, no_tok) = parse_subprotocol_header(Some("agy.v1"));
        assert_eq!(proto_only, Some("agy.v1"));
        assert!(no_tok.is_none());

        let (none_proto, none_tok) = parse_subprotocol_header(None);
        assert!(none_proto.is_none());
        assert!(none_tok.is_none());
    }

    #[test]
    fn forbidden_query_tokens_are_detected() {
        assert!(query_contains_forbidden_token(Some("token=abc")));
        assert!(query_contains_forbidden_token(Some(
            "foo=1&access_token=xyz"
        )));
        assert!(query_contains_forbidden_token(Some("JWT=123")));
        assert!(!query_contains_forbidden_token(Some("clinic_id=123")));
        assert!(!query_contains_forbidden_token(None));
    }

    #[test]
    fn control_commands_deserialize_canonical_asyncapi_shapes() {
        let auth: ControlCommand =
            serde_json::from_str(r#"{"event_type":"auth.authenticate","access_token":"tok123"}"#)
                .unwrap();
        assert!(matches!(auth, ControlCommand::Authenticate { .. }));

        let refresh: ControlCommand =
            serde_json::from_str(r#"{"event_type":"auth.refresh","access_token":"tok456"}"#)
                .unwrap();
        assert!(matches!(refresh, ControlCommand::Refresh { .. }));

        let sub: ControlCommand = serde_json::from_str(
            r#"{"event_type":"channel.subscribe","channel":"waiting_room.00000000-0000-0000-0000-000000000000","last_event_id":null}"#,
        )
        .unwrap();
        assert!(matches!(sub, ControlCommand::Subscribe { .. }));
    }
}
