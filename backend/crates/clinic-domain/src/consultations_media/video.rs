//! LiveKit WebRTC Video/Audio Session FSM, Two-Party Recording Consent Policy,
//! Multi-Party Guest Invite Models, In-Call Chat DTOs & Webhook Contracts (`M2-S3`).

use crate::consultations_media::waiting_room::VideoSessionStatus;
use crate::shared::error::DomainError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use uuid::Uuid;

/// Hard upper bound for LiveKit SFU room tokens per FR-3.2 / AD-14 (`<= 15 minutes`).
pub const MAX_LIVEKIT_TOKEN_TTL_SECONDS: u64 = 900;
/// Default guest invite TTL in minutes (`POST /video-sessions/{id}/participants/invite`).
pub const DEFAULT_GUEST_INVITE_EXPIRES_MINUTES: i64 = 30;
/// Maximum UTF-8 character length of an in-call chat text message.
pub const MAX_CHAT_BODY_CHARS: usize = 4_000;

/// Canonical `participant_role` enum aligned 1:1 with PostgreSQL `0001_extensions_helpers_and_enums.sql`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ParticipantRole {
    Patient,
    Doctor,
    Specialist,
    Interpreter,
    Caregiver,
}

impl ParticipantRole {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Patient => "Patient",
            Self::Doctor => "Doctor",
            Self::Specialist => "Specialist",
            Self::Interpreter => "Interpreter",
            Self::Caregiver => "Caregiver",
        }
    }

    /// Roles permitted for multi-party guest invites (`SCR-031 -> SCR-006`).
    pub fn is_invitable_guest_role(self) -> bool {
        matches!(self, Self::Specialist | Self::Interpreter | Self::Caregiver)
    }
}

impl FromStr for ParticipantRole {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Patient" => Ok(Self::Patient),
            "Doctor" => Ok(Self::Doctor),
            "Specialist" => Ok(Self::Specialist),
            "Interpreter" => Ok(Self::Interpreter),
            "Caregiver" => Ok(Self::Caregiver),
            _ => Err(DomainError::validation_field(
                "participant_role",
                "INVALID_PARTICIPANT_ROLE",
                "participant_role must be Patient, Doctor, Specialist, Interpreter, or Caregiver",
            )),
        }
    }
}

/// Media connection mode for a session participant (`Video` or `AudioOnly`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConnectionMode {
    #[default]
    Video,
    AudioOnly,
}

impl ConnectionMode {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Video => "Video",
            Self::AudioOnly => "AudioOnly",
        }
    }
}

impl FromStr for ConnectionMode {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Video" => Ok(Self::Video),
            "AudioOnly" => Ok(Self::AudioOnly),
            _ => Err(DomainError::validation_field(
                "connection_mode",
                "INVALID_CONNECTION_MODE",
                "connection_mode must be Video or AudioOnly",
            )),
        }
    }
}

/// Canonical `chat_message_type` enum aligned 1:1 with PostgreSQL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChatMessageType {
    Text,
    File,
    System,
}

impl ChatMessageType {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::File => "File",
            Self::System => "System",
        }
    }
}

impl FromStr for ChatMessageType {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Text" => Ok(Self::Text),
            "File" => Ok(Self::File),
            "System" => Ok(Self::System),
            _ => Err(DomainError::validation_field(
                "message_type",
                "INVALID_CHAT_MESSAGE_TYPE",
                "message_type must be Text, File, or System",
            )),
        }
    }
}

/// Two-party in-call recording / AI Scribe consent target (`FR-3.5`, `FR-7.3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RecordingConsentType {
    SessionRecording,
    AIScribe,
}

impl RecordingConsentType {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::SessionRecording => "SessionRecording",
            Self::AIScribe => "AIScribe",
        }
    }
}

/// Resolution policy selected when a Doctor aborts a session due to technical failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AbortResolutionPolicy {
    AutoRefund,
    PriorityReschedule,
}

impl AbortResolutionPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AutoRefund => "AutoRefund",
            Self::PriorityReschedule => "PriorityReschedule",
        }
    }
}

