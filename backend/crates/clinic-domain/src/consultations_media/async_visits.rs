//! Store-and-Forward Asynchronous E-Visit Domain Models, Explicit FSM & Severity SLA Strategy
//! (`SCR-018`, `SCR-035`, `FR-7.1`).
//!
//! Pure domain layer with zero database, HTTP, or Redis dependencies.

use crate::ehr_clinical::triage::TriageSeverity;
use crate::shared::error::{DomainError, FieldError};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use uuid::Uuid;

/// Maximum attachments a patient may link to a single async E-Visit submission.
pub const MAX_ASYNC_ATTACHMENTS: usize = 10;

/// Canonical `AsyncConsultationStatus` aligned 1:1 with PostgreSQL `async_consultation_status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AsyncConsultationStatus {
    Submitted,
    UnderReview,
    AwaitingPatientInfo,
    Responded,
    Completed,
    Cancelled,
}

impl AsyncConsultationStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Submitted => "Submitted",
            Self::UnderReview => "UnderReview",
            Self::AwaitingPatientInfo => "AwaitingPatientInfo",
            Self::Responded => "Responded",
            Self::Completed => "Completed",
            Self::Cancelled => "Cancelled",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Cancelled)
    }

    /// Explicit FSM guard for `POST /async-consultations/{id}/respond`.
    /// Clinicians may respond while the E-Visit is active (including refining a `Responded` case
    /// into `Completed`), but never once `Completed` or `Cancelled`.
    pub fn can_doctor_respond(self, next: AsyncRespondStatus) -> bool {
        let _ = next;
        !self.is_terminal()
    }

    /// Explicit FSM guard for `POST /async-consultations/{id}/cancel`.
    /// Patients/Admins may cancel only while pending prior to clinician response/completion.
    pub fn can_cancel(self) -> bool {
        matches!(
            self,
            Self::Submitted | Self::UnderReview | Self::AwaitingPatientInfo
        )
    }

    pub fn transition_on_doctor_respond(
        self,
        next: AsyncRespondStatus,
    ) -> Result<Self, DomainError> {
        let target = next.into_status();
        if self.can_doctor_respond(next) {
            return Ok(target);
        }
        Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Cannot respond to async consultation in {} state",
                self.as_pg_str()
            ),
            internal_detail: format!(
                "async_consultation fsm rejected doctor respond {} -> {}",
                self.as_pg_str(),
                target.as_pg_str()
            ),
        })
    }

    pub fn transition_on_cancel(self) -> Result<Self, DomainError> {
        if self.can_cancel() {
            return Ok(Self::Cancelled);
        }
        Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Cannot cancel async consultation once in {} state",
                self.as_pg_str()
            ),
            internal_detail: format!(
                "async_consultation fsm rejected cancel from {}",
                self.as_pg_str()
            ),
        })
    }
}

impl FromStr for AsyncConsultationStatus {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Submitted" => Ok(Self::Submitted),
            "UnderReview" => Ok(Self::UnderReview),
            "AwaitingPatientInfo" => Ok(Self::AwaitingPatientInfo),
            "Responded" => Ok(Self::Responded),
            "Completed" => Ok(Self::Completed),
            "Cancelled" => Ok(Self::Cancelled),
            _ => Err(DomainError::validation_field(
                "status",
                "INVALID_ASYNC_CONSULTATION_STATUS",
                "status must be Submitted, UnderReview, AwaitingPatientInfo, Responded, Completed, or Cancelled",
            )),
        }
    }
}

/// Allowed `next_status` targets for `POST /async-consultations/{id}/respond` per OpenAPI 3.1.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AsyncRespondStatus {
    AwaitingPatientInfo,
    Responded,
    Completed,
}

impl AsyncRespondStatus {
    pub fn into_status(self) -> AsyncConsultationStatus {
        match self {
            Self::AwaitingPatientInfo => AsyncConsultationStatus::AwaitingPatientInfo,
            Self::Responded => AsyncConsultationStatus::Responded,
            Self::Completed => AsyncConsultationStatus::Completed,
        }
    }
}

/// Strategy: computes clinical response SLA deadline from triage severity.
/// Complexity: O(1) time, O(1) space.
pub fn compute_sla_due_at(severity: TriageSeverity, submitted_at: DateTime<Utc>) -> DateTime<Utc> {
    let hours = match severity {
        TriageSeverity::Critical => 2,
        TriageSeverity::Severe => 4,
        TriageSeverity::Moderate => 12,
        TriageSeverity::Mild => 24,
    };
    submitted_at + Duration::hours(hours)
}

/// Generates a deterministic, human-readable consultation number (`ASC-<12-hex>`).
/// Complexity: O(1) time, O(1) space.
pub fn generate_consultation_number(id: Uuid) -> String {
    format!("ASC-{}", id.simple().to_string()[20..].to_ascii_uppercase())
}

/// OpenAPI `CreateAsyncConsultationRequest` (`POST /async-consultations`).
#[derive(Debug, Clone, Deserialize)]
pub struct CreateAsyncConsultationRequest {
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    #[serde(default)]
    pub department_id: Option<Uuid>,
    pub doctor_id: Uuid,
    pub chief_complaint: String,
    pub symptom_description: String,
    #[serde(default)]
    pub symptom_duration: Option<String>,
    pub severity: TriageSeverity,
    #[serde(default)]
    pub attachment_ids: Vec<Uuid>,
}

