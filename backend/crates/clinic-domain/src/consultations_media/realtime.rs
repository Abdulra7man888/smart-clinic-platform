//! Real-Time WebSocket Channel Addressing, Event Envelopes & Error Codes
//! Aligned 1:1 with `api/asyncapi.yaml` (v1.1.1).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use uuid::Uuid;

/// Canonical AsyncAPI 3.0.0 WebSocket channel address parsed in O(1) without regexes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WsChannel {
    WaitingRoom { appointment_id: Uuid },
    DoctorQueue { doctor_id: Uuid },
    BranchTriageBoard { branch_id: Uuid },
    BranchRoomBoard { branch_id: Uuid },
    VideoSession { session_id: Uuid },
    FollowUpChat { encounter_id: Uuid },
    UserNotifications { user_id: Uuid },
    ClinicComplianceAlerts { clinic_id: Uuid },
}

impl WsChannel {
    /// Parses a wire channel address into a strongly-typed `WsChannel`.
    /// Complexity: O(L) time (single linear split), O(1) extra space.
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        let mut parts = trimmed.split('.');
        let first = parts.next()?;
        let second = parts.next()?;
        let third = parts.next();
        if parts.next().is_some() {
            return None;
        }

        let id = Uuid::parse_str(second).ok()?;
        match (first, third) {
            ("waiting_room", None) => Some(Self::WaitingRoom { appointment_id: id }),
            ("video_session", None) => Some(Self::VideoSession { session_id: id }),
            ("follow_up", None) => Some(Self::FollowUpChat { encounter_id: id }),
            ("doctor", Some("queue")) => Some(Self::DoctorQueue { doctor_id: id }),
            ("branch", Some("triage_board")) => Some(Self::BranchTriageBoard { branch_id: id }),
            ("branch", Some("room_board")) => Some(Self::BranchRoomBoard { branch_id: id }),
            ("user", Some("notifications")) => Some(Self::UserNotifications { user_id: id }),
            ("clinic", Some("compliance_alerts")) => {
                Some(Self::ClinicComplianceAlerts { clinic_id: id })
            }
            _ => None,
        }
    }

    pub fn address(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for WsChannel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WaitingRoom { appointment_id } => write!(f, "waiting_room.{appointment_id}"),
            Self::DoctorQueue { doctor_id } => write!(f, "doctor.{doctor_id}.queue"),
            Self::BranchTriageBoard { branch_id } => write!(f, "branch.{branch_id}.triage_board"),
            Self::BranchRoomBoard { branch_id } => write!(f, "branch.{branch_id}.room_board"),
            Self::VideoSession { session_id } => write!(f, "video_session.{session_id}"),
            Self::FollowUpChat { encounter_id } => write!(f, "follow_up.{encounter_id}"),
            Self::UserNotifications { user_id } => write!(f, "user.{user_id}.notifications"),
            Self::ClinicComplianceAlerts { clinic_id } => {
                write!(f, "clinic.{clinic_id}.compliance_alerts")
            }
        }
    }
}

/// Canonical `EventEnvelopeBase` from `api/asyncapi.yaml` stored in bounded Redis Streams
/// (`MAXLEN ~ 200`, `EXPIRE 300s`) and delivered over multiplexed `/ws/v1`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WsEventEnvelope {
    pub event_id: Uuid,
    pub event_type: String,
    pub timestamp: DateTime<Utc>,
    pub channel: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<Uuid>,
    pub payload: Value,
}

impl WsEventEnvelope {
    pub fn new(
        channel: WsChannel,
        event_type: impl Into<String>,
        correlation_id: Option<Uuid>,
        payload: Value,
    ) -> Self {
        Self {
            event_id: Uuid::now_v7(),
            event_type: event_type.into(),
            timestamp: Utc::now(),
            channel: channel.address(),
            correlation_id,
            payload,
        }
    }
}

/// Canonical `ProtocolError.code` enum aligned 1:1 with `api/asyncapi.yaml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WsErrorCode {
    Unauthorized,
    TokenExpired,
    RebacForbidden,
    ChannelNotFound,
    RateLimited,
    MessageLimitReached,
    WindowExpired,
    InvalidPayload,
}

