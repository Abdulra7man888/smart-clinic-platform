//! Pure domain models and validation policies for Care Plans, Care Plan Tasks,
//! and Internal/External Specialist Referrals (`SCR-021`, `SCR-036`, `SCR-043`).

use crate::shared::error::{DomainError, FieldError};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CarePlanStatus {
    Active,
    Completed,
    Discontinued,
}

impl CarePlanStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Completed => "Completed",
            Self::Discontinued => "Discontinued",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CarePlanTaskType {
    NurseOutreach,
    MedicationReminder,
    VitalCheck,
    FollowUpBooking,
}

impl CarePlanTaskType {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::NurseOutreach => "NurseOutreach",
            Self::MedicationReminder => "MedicationReminder",
            Self::VitalCheck => "VitalCheck",
            Self::FollowUpBooking => "FollowUpBooking",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CarePlanTaskStatus {
    Pending,
    InProgress,
    Completed,
    Skipped,
}

impl CarePlanTaskStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::InProgress => "InProgress",
            Self::Completed => "Completed",
            Self::Skipped => "Skipped",
        }
    }

    pub fn parse_filter(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "Pending" => Ok(Self::Pending),
            "InProgress" => Ok(Self::InProgress),
            "Completed" => Ok(Self::Completed),
            "Skipped" => Ok(Self::Skipped),
            _ => Err(DomainError::validation_field(
                "status",
                "INVALID_TASK_STATUS",
                "status must be one of Pending, InProgress, Completed, Skipped",
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReferralType {
    Internal,
    External,
}

impl ReferralType {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Internal => "Internal",
            Self::External => "External",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReferralUrgency {
    Routine,
    Urgent,
    Emergency,
}

impl ReferralUrgency {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Routine => "Routine",
            Self::Urgent => "Urgent",
            Self::Emergency => "Emergency",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CarePlanInput {
    pub assigned_nurse_staff_id: Option<Uuid>,
    pub title: String,
    pub goals: Vec<Value>,
    pub lifestyle_instructions: Option<String>,
    #[serde(default)]
    pub medication_adherence_schedule: Vec<Value>,
    #[serde(default)]
    pub education_handouts: Vec<Value>,
    pub follow_up_due_date: Option<NaiveDate>,
    pub status: Option<CarePlanStatus>,
}

/// Derived initial task specification materialized when creating a CarePlan.
#[derive(Debug, Clone)]
pub struct DerivedCarePlanTask {
    pub assigned_staff_id: Option<Uuid>,
    pub task_type: CarePlanTaskType,
    pub title: String,
    pub instructions: Option<String>,
    pub due_at: DateTime<Utc>,
}

impl CarePlanInput {
    /// Validates care plan metadata and structured JSON array items.
    /// Complexity: O(G + M + H) time, O(1) extra space.
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut errors = Vec::new();
        let title_len = self.title.trim().chars().count();
        if !(2..=200).contains(&title_len) {
            errors.push(FieldError {
                field: "title".to_string(),
                code: "INVALID_LENGTH".to_string(),
                message: "Care plan title must be between 2 and 200 characters".to_string(),
            });
        }
        if self.goals.iter().any(|g| !g.is_object()) {
            errors.push(FieldError {
                field: "goals".to_string(),
                code: "INVALID_OBJECT_ARRAY".to_string(),
                message: "Each entry in goals must be a JSON object".to_string(),
            });
        }
        if self
            .medication_adherence_schedule
            .iter()
            .any(|m| !m.is_object())
        {
            errors.push(FieldError {
                field: "medication_adherence_schedule".to_string(),
                code: "INVALID_OBJECT_ARRAY".to_string(),
                message: "Each entry in medication_adherence_schedule must be a JSON object"
                    .to_string(),
            });
        }
        if self.education_handouts.iter().any(|h| !h.is_object()) {
            errors.push(FieldError {
                field: "education_handouts".to_string(),
                code: "INVALID_OBJECT_ARRAY".to_string(),
                message: "Each entry in education_handouts must be a JSON object".to_string(),
            });
        }
        if let Some(instr) = &self.lifestyle_instructions {
            if instr.trim().chars().count() > 5000 {
                errors.push(FieldError {
                    field: "lifestyle_instructions".to_string(),
                    code: "TOO_LONG".to_string(),
                    message: "lifestyle_instructions must not exceed 5000 characters".to_string(),
                });
            }
        }
        if !errors.is_empty() {
            return Err(DomainError::ValidationFields {
                detail: "One or more care plan fields are invalid".to_string(),
                field_errors: errors,
            });
        }
        Ok(())
    }

    /// Derives actionable initial `CarePlanTask` rows from adherence items, goals, and nurse assignment.
    /// Complexity: O(G + M) time and space (bounded to at most 20 initial tasks).
    pub fn derive_initial_tasks(&self, now: DateTime<Utc>) -> Vec<DerivedCarePlanTask> {
        let mut tasks = Vec::new();
        let default_due = self
            .follow_up_due_date
            .and_then(|d| d.and_hms_opt(9, 0, 0))
            .map(|dt| DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc))
            .unwrap_or_else(|| now + Duration::days(7));

        for med in self.medication_adherence_schedule.iter().take(10) {
            let label = med
                .get("title")
                .or_else(|| med.get("medication"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if let Some(title) = label {
                let instr = med
                    .get("instructions")
                    .or_else(|| med.get("schedule"))
                    .and_then(Value::as_str)
                    .map(|s| s.trim().to_string());
                tasks.push(DerivedCarePlanTask {
                    assigned_staff_id: None,
                    task_type: CarePlanTaskType::MedicationReminder,
                    title: truncate_chars(title, 200),
                    instructions: instr,
                    due_at: now + Duration::days(1),
                });
            }
        }

        for goal in self.goals.iter().take(10) {
            let label = goal
                .get("title")
                .or_else(|| goal.get("goal"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if let Some(title) = label {
                let cadence = goal
                    .get("cadence")
                    .or_else(|| goal.get("target"))
                    .and_then(Value::as_str)
                    .map(|s| s.trim().to_string());
                tasks.push(DerivedCarePlanTask {
                    assigned_staff_id: self.assigned_nurse_staff_id,
                    task_type: CarePlanTaskType::VitalCheck,
                    title: truncate_chars(title, 200),
                    instructions: cadence,
                    due_at: default_due,
                });
            }
        }

        if let Some(staff_id) = self.assigned_nurse_staff_id {
            if tasks.is_empty() {
                tasks.push(DerivedCarePlanTask {
                    assigned_staff_id: Some(staff_id),
                    task_type: CarePlanTaskType::NurseOutreach,
                    title: truncate_chars(
                        &format!("Follow-up outreach: {}", self.title.trim()),
                        200,
                    ),
                    instructions: self.lifestyle_instructions.clone(),
                    due_at: default_due,
                });
            }
        }
        tasks
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CarePlanTaskUpdateInput {
    pub status: CarePlanTaskStatus,
    pub outcome_notes: Option<String>,
}

impl CarePlanTaskUpdateInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        if let Some(notes) = &self.outcome_notes {
            if notes.trim().chars().count() > 2000 {
                return Err(DomainError::validation_field(
                    "outcome_notes",
                    "TOO_LONG",
                    "outcome_notes must not exceed 2000 characters",
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReferralInput {
    pub referral_type: ReferralType,
    pub target_department_id: Option<Uuid>,
    pub target_doctor_id: Option<Uuid>,
    pub external_specialist_name: Option<String>,
    pub external_facility_name: Option<String>,
    pub external_contact_info: Option<String>,
    pub urgency: ReferralUrgency,
    pub clinical_summary: String,
    pub reason_for_referral: String,
}

impl ReferralInput {
    /// Validates referral fields and mirrors PostgreSQL `chk_referrals_target_consistency`.
    /// Complexity: O(1) time, O(1) space.
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut errors = Vec::new();
        match self.referral_type {
            ReferralType::Internal => {
                if self.target_department_id.is_none() {
                    errors.push(FieldError {
                        field: "target_department_id".to_string(),
                        code: "REQUIRED_FOR_INTERNAL".to_string(),
                        message: "target_department_id is required for Internal referrals"
                            .to_string(),
                    });
                }
            }
            ReferralType::External => {
                let has_facility = self
                    .external_facility_name
                    .as_deref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false);
                if !has_facility {
                    errors.push(FieldError {
                        field: "external_facility_name".to_string(),
                        code: "REQUIRED_FOR_EXTERNAL".to_string(),
                        message: "external_facility_name is required for External referrals"
                            .to_string(),
                    });
                }
            }
        }
        if self.clinical_summary.trim().chars().count() < 5 {
            errors.push(FieldError {
                field: "clinical_summary".to_string(),
                code: "TOO_SHORT".to_string(),
                message: "clinical_summary must be at least 5 characters".to_string(),
            });
        }
        if self.reason_for_referral.trim().chars().count() < 3 {
            errors.push(FieldError {
                field: "reason_for_referral".to_string(),
                code: "TOO_SHORT".to_string(),
                message: "reason_for_referral must be at least 3 characters".to_string(),
            });
        }
        if !errors.is_empty() {
            return Err(DomainError::ValidationFields {
                detail: "One or more referral fields are invalid".to_string(),
                field_errors: errors,
            });
        }
        Ok(())
    }
}

fn truncate_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn care_plan_derives_tasks_from_meds_and_goals() {
        let input = CarePlanInput {
            assigned_nurse_staff_id: Some(Uuid::now_v7()),
            title: "Cardiology Recovery Plan".to_string(),
            goals: vec![json!({ "title": "Log morning BP", "cadence": "Daily" })],
            lifestyle_instructions: Some("Low sodium diet".to_string()),
            medication_adherence_schedule: vec![
                json!({ "medication": "Atorvastatin 20 mg", "schedule": "Nightly" }),
            ],
            education_handouts: vec![],
            follow_up_due_date: None,
            status: Some(CarePlanStatus::Active),
        };
        assert!(input.validate().is_ok());
        let tasks = input.derive_initial_tasks(Utc::now());
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].task_type, CarePlanTaskType::MedicationReminder);
        assert_eq!(tasks[1].task_type, CarePlanTaskType::VitalCheck);
    }

    #[test]
    fn referral_enforces_internal_and_external_target_rules() {
        let bad_internal = ReferralInput {
            referral_type: ReferralType::Internal,
            target_department_id: None,
            target_doctor_id: None,
            external_specialist_name: None,
            external_facility_name: None,
            external_contact_info: None,
            urgency: ReferralUrgency::Routine,
            clinical_summary: "Elevated LDL on fasting lipid panel".to_string(),
            reason_for_referral: "Cardiology consult".to_string(),
        };
        assert!(bad_internal.validate().is_err());

        let valid_external = ReferralInput {
            referral_type: ReferralType::External,
            external_facility_name: Some("King Faisal Specialist Hospital".to_string()),
            ..bad_internal
        };
        assert!(valid_external.validate().is_ok());
    }
}
