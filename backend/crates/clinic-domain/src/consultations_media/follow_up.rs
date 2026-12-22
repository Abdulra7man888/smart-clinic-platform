//! Post-Visit Follow-Up Thread Domain Models & Time/Message Quota Policy
//! (`SCR-019`, `SCR-038`, `FR-7.2`).
//!
//! Pure domain layer mirroring PostgreSQL trigger `trg_01_follow_up_messages_limits`.

use crate::consultations_media::realtime::WsErrorCode;
use crate::identity_tenancy::patient_models::PatientSummaryView;
use crate::shared::{auth::ActorRole, error::DomainError, pagination::CursorPageMeta};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Default post-visit follow-up window duration in days when an encounter completes.
pub const DEFAULT_FOLLOW_UP_WINDOW_DAYS: i64 = 7;
/// Default patient follow-up message cap (matches `encounters.follow_up_message_limit`).
pub const DEFAULT_FOLLOW_UP_MESSAGE_LIMIT: i16 = 10;
/// Maximum UTF-8 length for a single follow-up message body.
pub const MAX_FOLLOW_UP_BODY_LEN: usize = 4000;

/// Typed follow-up quota violation mapped cleanly to both HTTP 422 and AsyncAPI `ws.error`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowUpLimitViolation {
    WindowExpired,
    MessageLimitReached,
}

impl FollowUpLimitViolation {
    pub fn ws_error_code(self) -> WsErrorCode {
        match self {
            Self::WindowExpired => WsErrorCode::WindowExpired,
            Self::MessageLimitReached => WsErrorCode::MessageLimitReached,
        }
    }

    pub fn into_domain_error(self) -> DomainError {
        match self {
            Self::WindowExpired => DomainError::StateMachineViolation {
                public_detail:
                    "Post-visit follow-up window has expired. Please book a new consultation."
                        .to_string(),
                internal_detail: "follow_up window expired (FR-7.2)".to_string(),
            },
            Self::MessageLimitReached => DomainError::StateMachineViolation {
                public_detail:
                    "You have reached the maximum number of follow-up messages for this visit."
                        .to_string(),
                internal_detail: "follow_up patient message limit reached (FR-7.2)".to_string(),
            },
        }
    }
}

/// Computes remaining patient follow-up messages cleanly (`>= 0`).
/// Complexity: O(1) time, O(1) space.
pub fn compute_remaining_patient_messages(message_limit: i16, patient_sent_count: i64) -> i64 {
    (i64::from(message_limit) - patient_sent_count).max(0)
}

/// Strategy / Policy evaluator mirroring DB trigger `trg_01_follow_up_messages_limits`:
/// 1. Rejects any message (Patient or Doctor) if `expires_at` is set and `now > expires_at`.
/// 2. Rejects Patient messages once `patient_sent_count >= message_limit`.
/// 3. Returns the post-send `remaining_patient_messages` count for broadcast & UI sync.
///
/// Complexity: O(1) time, O(1) space.
pub fn evaluate_follow_up_send_policy(
    sender_role: ActorRole,
    expires_at: Option<DateTime<Utc>>,
    message_limit: i16,
    patient_sent_count: i64,
    now: DateTime<Utc>,
) -> Result<i64, FollowUpLimitViolation> {
    if expires_at.is_some_and(|exp| now > exp) {
        return Err(FollowUpLimitViolation::WindowExpired);
    }
    if sender_role == ActorRole::Patient {
        if patient_sent_count >= i64::from(message_limit) {
            return Err(FollowUpLimitViolation::MessageLimitReached);
        }
        return Ok(compute_remaining_patient_messages(
            message_limit,
            patient_sent_count + 1,
        ));
    }
    Ok(compute_remaining_patient_messages(
        message_limit,
        patient_sent_count,
    ))
}

/// Classifies PostgreSQL trigger `trg_01_follow_up_messages_limits` diagnostics into a typed violation
/// so WebSocket frames return exact `WINDOW_EXPIRED` / `MESSAGE_LIMIT_REACHED` codes.
pub fn classify_follow_up_error(err: &DomainError) -> Option<FollowUpLimitViolation> {
    let DomainError::StateMachineViolation {
        public_detail,
        internal_detail,
    } = err
    else {
        return None;
    };
    let combined = format!("{public_detail} {internal_detail}").to_ascii_lowercase();
    if combined.contains("window") && combined.contains("expired") {
        Some(FollowUpLimitViolation::WindowExpired)
    } else if combined.contains("limit") || combined.contains("maximum") {
        Some(FollowUpLimitViolation::MessageLimitReached)
    } else {
        None
    }
}