/// Canonical event type constants matching `api/asyncapi.yaml` message names.
pub mod event_types {
    pub const WAITING_ROOM_QUEUE_UPDATED: &str = "waiting_room.queue_updated";
    pub const WAITING_ROOM_TRIAGE_READINESS_UPDATED: &str = "waiting_room.triage_readiness_updated";
    pub const WAITING_ROOM_PATIENT_ADMITTED: &str = "waiting_room.patient_admitted";
    pub const WAITING_ROOM_ENTRY_CLOSED: &str = "waiting_room.entry_closed";

    pub const DOCTOR_QUEUE_PATIENT_CHECKED_IN: &str = "doctor_queue.patient_checked_in";
    pub const DOCTOR_QUEUE_REORDERED: &str = "doctor_queue.reordered";

    pub const TRIAGE_BOARD_CARD_UPDATED: &str = "triage_board.card_updated";

    pub const ROOM_BOARD_ROOM_STATUS_CHANGED: &str = "room_board.room_status_changed";
    pub const ROOM_BOARD_APPOINTMENT_UPDATED: &str = "room_board.appointment_updated";
    pub const WAITLIST_UPDATED: &str = "waitlist.updated";

    pub const VIDEO_SESSION_STATE_CHANGED: &str = "video_session.state_changed";
    pub const VIDEO_SESSION_PARTICIPANT_UPDATED: &str = "video_session.participant_updated";
    pub const VIDEO_SESSION_RECORDING_CONSENT_REQUESTED: &str =
        "video_session.recording_consent_requested";
    pub const VIDEO_SESSION_RECORDING_STATE_CHANGED: &str = "video_session.recording_state_changed";
    pub const VIDEO_SESSION_CHAT_MESSAGE: &str = "video_session.chat_message";
    pub const VIDEO_SESSION_CHAT_TYPING: &str = "video_session.chat_typing";

    pub const FOLLOW_UP_MESSAGE: &str = "follow_up.message";
    pub const FOLLOW_UP_READ_RECEIPT: &str = "follow_up.read_receipt";

    pub const NOTIFICATION_RECEIVED: &str = "notification.received";
    pub const UNREAD_COUNT_UPDATED: &str = "notification.unread_count_updated";

    pub const COMPLIANCE_BREAK_GLASS_TRIGGERED: &str = "compliance.break_glass_triggered";
    pub const COMPLIANCE_BREAK_GLASS_REVOKED: &str = "compliance.break_glass_revoked";
    pub const COMPLIANCE_BREAK_GLASS_REVIEWED: &str = "compliance.break_glass_reviewed";
    pub const COMPLIANCE_DOCTOR_LICENSE_SUSPENDED: &str = "compliance.doctor_license_suspended";
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ws_channel_round_trips_all_8_data_channels_and_rejects_malformed_inputs() {
        let id = Uuid::now_v7();
        let channels = [
            WsChannel::WaitingRoom { appointment_id: id },
            WsChannel::DoctorQueue { doctor_id: id },
            WsChannel::BranchTriageBoard { branch_id: id },
            WsChannel::BranchRoomBoard { branch_id: id },
            WsChannel::VideoSession { session_id: id },
            WsChannel::FollowUpChat { encounter_id: id },
            WsChannel::UserNotifications { user_id: id },
            WsChannel::ClinicComplianceAlerts { clinic_id: id },
        ];

        for ch in channels {
            let formatted = ch.address();
            assert_eq!(WsChannel::parse(&formatted), Some(ch));
        }

        assert!(WsChannel::parse("ws.control").is_none());
        assert!(WsChannel::parse("waiting_room.not-a-uuid").is_none());
        assert!(WsChannel::parse(&format!("branch.{id}.unknown")).is_none());
        assert!(WsChannel::parse(&format!("waiting_room.{id}.extra")).is_none());
        assert!(WsChannel::parse("").is_none());
    }

    #[test]
    fn ws_event_envelope_embeds_uuidv7_and_channel() {
        let appt_id = Uuid::now_v7();
        let ev = WsEventEnvelope::new(
            WsChannel::WaitingRoom {
                appointment_id: appt_id,
            },
            event_types::WAITING_ROOM_QUEUE_UPDATED,
            None,
            json!({ "status": "Waiting" }),
        );
        assert_eq!(ev.event_id.get_version_num(), 7);
        assert_eq!(ev.channel, format!("waiting_room.{appt_id}"));
        assert_eq!(ev.event_type, "waiting_room.queue_updated");
    }
}