/// Explicit Finite State Machine transitions for `VideoSessionStatus`.
/// Terminal states (`Ended`, `AbortedTechFail`) reject all outbound mutations.
pub fn transition_video_session_status(
    current: VideoSessionStatus,
    next: VideoSessionStatus,
) -> Result<VideoSessionStatus, DomainError> {
    if current == next {
        return Ok(next);
    }
    let allowed = match current {
        VideoSessionStatus::Initializing => matches!(
            next,
            VideoSessionStatus::Active
                | VideoSessionStatus::Reconnecting
                | VideoSessionStatus::AudioOnlyFallback
                | VideoSessionStatus::Ended
                | VideoSessionStatus::AbortedTechFail
        ),
        VideoSessionStatus::Active
        | VideoSessionStatus::Reconnecting
        | VideoSessionStatus::AudioOnlyFallback => matches!(
            next,
            VideoSessionStatus::Active
                | VideoSessionStatus::Reconnecting
                | VideoSessionStatus::AudioOnlyFallback
                | VideoSessionStatus::Ended
                | VideoSessionStatus::AbortedTechFail
        ),
        VideoSessionStatus::Ended | VideoSessionStatus::AbortedTechFail => false,
    };

    if allowed {
        Ok(next)
    } else {
        Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Cannot transition video session from {} to {}",
                current.as_pg_str(),
                next.as_pg_str()
            ),
            internal_detail: format!(
                "video_session fsm rejected {} -> {}",
                current.as_pg_str(),
                next.as_pg_str()
            ),
        })
    }
}

pub fn is_video_session_terminal(status: VideoSessionStatus) -> bool {
    matches!(
        status,
        VideoSessionStatus::Ended | VideoSessionStatus::AbortedTechFail
    )
}

/// Pure two-party recording consent evaluator (`FR-3.5`).
/// Recording is enabled ONLY when both distinct Patient and Doctor ConsentRecord IDs are present.
pub fn evaluate_two_party_recording_enabled(
    patient_consent_id: Option<Uuid>,
    doctor_consent_id: Option<Uuid>,
) -> bool {
    match (patient_consent_id, doctor_consent_id) {
        (Some(p), Some(d)) => p != d,
        _ => false,
    }
}

/// Extracts the Clinic UUID from canonical LiveKit room names formatted as
/// `clinic-<clinic_uuid>-appt-<appt_uuid>` in O(1) time and O(1) space.
pub fn parse_clinic_id_from_room_name(room_name: &str) -> Option<Uuid> {
    let rest = room_name.strip_prefix("clinic-")?;
    if rest.len() < 36 {
        return None;
    }
    Uuid::parse_str(&rest[..36]).ok()
}

/// Validates that an in-call chat attachment S3 storage key belongs strictly to the active
/// clinic's ClamAV-promoted `clinical/<clinic_id>/` prefix with zero path traversal.
/// Complexity: O(L) time, O(1) extra space.
pub fn validate_chat_attachment_storage_key(
    storage_key: &str,
    clinic_id: Uuid,
) -> Result<(), DomainError> {
    let trimmed = storage_key.trim();
    let expected_prefix = format!("clinical/{clinic_id}/");
    if !trimmed.starts_with(&expected_prefix)
        || trimmed.len() <= expected_prefix.len()
        || trimmed.contains("..")
        || trimmed.contains('\\')
        || trimmed.chars().any(char::is_control)
    {
        return Err(DomainError::validation_field(
            "attachment_storage_key",
            "INVALID_ATTACHMENT_STORAGE_KEY",
            "Chat attachment must reference a scanned clinical object scoped to this clinic",
        ));
    }
    Ok(())
}

/// Canonical bilingual EN/AR guest privacy notice displayed on `SCR-006`.
pub fn guest_privacy_notices(clinic_name: &str, role: ParticipantRole) -> (String, String) {
    let en = format!(
        "You have been invited as a **{role_str}** to a single encrypted telemedicine consultation at **{clinic_name}**. \
         Your access is strictly scoped to this live session only — you cannot view past medical records, prescriptions, or lab results. \
         By joining, you agree to keep all clinical information discussed confidential under Saudi PDPL and medical privacy standards.",
        role_str = role.as_pg_str()
    );
    let role_ar = match role {
        ParticipantRole::Specialist => "طبيب استشاري مشارك",
        ParticipantRole::Interpreter => "مترجم طبي",
        ParticipantRole::Caregiver => "مرافق عائلي",
        ParticipantRole::Doctor => "طبيب",
        ParticipantRole::Patient => "مريض",
    };
    let ar = format!(
        "تمت دعوتك بصفة **{role_ar}** للانضمام إلى استشارة طبية مرئية مشفّرة واحدة في **{clinic_name}**. \
         يقتصر وصولك على هذه الجلسة المباشرة فقط ولا يشمل السجل الطبي السابق أو الوصفات أو التحاليل. \
         بانضمامك، فإنك توافق على الحفاظ على سرية جميع المعلومات السريرية وفق نظام حماية البيانات الشخصية السعودي."
    );
    (en, ar)
}

// -----------------------------------------------------------------------------
// API Request & Response DTOs (aligned 1:1 with `api/openapi.yaml`)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionParticipantView {
    pub id: Uuid,
    pub video_session_id: Uuid,
    pub user_id: Option<Uuid>,
    pub participant_role: ParticipantRole,
    pub display_name: String,
    pub livekit_identity: String,
    pub connection_mode: ConnectionMode,
    pub joined_at: Option<DateTime<Utc>>,
    pub left_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InviteParticipantRequest {
    pub participant_role: ParticipantRole,
    pub display_name: String,
    #[serde(default)]
    pub invitee_email: Option<String>,
    #[serde(default)]
    pub invitee_phone: Option<String>,
    #[serde(default)]
    pub expires_in_minutes: Option<i64>,
}

