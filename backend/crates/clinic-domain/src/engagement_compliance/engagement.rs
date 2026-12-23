//! Notifications, Encounter Reviews & Consented AI Ambient Scribe Domain Models + FSM
//! (`SCR-009`, `SCR-031`, `FR-7.3`).

use crate::shared::{error::DomainError, pagination::CursorPageMeta};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::str::FromStr;
use uuid::Uuid;

pub const NOTIFICATION_CATEGORIES: [&str; 14] = [
    "BookingConfirmation",
    "Reminder24h",
    "Reminder15m",
    "WaitingRoom",
    "PrescriptionReady",
    "LabResultAbnormal",
    "LabResultReady",
    "InvoiceReceipt",
    "WaitlistOffer",
    "LicenseExpiry",
    "BreakGlassAlert",
    "FollowUpMessage",
    "SecurityAlert",
    "System",
];

// -----------------------------------------------------------------------------
// Notifications (`SCR-009`)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListNotificationsQuery {
    pub category: Option<String>,
    pub unread_only: Option<bool>,
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

impl ListNotificationsQuery {
    pub fn validate(&self) -> Result<(Option<Uuid>, i64), DomainError> {
        if let Some(ref cat) = self.category {
            if !NOTIFICATION_CATEGORIES.contains(&cat.as_str()) {
                return Err(DomainError::validation_field(
                    "category",
                    "INVALID_NOTIFICATION_CATEGORY",
                    format!("Unsupported notification category: {cat}"),
                ));
            }
        }
        let cursor_id = match self
            .cursor
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(raw) => Some(Uuid::parse_str(raw).map_err(|_| {
                DomainError::validation_field(
                    "cursor",
                    "INVALID_CURSOR",
                    "cursor must be a valid UUID",
                )
            })?),
            None => None,
        };
        let limit = self.limit.unwrap_or(25).clamp(1, 100);
        Ok((cursor_id, limit))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationView {
    pub id: Uuid,
    pub clinic_id: Option<Uuid>,
    pub user_id: Uuid,
    pub channel: String,
    pub category: String,
    pub priority: String,
    pub title: String,
    pub title_ar: Option<String>,
    pub body: String,
    pub body_ar: Option<String>,
    pub deep_link_path: Option<String>,
    pub reference_entity_type: Option<String>,
    pub reference_entity_id: Option<Uuid>,
    pub delivery_status: String,
    pub sent_at: Option<DateTime<Utc>>,
    pub read_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationListResponse {
    pub unread_count: i64,
    pub data: Vec<NotificationView>,
    pub meta: CursorPageMeta,
}

// -----------------------------------------------------------------------------
// Encounter Reviews (`POST /encounters/{id}/review`)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct SubmitReviewRequest {
    pub rating: i16,
    pub comment: Option<String>,
    #[serde(default)]
    pub is_anonymous: bool,
}

impl SubmitReviewRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if !(1..=5).contains(&self.rating) {
            return Err(DomainError::validation_field(
                "rating",
                "INVALID_RATING",
                "rating must be an integer between 1 and 5",
            ));
        }
        if let Some(ref c) = self.comment {
            if c.trim().len() > 2000 {
                return Err(DomainError::validation_field(
                    "comment",
                    "COMMENT_TOO_LONG",
                    "comment must be at most 2000 characters",
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewView {
    pub id: Uuid,
    pub encounter_id: Uuid,
    pub doctor_id: Uuid,
    pub rating: i16,
    pub comment: Option<String>,
    pub is_anonymous: bool,
    pub is_published: bool,
    pub patient_display_name: Option<String>,
    pub created_at: DateTime<Utc>,
}

// -----------------------------------------------------------------------------
// AI Ambient Scribe (`SCR-031`, `FR-7.3`)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiTranscriptStatus {
    Transcribing,
    DraftReady,
    AppliedToNote,
    Discarded,
    Failed,
}

impl FromStr for AiTranscriptStatus {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Transcribing" => Ok(Self::Transcribing),
            "DraftReady" => Ok(Self::DraftReady),
            "AppliedToNote" => Ok(Self::AppliedToNote),
            "Discarded" => Ok(Self::Discarded),
            "Failed" => Ok(Self::Failed),
            other => Err(DomainError::Validation(format!(
                "Invalid AI transcript status: {other}"
            ))),
        }
    }
}

impl AiTranscriptStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Transcribing => "Transcribing",
            Self::DraftReady => "DraftReady",
            Self::AppliedToNote => "AppliedToNote",
            Self::Discarded => "Discarded",
            Self::Failed => "Failed",
        }
    }

    pub fn can_discard(self) -> bool {
        matches!(self, Self::Transcribing | Self::DraftReady | Self::Failed)
    }

    pub fn can_restart(self) -> bool {
        matches!(self, Self::Failed | Self::Discarded)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiTranscriptView {
    pub id: Uuid,
    pub video_session_id: Uuid,
    pub language_detected: Option<String>,
    pub draft_soap_json: Option<Value>,
    pub status: String,
    pub model_version: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_validation_and_ai_transcript_fsm_enforce_invariants() {
        assert!(SubmitReviewRequest {
            rating: 5,
            comment: Some("Attentive consultation".to_string()),
            is_anonymous: false,
        }
        .validate()
        .is_ok());
        assert!(SubmitReviewRequest {
            rating: 0,
            comment: None,
            is_anonymous: false,
        }
        .validate()
        .is_err());

        assert!(AiTranscriptStatus::DraftReady.can_discard());
        assert!(!AiTranscriptStatus::AppliedToNote.can_discard());
        assert!(AiTranscriptStatus::Failed.can_restart());
        assert!(!AiTranscriptStatus::DraftReady.can_restart());
    }
}
