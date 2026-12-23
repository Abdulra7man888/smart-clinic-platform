//! Pure domain models, LabOrder Lifecycle FSM (`Ordered -> SampleCollected -> ResultReceived -> ReviewedByDoctor`,
//! `Ordered -> Cancelled`), and structured biomarker validation (`FR-5.4`, `SCR-023`, `SCR-034`).

use crate::{
    ehr_clinical::{care_plans_referrals::ReferralUrgency, chart::LabOrderView},
    shared::error::{DomainError, FieldError},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LabOrderCategory {
    Laboratory,
    Imaging,
    Pathology,
}

impl LabOrderCategory {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Laboratory => "Laboratory",
            Self::Imaging => "Imaging",
            Self::Pathology => "Pathology",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LabOrderStatus {
    Ordered,
    SampleCollected,
    ResultReceived,
    ReviewedByDoctor,
    Cancelled,
}

impl LabOrderStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Ordered => "Ordered",
            Self::SampleCollected => "SampleCollected",
            Self::ResultReceived => "ResultReceived",
            Self::ReviewedByDoctor => "ReviewedByDoctor",
            Self::Cancelled => "Cancelled",
        }
    }

    pub fn from_pg_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "Ordered" => Ok(Self::Ordered),
            "SampleCollected" => Ok(Self::SampleCollected),
            "ResultReceived" => Ok(Self::ResultReceived),
            "ReviewedByDoctor" => Ok(Self::ReviewedByDoctor),
            "Cancelled" => Ok(Self::Cancelled),
            other => Err(DomainError::Internal(format!(
                "invalid lab_order_status from database: {other}"
            ))),
        }
    }

    pub fn parse_filter(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "Ordered" => Ok(Self::Ordered),
            "SampleCollected" => Ok(Self::SampleCollected),
            "ResultReceived" => Ok(Self::ResultReceived),
            "ReviewedByDoctor" => Ok(Self::ReviewedByDoctor),
            "Cancelled" => Ok(Self::Cancelled),
            _ => Err(DomainError::validation_field(
                "status",
                "INVALID_LAB_ORDER_STATUS",
                "status must be Ordered, SampleCollected, ResultReceived, ReviewedByDoctor, or Cancelled",
            )),
        }
    }

    /// Explicit FSM check: `Ordered -> SampleCollected`.
    pub fn require_sample_collectable(self) -> Result<(), DomainError> {
        if self == Self::Ordered {
            Ok(())
        } else {
            Err(DomainError::StateMachineViolation {
                public_detail: format!(
                    "Cannot mark sample collected when order status is {}",
                    self.as_pg_str()
                ),
                internal_detail: format!("illegal SampleCollected transition from {self:?}"),
            })
        }
    }

    /// Explicit FSM check: `SampleCollected -> ResultReceived` (or supplemental results while `ResultReceived`).
    pub fn require_results_ingestable(self) -> Result<(), DomainError> {
        if matches!(self, Self::SampleCollected | Self::ResultReceived) {
            Ok(())
        } else {
            Err(DomainError::StateMachineViolation {
                public_detail: format!(
                    "Lab results require specimen collection first; current status is {}",
                    self.as_pg_str()
                ),
                internal_detail: format!("illegal ResultReceived transition from {self:?}"),
            })
        }
    }

    /// Explicit FSM check: `ResultReceived -> ReviewedByDoctor`.
    pub fn require_reviewable(self) -> Result<(), DomainError> {
        if self == Self::ResultReceived {
            Ok(())
        } else {
            Err(DomainError::StateMachineViolation {
                public_detail: format!(
                    "Only orders in ResultReceived status can be signed off; current status is {}",
                    self.as_pg_str()
                ),
                internal_detail: format!("illegal ReviewedByDoctor transition from {self:?}"),
            })
        }
    }

    /// Explicit FSM check: `Ordered -> Cancelled`.
    pub fn require_cancellable(self) -> Result<(), DomainError> {
        if self == Self::Ordered {
            Ok(())
        } else {
            Err(DomainError::StateMachineViolation {
                public_detail: format!(
                    "Lab order cannot be cancelled once sample is collected or completed (status: {})",
                    self.as_pg_str()
                ),
                internal_detail: format!("illegal Cancelled transition from {self:?}"),
            })
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LabAbnormalFlag {
    Normal,
    Low,
    High,
    CriticalLow,
    CriticalHigh,
    Abnormal,
}

impl LabAbnormalFlag {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Low => "Low",
            Self::High => "High",
            Self::CriticalLow => "CriticalLow",
            Self::CriticalHigh => "CriticalHigh",
            Self::Abnormal => "Abnormal",
        }
    }

    /// Mirrors PostgreSQL `chk_lab_results_abnormal_flag_sync` invariant.
    pub fn is_abnormal(self) -> bool {
        self != Self::Normal
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim() {
            "Low" => Self::Low,
            "High" => Self::High,
            "CriticalLow" => Self::CriticalLow,
            "CriticalHigh" => Self::CriticalHigh,
            "Abnormal" => Self::Abnormal,
            _ => Self::Normal,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct LabOrderInput {
    pub order_category: LabOrderCategory,
    pub test_code: String,
    pub test_name: String,
    #[serde(default = "default_routine")]
    pub priority: ReferralUrgency,
    pub clinical_indication: Option<String>,
    #[serde(default)]
    pub fasting_required: bool,
}

fn default_routine() -> ReferralUrgency {
    ReferralUrgency::Routine
}

impl LabOrderInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut errors = Vec::new();
        if !(1..=64).contains(&self.test_code.trim().chars().count()) {
            errors.push(FieldError {
                field: "test_code".to_string(),
                code: "INVALID_LENGTH".to_string(),
                message: "test_code must be between 1 and 64 characters".to_string(),
            });
        }
        if !(2..=255).contains(&self.test_name.trim().chars().count()) {
            errors.push(FieldError {
                field: "test_name".to_string(),
                code: "INVALID_LENGTH".to_string(),
                message: "test_name must be between 2 and 255 characters".to_string(),
            });
        }
        if let Some(ind) = &self.clinical_indication {
            if ind.trim().chars().count() > 2000 {
                errors.push(FieldError {
                    field: "clinical_indication".to_string(),
                    code: "TOO_LONG".to_string(),
                    message: "clinical_indication must not exceed 2000 characters".to_string(),
                });
            }
        }
        if !errors.is_empty() {
            return Err(DomainError::ValidationFields {
                detail: "One or more lab order fields are invalid".to_string(),
                field_errors: errors,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SampleCollectedInput {
    pub external_lab_name: Option<String>,
    pub external_order_ref: Option<String>,
    pub sample_collected_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LabResultInput {
    pub attachment_id: Option<Uuid>,
    pub biomarker_code: Option<String>,
    pub biomarker_name: String,
    pub value_numeric: Option<f64>,
    pub value_text: Option<String>,
    pub unit: Option<String>,
    pub reference_range_low: Option<f64>,
    pub reference_range_high: Option<f64>,
    pub reference_range_text: Option<String>,
    pub abnormal_flag: LabAbnormalFlag,
    pub observed_at: Option<DateTime<Utc>>,
}

impl LabResultInput {
    /// Mirrors `chk_lab_results_value_present` and `chk_lab_results_ref_range_order`.
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut errors = Vec::new();
        if !(2..=200).contains(&self.biomarker_name.trim().chars().count()) {
            errors.push(FieldError {
                field: "biomarker_name".to_string(),
                code: "INVALID_LENGTH".to_string(),
                message: "biomarker_name must be between 2 and 200 characters".to_string(),
            });
        }
        let has_text = self
            .value_text
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if self.value_numeric.is_none() && !has_text {
            errors.push(FieldError {
                field: "value_numeric".to_string(),
                code: "VALUE_REQUIRED".to_string(),
                message: "Either value_numeric or value_text must be provided".to_string(),
            });
        }
        if let Some(v) = self.value_numeric {
            if !v.is_finite() {
                errors.push(FieldError {
                    field: "value_numeric".to_string(),
                    code: "INVALID_NUMBER".to_string(),
                    message: "value_numeric must be a finite number".to_string(),
                });
            }
        }
        if let (Some(lo), Some(hi)) = (self.reference_range_low, self.reference_range_high) {
            if !lo.is_finite() || !hi.is_finite() || hi < lo {
                errors.push(FieldError {
                    field: "reference_range_high".to_string(),
                    code: "INVALID_RANGE".to_string(),
                    message:
                        "reference_range_high must be greater than or equal to reference_range_low"
                            .to_string(),
                });
            }
        }
        if !errors.is_empty() {
            return Err(DomainError::ValidationFields {
                detail: "One or more lab result fields are invalid".to_string(),
                field_errors: errors,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct IngestLabResultsInput {
    pub results: Vec<LabResultInput>,
}

impl IngestLabResultsInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.results.is_empty() || self.results.len() > 100 {
            return Err(DomainError::validation_field(
                "results",
                "INVALID_LENGTH",
                "results must contain between 1 and 100 biomarker entries",
            ));
        }
        for r in &self.results {
            r.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ReviewLabOrderInput {
    pub doctor_comment: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CancelLabOrderInput {
    pub cancellation_reason: String,
}

impl CancelLabOrderInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        let len = self.cancellation_reason.trim().chars().count();
        if !(3..=2000).contains(&len) {
            return Err(DomainError::validation_field(
                "cancellation_reason",
                "INVALID_LENGTH",
                "cancellation_reason must be between 3 and 2000 characters",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RegisterExternalLabUploadInput {
    pub attachment_id: Uuid,
    pub lab_order_id: Option<Uuid>,
    #[serde(default = "default_true")]
    pub trigger_ai_ocr: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct LabWebhookInput {
    pub order_number: String,
    pub external_order_ref: Option<String>,
    pub results: Vec<LabResultInput>,
}

impl LabWebhookInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.order_number.trim().is_empty() {
            return Err(DomainError::validation_field(
                "order_number",
                "REQUIRED",
                "order_number is required",
            ));
        }
        if self.results.is_empty() || self.results.len() > 100 {
            return Err(DomainError::validation_field(
                "results",
                "INVALID_LENGTH",
                "results must contain between 1 and 100 biomarker entries",
            ));
        }
        for r in &self.results {
            r.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabResultView {
    pub id: Uuid,
    pub lab_order_id: Uuid,
    pub attachment_id: Option<Uuid>,
    pub biomarker_code: Option<String>,
    pub biomarker_name: String,
    pub value_numeric: Option<f64>,
    pub value_text: Option<String>,
    pub unit: Option<String>,
    pub reference_range_low: Option<f64>,
    pub reference_range_high: Option<f64>,
    pub reference_range_text: Option<String>,
    pub abnormal_flag: String,
    pub is_abnormal: bool,
    pub extracted_by_ai_ocr: bool,
    pub ocr_confidence: Option<f64>,
    pub observed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IngestLabResultsResponse {
    pub lab_order: LabOrderView,
    pub results: Vec<LabResultView>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lab_order_fsm_enforces_canonical_transitions() {
        assert!(LabOrderStatus::Ordered.require_sample_collectable().is_ok());
        assert!(LabOrderStatus::Ordered.require_cancellable().is_ok());
        assert!(LabOrderStatus::Ordered
            .require_results_ingestable()
            .is_err());
        assert!(LabOrderStatus::SampleCollected
            .require_results_ingestable()
            .is_ok());
        assert!(LabOrderStatus::SampleCollected
            .require_cancellable()
            .is_err());
        assert!(LabOrderStatus::ResultReceived.require_reviewable().is_ok());
        assert!(LabOrderStatus::ReviewedByDoctor
            .require_reviewable()
            .is_err());
    }

    #[test]
    fn lab_result_validates_value_presence_and_reference_range() {
        let valid = LabResultInput {
            attachment_id: None,
            biomarker_code: Some("2089-1".to_string()),
            biomarker_name: "LDL Cholesterol".to_string(),
            value_numeric: Some(142.0),
            value_text: None,
            unit: Some("mg/dL".to_string()),
            reference_range_low: Some(0.0),
            reference_range_high: Some(100.0),
            reference_range_text: Some("< 100 mg/dL".to_string()),
            abnormal_flag: LabAbnormalFlag::High,
            observed_at: None,
        };
        assert!(valid.validate().is_ok());
        assert!(valid.abnormal_flag.is_abnormal());
        assert!(!LabAbnormalFlag::Normal.is_abnormal());

        let bad_range = LabResultInput {
            reference_range_low: Some(120.0),
            reference_range_high: Some(100.0),
            ..valid.clone()
        };
        assert!(bad_range.validate().is_err());

        let empty_val = LabResultInput {
            value_numeric: None,
            value_text: None,
            ..valid
        };
        assert!(empty_val.validate().is_err());
    }
}
