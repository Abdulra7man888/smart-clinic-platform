//! Pure domain models, Encounter FSM, Clinical Note signing canonicalization,
//! NoteAmendment validation, and ICD-10 Diagnosis policies (`SCR-031`, `SCR-032`, `SCR-037B`).

use crate::shared::error::{DomainError, FieldError};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EncounterStatus {
    Open,
    Finalized,
    Cancelled,
}

impl EncounterStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Finalized => "Finalized",
            Self::Cancelled => "Cancelled",
        }
    }

    pub fn from_pg_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "Open" => Ok(Self::Open),
            "Finalized" => Ok(Self::Finalized),
            "Cancelled" => Ok(Self::Cancelled),
            other => Err(DomainError::Internal(format!(
                "invalid encounter_status from database: {other}"
            ))),
        }
    }

    /// Explicit FSM check for creating new clinical draft notes on an encounter.
    /// Complexity: O(1) time, O(1) space.
    pub fn require_open_for_authoring(self) -> Result<(), DomainError> {
        match self {
            Self::Open => Ok(()),
            Self::Finalized => Err(DomainError::StateMachineViolation {
                public_detail:
                    "Encounter is already finalized; append an addendum to a signed note instead"
                        .to_string(),
                internal_detail: "cannot create draft clinical note on Finalized encounter"
                    .to_string(),
            }),
            Self::Cancelled => Err(DomainError::StateMachineViolation {
                public_detail: "Cannot document clinical records on a cancelled encounter"
                    .to_string(),
                internal_detail: "cannot mutate Cancelled encounter".to_string(),
            }),
        }
    }

    /// Explicit FSM check for finalizing an encounter (`Open -> Finalized`).
    /// Complexity: O(1) time, O(1) space.
    pub fn require_finalizable(self) -> Result<(), DomainError> {
        match self {
            Self::Open => Ok(()),
            Self::Finalized => Err(DomainError::StateMachineViolation {
                public_detail: "Encounter has already been finalized".to_string(),
                internal_detail: "illegal transition Finalized -> Finalized".to_string(),
            }),
            Self::Cancelled => Err(DomainError::StateMachineViolation {
                public_detail: "Cancelled encounter cannot be finalized".to_string(),
                internal_detail: "illegal transition Cancelled -> Finalized".to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AmendmentSection {
    Subjective,
    Objective,
    Assessment,
    Plan,
    General,
}

impl AmendmentSection {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Subjective => "Subjective",
            Self::Objective => "Objective",
            Self::Assessment => "Assessment",
            Self::Plan => "Plan",
            Self::General => "General",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DiagnosisType {
    Primary,
    Secondary,
    Differential,
    RuleOut,
}

impl DiagnosisType {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Primary => "Primary",
            Self::Secondary => "Secondary",
            Self::Differential => "Differential",
            Self::RuleOut => "RuleOut",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ClinicalConditionStatus {
    Active,
    Resolved,
    Chronic,
}

impl ClinicalConditionStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Resolved => "Resolved",
            Self::Chronic => "Chronic",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClinicalNoteInput {
    pub template_id: Option<Uuid>,
    pub ai_transcript_id: Option<Uuid>,
    #[serde(default = "default_note_type")]
    pub note_type: String,
    pub subjective: Option<String>,
    pub objective: Option<String>,
    pub assessment: Option<String>,
    pub plan: Option<String>,
    #[serde(default = "default_empty_object")]
    pub structured_fields: Value,
    #[serde(default)]
    pub ai_draft_applied: Option<bool>,
}

fn default_note_type() -> String {
    "SOAP".to_string()
}

fn default_empty_object() -> Value {
    Value::Object(serde_json::Map::new())
}

impl ClinicalNoteInput {
    /// Validates note type, section lengths, and structured JSON object shape.
    /// Complexity: O(1) time, O(1) space.
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut errors = Vec::new();
        let nt_len = self.note_type.trim().chars().count();
        if !(1..=40).contains(&nt_len) {
            errors.push(FieldError {
                field: "note_type".to_string(),
                code: "INVALID_LENGTH".to_string(),
                message: "note_type must be between 1 and 40 characters".to_string(),
            });
        }
        if !self.structured_fields.is_object() {
            errors.push(FieldError {
                field: "structured_fields".to_string(),
                code: "INVALID_OBJECT".to_string(),
                message: "structured_fields must be a JSON object".to_string(),
            });
        }
        for (field, val) in [
            ("subjective", self.subjective.as_deref()),
            ("objective", self.objective.as_deref()),
            ("assessment", self.assessment.as_deref()),
            ("plan", self.plan.as_deref()),
        ] {
            if let Some(text) = val {
                if text.chars().count() > 20_000 {
                    errors.push(FieldError {
                        field: field.to_string(),
                        code: "TOO_LONG".to_string(),
                        message: format!("{field} must not exceed 20000 characters"),
                    });
                }
            }
        }
        if !errors.is_empty() {
            return Err(DomainError::ValidationFields {
                detail: "One or more clinical note fields are invalid".to_string(),
                field_errors: errors,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct NoteAmendmentInput {
    pub section_amended: AmendmentSection,
    pub reason: String,
    pub amendment_text: String,
}

impl NoteAmendmentInput {
    /// Validates OpenAPI `minLength: 5` constraints for reason and amendment_text.
    /// Complexity: O(1) time, O(1) space.
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut errors = Vec::new();
        let reason_len = self.reason.trim().chars().count();
        if !(5..=2000).contains(&reason_len) {
            errors.push(FieldError {
                field: "reason".to_string(),
                code: "INVALID_LENGTH".to_string(),
                message: "Amendment reason must be between 5 and 2000 characters".to_string(),
            });
        }
        let text_len = self.amendment_text.trim().chars().count();
        if !(5..=10_000).contains(&text_len) {
            errors.push(FieldError {
                field: "amendment_text".to_string(),
                code: "INVALID_LENGTH".to_string(),
                message: "Amendment text must be between 5 and 10000 characters".to_string(),
            });
        }
        if !errors.is_empty() {
            return Err(DomainError::ValidationFields {
                detail: "One or more note amendment fields are invalid".to_string(),
                field_errors: errors,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct DiagnosisInput {
    pub icd10_code: String,
    pub icd10_description: String,
    #[serde(default = "default_diagnosis_type")]
    pub diagnosis_type: DiagnosisType,
    #[serde(default = "default_condition_status")]
    pub clinical_status: ClinicalConditionStatus,
    pub onset_date: Option<NaiveDate>,
    pub notes: Option<String>,
}

fn default_diagnosis_type() -> DiagnosisType {
    DiagnosisType::Primary
}

fn default_condition_status() -> ClinicalConditionStatus {
    ClinicalConditionStatus::Active
}

impl DiagnosisInput {
    /// Validates ICD-10 code format and description bounds.
    /// Complexity: O(L) time, O(1) space.
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut errors = Vec::new();
        let code = self.icd10_code.trim();
        if !(2..=16).contains(&code.len())
            || !code
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        {
            errors.push(FieldError {
                field: "icd10_code".to_string(),
                code: "INVALID_ICD10_CODE".to_string(),
                message: "icd10_code must be 2–16 alphanumeric/dot characters (e.g. I10, E78.5)"
                    .to_string(),
            });
        }
        let desc_len = self.icd10_description.trim().chars().count();
        if !(2..=2000).contains(&desc_len) {
            errors.push(FieldError {
                field: "icd10_description".to_string(),
                code: "INVALID_LENGTH".to_string(),
                message: "icd10_description must be between 2 and 2000 characters".to_string(),
            });
        }
        if let Some(notes) = &self.notes {
            if notes.trim().chars().count() > 4000 {
                errors.push(FieldError {
                    field: "notes".to_string(),
                    code: "TOO_LONG".to_string(),
                    message: "Diagnosis notes must not exceed 4000 characters".to_string(),
                });
            }
        }
        if !errors.is_empty() {
            return Err(DomainError::ValidationFields {
                detail: "One or more diagnosis fields are invalid".to_string(),
                field_errors: errors,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct FinalizeEncounterInput {
    #[serde(default = "default_follow_up_window_days")]
    pub follow_up_window_days: i32,
    #[serde(default = "default_follow_up_message_limit")]
    pub follow_up_message_limit: i16,
}

impl Default for FinalizeEncounterInput {
    fn default() -> Self {
        Self {
            follow_up_window_days: default_follow_up_window_days(),
            follow_up_message_limit: default_follow_up_message_limit(),
        }
    }
}

fn default_follow_up_window_days() -> i32 {
    7
}

fn default_follow_up_message_limit() -> i16 {
    10
}

impl FinalizeEncounterInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut errors = Vec::new();
        if !(0..=30).contains(&self.follow_up_window_days) {
            errors.push(FieldError {
                field: "follow_up_window_days".to_string(),
                code: "OUT_OF_RANGE".to_string(),
                message: "follow_up_window_days must be between 0 and 30".to_string(),
            });
        }
        if !(0..=50).contains(&self.follow_up_message_limit) {
            errors.push(FieldError {
                field: "follow_up_message_limit".to_string(),
                code: "OUT_OF_RANGE".to_string(),
                message: "follow_up_message_limit must be between 0 and 50".to_string(),
            });
        }
        if !errors.is_empty() {
            return Err(DomainError::ValidationFields {
                detail: "One or more encounter finalization fields are invalid".to_string(),
                field_errors: errors,
            });
        }
        Ok(())
    }
}

/// Builds a deterministic canonical string over clinical note content for tamper-evident hashing.
/// Complexity: O(N) time and space where N = total note bytes.
#[allow(clippy::too_many_arguments)]
pub fn build_canonical_note_payload(
    encounter_id: Uuid,
    patient_id: Uuid,
    note_type: &str,
    subjective: Option<&str>,
    objective: Option<&str>,
    assessment: Option<&str>,
    plan: Option<&str>,
    structured_fields: &Value,
) -> String {
    json!({
        "encounter_id": encounter_id,
        "patient_id": patient_id,
        "note_type": note_type,
        "subjective": subjective.unwrap_or(""),
        "objective": objective.unwrap_or(""),
        "assessment": assessment.unwrap_or(""),
        "plan": plan.unwrap_or(""),
        "structured_fields": structured_fields,
    })
    .to_string()
}

/// Ensures a clinical note has meaningful clinical content before permanent digital sign-off.
pub fn has_signable_note_content(
    subjective: Option<&str>,
    objective: Option<&str>,
    assessment: Option<&str>,
    plan: Option<&str>,
    structured_fields: &Value,
) -> bool {
    let any_text = [subjective, objective, assessment, plan]
        .into_iter()
        .flatten()
        .any(|s| !s.trim().is_empty());
    let any_structured = structured_fields
        .as_object()
        .map(|m| !m.is_empty())
        .unwrap_or(false);
    any_text || any_structured
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encounter_fsm_enforces_open_and_finalized_rules() {
        assert!(EncounterStatus::Open.require_open_for_authoring().is_ok());
        assert!(EncounterStatus::Open.require_finalizable().is_ok());
        assert!(EncounterStatus::Finalized
            .require_open_for_authoring()
            .is_err());
        assert!(EncounterStatus::Finalized.require_finalizable().is_err());
        assert!(EncounterStatus::Cancelled.require_finalizable().is_err());
    }

    #[test]
    fn validates_amendment_diagnosis_and_finalize_inputs() {
        let diag = DiagnosisInput {
            icd10_code: "E78.5".to_string(),
            icd10_description: "Hyperlipidemia, unspecified".to_string(),
            diagnosis_type: DiagnosisType::Primary,
            clinical_status: ClinicalConditionStatus::Chronic,
            onset_date: None,
            notes: None,
        };
        assert!(diag.validate().is_ok());

        let bad_amend = NoteAmendmentInput {
            section_amended: AmendmentSection::Plan,
            reason: "bad".to_string(),
            amendment_text: "short".to_string(),
        };
        assert!(bad_amend.validate().is_err());

        let fin = FinalizeEncounterInput {
            follow_up_window_days: 45,
            follow_up_message_limit: 10,
        };
        assert!(fin.validate().is_err());
    }
}