impl CreateAsyncConsultationRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut errors = Vec::new();
        let complaint = self.chief_complaint.trim();
        if complaint.len() < 3 || complaint.len() > 300 {
            errors.push(FieldError {
                field: "chief_complaint".to_string(),
                code: "INVALID_LENGTH".to_string(),
                message: "chief_complaint must be between 3 and 300 characters".to_string(),
            });
        }
        let desc = self.symptom_description.trim();
        if desc.len() < 10 || desc.len() > 4000 {
            errors.push(FieldError {
                field: "symptom_description".to_string(),
                code: "INVALID_LENGTH".to_string(),
                message: "symptom_description must be between 10 and 4000 characters".to_string(),
            });
        }
        if let Some(ref dur) = self.symptom_duration {
            if dur.trim().len() > 100 {
                errors.push(FieldError {
                    field: "symptom_duration".to_string(),
                    code: "MAX_LENGTH".to_string(),
                    message: "symptom_duration cannot exceed 100 characters".to_string(),
                });
            }
        }
        if self.attachment_ids.len() > MAX_ASYNC_ATTACHMENTS {
            errors.push(FieldError {
                field: "attachment_ids".to_string(),
                code: "TOO_MANY_ATTACHMENTS".to_string(),
                message: format!("At most {MAX_ASYNC_ATTACHMENTS} attachments may be linked"),
            });
        }
        if !errors.is_empty() {
            return Err(DomainError::ValidationFields {
                detail: "Async consultation submission failed validation".to_string(),
                field_errors: errors,
            });
        }
        Ok(())
    }
}

/// OpenAPI request body for `POST /async-consultations/{id}/respond`.
#[derive(Debug, Clone, Deserialize)]
pub struct RespondAsyncConsultationRequest {
    pub doctor_response: String,
    pub next_status: AsyncRespondStatus,
}

impl RespondAsyncConsultationRequest {
    pub fn validate(&self) -> Result<String, DomainError> {
        let trimmed = self.doctor_response.trim();
        if trimmed.len() < 5 || trimmed.len() > 6000 {
            return Err(DomainError::validation_field(
                "doctor_response",
                "INVALID_LENGTH",
                "doctor_response must be between 5 and 6000 characters",
            ));
        }
        Ok(trimmed.to_string())
    }
}

/// OpenAPI `AsyncConsultation` response DTO (1:1 schema match).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AsyncConsultationView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    pub department_id: Option<Uuid>,
    pub patient_id: Uuid,
    pub doctor_id: Uuid,
    pub consultation_number: String,
    pub status: AsyncConsultationStatus,
    pub chief_complaint: String,
    pub symptom_description: String,
    pub symptom_duration: Option<String>,
    pub severity: TriageSeverity,
    pub doctor_response: Option<String>,
    pub responded_at: Option<DateTime<Utc>>,
    pub sla_due_at: Option<DateTime<Utc>>,
    pub submitted_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn async_fsm_allows_active_doctor_responses_and_blocks_terminal_states() {
        assert_eq!(
            AsyncConsultationStatus::Submitted
                .transition_on_doctor_respond(AsyncRespondStatus::Responded)
                .unwrap(),
            AsyncConsultationStatus::Responded
        );
        assert_eq!(
            AsyncConsultationStatus::Responded
                .transition_on_doctor_respond(AsyncRespondStatus::Completed)
                .unwrap(),
            AsyncConsultationStatus::Completed
        );
        assert!(AsyncConsultationStatus::Completed
            .transition_on_doctor_respond(AsyncRespondStatus::Responded)
            .is_err());
        assert!(AsyncConsultationStatus::Cancelled
            .transition_on_doctor_respond(AsyncRespondStatus::AwaitingPatientInfo)
            .is_err());
    }

    #[test]
    fn async_fsm_allows_cancel_only_before_clinical_response() {
        for s in [
            AsyncConsultationStatus::Submitted,
            AsyncConsultationStatus::UnderReview,
            AsyncConsultationStatus::AwaitingPatientInfo,
        ] {
            assert_eq!(
                s.transition_on_cancel().unwrap(),
                AsyncConsultationStatus::Cancelled
            );
        }
        for s in [
            AsyncConsultationStatus::Responded,
            AsyncConsultationStatus::Completed,
            AsyncConsultationStatus::Cancelled,
        ] {
            assert!(s.transition_on_cancel().is_err());
        }
    }

    #[test]
    fn sla_strategy_maps_severity_to_expected_hours() {
        let t0 = Utc::now();
        assert_eq!(
            compute_sla_due_at(TriageSeverity::Critical, t0) - t0,
            Duration::hours(2)
        );
        assert_eq!(
            compute_sla_due_at(TriageSeverity::Severe, t0) - t0,
            Duration::hours(4)
        );
        assert_eq!(
            compute_sla_due_at(TriageSeverity::Moderate, t0) - t0,
            Duration::hours(12)
        );
        assert_eq!(
            compute_sla_due_at(TriageSeverity::Mild, t0) - t0,
            Duration::hours(24)
        );
    }

    #[test]
    fn create_and_respond_validation_enforces_bounds() {
        let mut req = CreateAsyncConsultationRequest {
            clinic_id: Uuid::now_v7(),
            branch_id: Uuid::now_v7(),
            department_id: None,
            doctor_id: Uuid::now_v7(),
            chief_complaint: "Rash on forearm".to_string(),
            symptom_description: "Mild itchy rash present for 3 days without fever.".to_string(),
            symptom_duration: Some("3 days".to_string()),
            severity: TriageSeverity::Mild,
            attachment_ids: vec![],
        };
        assert!(req.validate().is_ok());

        req.chief_complaint = "Hi".to_string();
        assert!(req.validate().is_err());

        let resp = RespondAsyncConsultationRequest {
            doctor_response: "ok".to_string(),
            next_status: AsyncRespondStatus::Responded,
        };
        assert!(resp.validate().is_err());
    }
}