/// OpenAPI request body for `POST /encounters/{id}/follow-up-messages`.
#[derive(Debug, Clone, Deserialize)]
pub struct SendFollowUpMessageRequest {
    pub body: String,
    #[serde(default)]
    pub attachment_storage_key: Option<String>,
}

impl SendFollowUpMessageRequest {
    pub fn validate(&self) -> Result<(String, Option<String>), DomainError> {
        let trimmed = self.body.trim();
        if trimmed.is_empty() || trimmed.len() > MAX_FOLLOW_UP_BODY_LEN {
            return Err(DomainError::validation_field(
                "body",
                "INVALID_LENGTH",
                format!("body must be between 1 and {MAX_FOLLOW_UP_BODY_LEN} characters"),
            ));
        }
        let clean_key = self
            .attachment_storage_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        Ok((trimmed.to_string(), clean_key))
    }
}

/// OpenAPI `FollowUpMessage` response DTO (1:1 schema match).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FollowUpMessageView {
    pub id: Uuid,
    pub encounter_id: Uuid,
    pub sender_user_id: Uuid,
    pub sender_role: ActorRole,
    pub body: String,
    pub attachment_download_url: Option<String>,
    pub read_at: Option<DateTime<Utc>>,
    pub sent_at: DateTime<Utc>,
}

/// OpenAPI `GET /encounters/{id}/follow-up-messages` response envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FollowUpMessagesListResponse {
    pub data: Vec<FollowUpMessageView>,
    pub remaining_patient_messages: i64,
    pub expires_at: Option<DateTime<Utc>>,
    pub meta: CursorPageMeta,
}

/// OpenAPI `FollowUpThreadSummary` DTO for `GET /doctors/me/follow-up-threads`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FollowUpThreadSummaryView {
    pub encounter_id: Uuid,
    pub patient: PatientSummaryView,
    pub unread_count: i64,
    pub remaining_patient_messages: i64,
    pub expires_at: Option<DateTime<Utc>>,
    pub last_message_at: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn follow_up_policy_enforces_expiry_for_both_roles_and_message_cap_for_patient_only() {
        let now = Utc::now();
        let future = Some(now + Duration::days(3));
        let past = Some(now - Duration::minutes(1));

        // Expired window blocks both Patient and Doctor
        assert_eq!(
            evaluate_follow_up_send_policy(ActorRole::Patient, past, 10, 0, now),
            Err(FollowUpLimitViolation::WindowExpired)
        );
        assert_eq!(
            evaluate_follow_up_send_policy(ActorRole::Doctor, past, 10, 0, now),
            Err(FollowUpLimitViolation::WindowExpired)
        );

        // Patient decrements remaining quota until 0, then hits MessageLimitReached
        assert_eq!(
            evaluate_follow_up_send_policy(ActorRole::Patient, future, 3, 2, now),
            Ok(0)
        );
        assert_eq!(
            evaluate_follow_up_send_policy(ActorRole::Patient, future, 3, 3, now),
            Err(FollowUpLimitViolation::MessageLimitReached)
        );

        // Doctor can still reply within active window even when patient exhausted quota
        assert_eq!(
            evaluate_follow_up_send_policy(ActorRole::Doctor, future, 3, 3, now),
            Ok(0)
        );
    }

    #[test]
    fn classify_follow_up_error_detects_trigger_and_policy_errors() {
        let exp_err = FollowUpLimitViolation::WindowExpired.into_domain_error();
        assert_eq!(
            classify_follow_up_error(&exp_err),
            Some(FollowUpLimitViolation::WindowExpired)
        );

        let limit_err = DomainError::from_pg_code(
            "23514",
            None,
            "Patient follow-up message limit (10) reached for Encounter (abc) (FR-7.2)",
        );
        assert_eq!(
            classify_follow_up_error(&limit_err),
            Some(FollowUpLimitViolation::MessageLimitReached)
        );
    }

    #[test]
    fn send_follow_up_request_validates_non_empty_trimmed_body() {
        let ok = SendFollowUpMessageRequest {
            body: "  Taking medicine as advised  ".to_string(),
            attachment_storage_key: Some("  ".to_string()),
        };
        let (body, key) = ok.validate().unwrap();
        assert_eq!(body, "Taking medicine as advised");
        assert!(key.is_none());

        let empty = SendFollowUpMessageRequest {
            body: "   ".to_string(),
            attachment_storage_key: None,
        };
        assert!(empty.validate().is_err());
    }
}