impl InviteParticipantRequest {
    pub fn validate(&self) -> Result<(String, i64), DomainError> {
        if !self.participant_role.is_invitable_guest_role() {
            return Err(DomainError::validation_field(
                "participant_role",
                "INVALID_INVITE_ROLE",
                "Guest invites are limited to Specialist, Interpreter, or Caregiver roles",
            ));
        }
        let name = self.display_name.trim().to_string();
        if name.is_empty() || name.chars().count() > 150 {
            return Err(DomainError::validation_field(
                "display_name",
                "INVALID_DISPLAY_NAME",
                "display_name must be between 1 and 150 characters",
            ));
        }
        let ttl = self
            .expires_in_minutes
            .unwrap_or(DEFAULT_GUEST_INVITE_EXPIRES_MINUTES);
        if !(5..=60).contains(&ttl) {
            return Err(DomainError::validation_field(
                "expires_in_minutes",
                "INVALID_EXPIRY_WINDOW",
                "expires_in_minutes must be between 5 and 60 minutes",
            ));
        }
        Ok((name, ttl))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InviteParticipantResponse {
    pub participant: SessionParticipantView,
    pub invite_url: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SubmitRecordingConsentRequest {
    pub consent_type: RecordingConsentType,
    pub accepted: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SwitchSessionModeRequest {
    pub connection_mode: ConnectionMode,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AbortVideoSessionRequest {
    pub abort_reason: String,
    pub resolution_policy: AbortResolutionPolicy,
}

impl AbortVideoSessionRequest {
    pub fn validate(&self) -> Result<String, DomainError> {
        let reason = self.abort_reason.trim().to_string();
        if reason.chars().count() < 5 || reason.chars().count() > 1_000 {
            return Err(DomainError::validation_field(
                "abort_reason",
                "INVALID_ABORT_REASON",
                "abort_reason must be between 5 and 1000 characters",
            ));
        }
        Ok(reason)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessageView {
    pub id: Uuid,
    pub video_session_id: Uuid,
    pub sender_user_id: Option<Uuid>,
    pub sender_participant_id: Option<Uuid>,
    pub message_type: ChatMessageType,
    pub body: Option<String>,
    pub attachment_filename: Option<String>,
    pub attachment_mime_type: Option<String>,
    pub attachment_size_bytes: Option<i64>,
    pub attachment_download_url: Option<String>,
    pub sent_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SendChatMessageRequest {
    pub message_type: ChatMessageType,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub attachment_storage_key: Option<String>,
    #[serde(default)]
    pub attachment_filename: Option<String>,
    #[serde(default)]
    pub attachment_mime_type: Option<String>,
    #[serde(default)]
    pub attachment_size_bytes: Option<i64>,
}

impl SendChatMessageRequest {
    pub fn validate(&self) -> Result<(Option<String>, Option<String>), DomainError> {
        let clean_body = self
            .body
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let clean_key = self
            .attachment_storage_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);

        if let Some(ref b) = clean_body {
            if b.chars().count() > MAX_CHAT_BODY_CHARS {
                return Err(DomainError::validation_field(
                    "body",
                    "CHAT_BODY_TOO_LONG",
                    "Chat message exceeds 4000 characters",
                ));
            }
        }
        if let Some(size) = self.attachment_size_bytes {
            if size < 0 {
                return Err(DomainError::validation_field(
                    "attachment_size_bytes",
                    "INVALID_ATTACHMENT_SIZE",
                    "attachment_size_bytes must be non-negative",
                ));
            }
        }

        match self.message_type {
            ChatMessageType::Text | ChatMessageType::System if clean_body.is_none() => {
                Err(DomainError::validation_field(
                    "body",
                    "CHAT_BODY_REQUIRED",
                    "Text chat messages require a non-empty body",
                ))
            }
            ChatMessageType::File if clean_key.is_none() => Err(DomainError::validation_field(
                "attachment_storage_key",
                "ATTACHMENT_KEY_REQUIRED",
                "File chat messages require attachment_storage_key",
            )),
            _ => Ok((clean_body, clean_key)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuestInviteInfoView {
    pub video_session_id: Uuid,
    pub participant_role: ParticipantRole,
    pub clinic_name: String,
    pub doctor_display_name: String,
    pub privacy_notice_markdown: String,
    pub privacy_notice_markdown_ar: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AcceptGuestInviteRequest {
    pub display_name: String,
    pub privacy_consent_accepted: bool,
    #[serde(default)]
    pub connection_mode: ConnectionMode,
}

impl AcceptGuestInviteRequest {
    pub fn validate(&self) -> Result<String, DomainError> {
        if !self.privacy_consent_accepted {
            return Err(DomainError::validation_field(
                "privacy_consent_accepted",
                "PRIVACY_CONSENT_REQUIRED",
                "You must accept the session privacy notice before joining",
            ));
        }
        let name = self.display_name.trim().to_string();
        if name.is_empty() || name.chars().count() > 150 {
            return Err(DomainError::validation_field(
                "display_name",
                "INVALID_DISPLAY_NAME",
                "display_name must be between 1 and 150 characters",
            ));
        }
        Ok(name)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct LiveKitWebhookPayload {
    pub id: String,
    pub event: String,
    #[serde(default)]
    pub room: Option<serde_json::Value>,
    #[serde(default)]
    pub participant: Option<serde_json::Value>,
    #[serde(rename = "egressInfo", default)]
    pub egress_info: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveKitWebhookAck {
    pub received: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_session_fsm_allows_live_transitions_and_locks_terminal_states() {
        use VideoSessionStatus::*;

        assert!(transition_video_session_status(Initializing, Active).is_ok());
        assert!(transition_video_session_status(Active, AudioOnlyFallback).is_ok());
        assert!(transition_video_session_status(AudioOnlyFallback, Active).is_ok());
        assert!(transition_video_session_status(Active, Reconnecting).is_ok());
        assert!(transition_video_session_status(Reconnecting, Ended).is_ok());
        assert!(transition_video_session_status(Active, AbortedTechFail).is_ok());

        for terminal in [Ended, AbortedTechFail] {
            assert!(is_video_session_terminal(terminal));
            assert!(transition_video_session_status(terminal, terminal).is_ok());
            assert!(transition_video_session_status(terminal, Active).is_err());
            assert!(transition_video_session_status(terminal, AudioOnlyFallback).is_err());
        }
    }

    #[test]
    fn two_party_recording_consent_requires_two_distinct_consents() {
        let p = Uuid::now_v7();
        let d = Uuid::now_v7();
        assert!(!evaluate_two_party_recording_enabled(None, None));
        assert!(!evaluate_two_party_recording_enabled(Some(p), None));
        assert!(!evaluate_two_party_recording_enabled(None, Some(d)));
        assert!(!evaluate_two_party_recording_enabled(Some(p), Some(p)));
        assert!(evaluate_two_party_recording_enabled(Some(p), Some(d)));
    }

    #[test]
    fn room_name_parser_extracts_full_clinic_uuid() {
        let cid = Uuid::now_v7();
        let aid = Uuid::now_v7();
        let room = format!("clinic-{cid}-appt-{aid}");
        assert_eq!(parse_clinic_id_from_room_name(&room), Some(cid));
        assert_eq!(
            parse_clinic_id_from_room_name("clinic-short-appt-123"),
            None
        );
        assert_eq!(parse_clinic_id_from_room_name("unrelated-room"), None);
    }

    #[test]
    fn invite_and_chat_validation_enforces_contract_bounds() {
        let bad_role = InviteParticipantRequest {
            participant_role: ParticipantRole::Doctor,
            display_name: "Dr. X".to_string(),
            invitee_email: None,
            invitee_phone: None,
            expires_in_minutes: Some(30),
        };
        assert!(bad_role.validate().is_err());

        let good_invite = InviteParticipantRequest {
            participant_role: ParticipantRole::Interpreter,
            display_name: "Arabic Interpreter".to_string(),
            invitee_email: None,
            invitee_phone: None,
            expires_in_minutes: None,
        };
        assert_eq!(good_invite.validate().unwrap().1, 30);

        let empty_text = SendChatMessageRequest {
            message_type: ChatMessageType::Text,
            body: Some("   ".to_string()),
            attachment_storage_key: None,
            attachment_filename: None,
            attachment_mime_type: None,
            attachment_size_bytes: None,
        };
        assert!(empty_text.validate().is_err());

        let c1 = Uuid::now_v7();
        let c2 = Uuid::now_v7();
        assert!(validate_chat_attachment_storage_key(
            &format!("clinical/{c1}/att-1/report.pdf"),
            c1
        )
        .is_ok());
        assert!(validate_chat_attachment_storage_key(
            &format!("clinical/{c2}/att-1/report.pdf"),
            c1
        )
        .is_err());
        assert!(validate_chat_attachment_storage_key(
            &format!("quarantine/{c1}/att-1/virus.exe"),
            c1
        )
        .is_err());
        assert!(validate_chat_attachment_storage_key(
            &format!("clinical/{c1}/../{c2}/secret.pdf"),
            c1
        )
        .is_err());
    }
}
