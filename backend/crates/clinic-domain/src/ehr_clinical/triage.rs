//! Pre-Visit Triage Questionnaire, TriageIntake & Clinical Vitals Validation Policy
//! (`SCR-015`, `SCR-041`, `SCR-042`).

use crate::shared::error::{DomainError, FieldError};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TriageSeverity {
    Mild,
    Moderate,
    Severe,
    Critical,
}

impl TriageSeverity {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Mild => "Mild",
            Self::Moderate => "Moderate",
            Self::Severe => "Severe",
            Self::Critical => "Critical",
        }
    }

    pub fn from_pg_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "Mild" => Ok(Self::Mild),
            "Moderate" => Ok(Self::Moderate),
            "Severe" => Ok(Self::Severe),
            "Critical" => Ok(Self::Critical),
            other => Err(DomainError::Internal(format!(
                "invalid triage_severity from database: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VitalsSource {
    PatientSelfReported,
    NurseVerified,
}

impl VitalsSource {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::PatientSelfReported => "PatientSelfReported",
            Self::NurseVerified => "NurseVerified",
        }
    }

    pub fn from_pg_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "PatientSelfReported" => Ok(Self::PatientSelfReported),
            "NurseVerified" => Ok(Self::NurseVerified),
            other => Err(DomainError::Internal(format!(
                "invalid vitals_source from database: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriageQuestionnaireView {
    pub id: Uuid,
    pub clinic_id: Option<Uuid>,
    pub department_id: Option<Uuid>,
    pub name: String,
    pub name_ar: Option<String>,
    pub version: i32,
    pub questions_schema: Vec<Value>,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriageIntakeView {
    pub id: Uuid,
    pub appointment_id: Uuid,
    pub encounter_id: Option<Uuid>,
    pub patient_id: Uuid,
    pub reviewed_by_staff_id: Option<Uuid>,
    pub chief_complaint: String,
    pub symptom_severity: TriageSeverity,
    pub questionnaire_responses: Value,
    pub ai_intake_summary: Option<String>,
    pub bp_systolic: Option<i16>,
    pub bp_diastolic: Option<i16>,
    pub heart_rate_bpm: Option<i16>,
    pub temperature_c: Option<f64>,
    pub respiratory_rate: Option<i16>,
    pub spo2_percent: Option<i16>,
    pub weight_kg: Option<f64>,
    pub height_cm: Option<f64>,
    pub vitals_source: VitalsSource,
    pub urgent_flag: bool,
    pub urgent_notes: Option<String>,
    pub submitted_at: DateTime<Utc>,
    pub reviewed_at: Option<DateTime<Utc>>,
    /// Used internally to compute RFC 7232 weak ETag (`W/"<epoch_ms>"`).
    #[serde(skip_serializing)]
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TriageIntakeInput {
    pub questionnaire_id: Option<Uuid>,
    pub chief_complaint: String,
    pub symptom_severity: TriageSeverity,
    #[serde(default = "default_empty_object")]
    pub questionnaire_responses: Value,
    pub bp_systolic: Option<i16>,
    pub bp_diastolic: Option<i16>,
    pub heart_rate_bpm: Option<i16>,
    pub temperature_c: Option<f64>,
    pub respiratory_rate: Option<i16>,
    pub spo2_percent: Option<i16>,
    pub weight_kg: Option<f64>,
    pub height_cm: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NurseTriageUpdateInput {
    #[serde(flatten)]
    pub intake: TriageIntakeInput,
    pub urgent_flag: Option<bool>,
    pub urgent_notes: Option<String>,
}

fn default_empty_object() -> Value {
    Value::Object(serde_json::Map::new())
}

/// Clinical red-flag assessment derived purely from triage vitals and severity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClinicalRedFlagAssessment {
    pub is_urgent: bool,
    pub reasons: Vec<String>,
}

impl TriageIntakeInput {
    /// Validates chief complaint, JSON responses shape, and all physiological vitals bounds
    /// mirroring PostgreSQL `triage_intakes` CHECK constraints (`0005_ehr_clinical.sql`).
    /// Complexity: O(1) time, O(1) space.
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut errors = Vec::new();
        let complaint = self.chief_complaint.trim();
        if complaint.len() < 3 {
            errors.push(FieldError {
                field: "chief_complaint".to_string(),
                code: "TOO_SHORT".to_string(),
                message: "Chief complaint must be at least 3 characters".to_string(),
            });
        } else if complaint.len() > 2000 {
            errors.push(FieldError {
                field: "chief_complaint".to_string(),
                code: "TOO_LONG".to_string(),
                message: "Chief complaint must not exceed 2000 characters".to_string(),
            });
        }

        if !self.questionnaire_responses.is_object() {
            errors.push(FieldError {
                field: "questionnaire_responses".to_string(),
                code: "INVALID_OBJECT".to_string(),
                message: "questionnaire_responses must be a JSON object".to_string(),
            });
        }

        validate_i16_range(
            self.bp_systolic,
            40,
            300,
            "bp_systolic",
            "Systolic blood pressure must be between 40 and 300 mmHg",
            &mut errors,
        );
        validate_i16_range(
            self.bp_diastolic,
            20,
            200,
            "bp_diastolic",
            "Diastolic blood pressure must be between 20 and 200 mmHg",
            &mut errors,
        );
        if let (Some(sys), Some(dia)) = (self.bp_systolic, self.bp_diastolic) {
            if sys <= dia {
                errors.push(FieldError {
                    field: "bp_systolic".to_string(),
                    code: "INVALID_BP_ORDER".to_string(),
                    message: "Systolic BP must be strictly greater than diastolic BP".to_string(),
                });
            }
        }
        validate_i16_range(
            self.heart_rate_bpm,
            20,
            260,
            "heart_rate_bpm",
            "Heart rate must be between 20 and 260 bpm",
            &mut errors,
        );
        validate_f64_range(
            self.temperature_c,
            30.0,
            45.0,
            "temperature_c",
            "Body temperature must be between 30.0 and 45.0 °C",
            &mut errors,
        );
        validate_i16_range(
            self.respiratory_rate,
            4,
            80,
            "respiratory_rate",
            "Respiratory rate must be between 4 and 80 breaths/min",
            &mut errors,
        );
        validate_i16_range(
            self.spo2_percent,
            40,
            100,
            "spo2_percent",
            "SpO2 saturation must be between 40 and 100%",
            &mut errors,
        );
        validate_f64_range(
            self.weight_kg,
            0.5,
            500.0,
            "weight_kg",
            "Weight must be between 0.5 and 500.0 kg",
            &mut errors,
        );
        validate_f64_range(
            self.height_cm,
            20.0,
            280.0,
            "height_cm",
            "Height must be between 20.0 and 280.0 cm",
            &mut errors,
        );

        if !errors.is_empty() {
            return Err(DomainError::ValidationFields {
                detail: "One or more triage vitals or intake fields are invalid".to_string(),
                field_errors: errors,
            });
        }
        Ok(())
    }

    /// Evaluates deterministic clinical escalation red flags from severity & physiological vitals.
    /// Complexity: O(1) time, O(1) space.
    pub fn assess_red_flags(&self) -> ClinicalRedFlagAssessment {
        let mut reasons = Vec::new();
        if self.symptom_severity == TriageSeverity::Critical {
            reasons.push("Critical symptom severity reported".to_string());
        }
        if let Some(spo2) = self.spo2_percent {
            if spo2 < 92 {
                reasons.push(format!("Hypoxemia alert (SpO2 {spo2}%)"));
            }
        }
        if let Some(sys) = self.bp_systolic {
            if sys >= 180 {
                reasons.push(format!("Hypertensive crisis range (SBP {sys} mmHg)"));
            } else if sys < 85 {
                reasons.push(format!("Hypotension alert (SBP {sys} mmHg)"));
            }
        }
        if let Some(hr) = self.heart_rate_bpm {
            if hr >= 130 {
                reasons.push(format!("Severe tachycardia (HR {hr} bpm)"));
            } else if hr <= 45 {
                reasons.push(format!("Severe bradycardia (HR {hr} bpm)"));
            }
        }
        if let Some(temp) = self.temperature_c {
            if temp >= 39.5 {
                reasons.push(format!("High-grade fever ({temp:.1} °C)"));
            } else if temp < 35.0 {
                reasons.push(format!("Hypothermia alert ({temp:.1} °C)"));
            }
        }
        if let Some(rr) = self.respiratory_rate {
            if rr >= 28 {
                reasons.push(format!("Tachypnea alert (RR {rr}/min)"));
            }
        }

        ClinicalRedFlagAssessment {
            is_urgent: !reasons.is_empty(),
            reasons,
        }
    }
}

impl NurseTriageUpdateInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        self.intake.validate()?;
        if let Some(notes) = &self.urgent_notes {
            if notes.trim().len() > 2000 {
                return Err(DomainError::validation_field(
                    "urgent_notes",
                    "TOO_LONG",
                    "Urgent notes must not exceed 2000 characters",
                ));
            }
        }
        Ok(())
    }
}

/// Builds a concise, structured clinical intake brief from complaint, severity, vitals, and red flags.
/// Complexity: O(K) where K = number of questionnaire response keys, O(K) space.
pub fn build_deterministic_intake_summary(
    input: &TriageIntakeInput,
    red_flags: &ClinicalRedFlagAssessment,
) -> String {
    let mut parts = vec![format!(
        "{} severity — Chief complaint: {}",
        input.symptom_severity.as_pg_str(),
        input.chief_complaint.trim()
    )];

    let mut vitals = Vec::new();
    if let (Some(s), Some(d)) = (input.bp_systolic, input.bp_diastolic) {
        vitals.push(format!("BP {s}/{d} mmHg"));
    }
    if let Some(hr) = input.heart_rate_bpm {
        vitals.push(format!("HR {hr} bpm"));
    }
    if let Some(temp) = input.temperature_c {
        vitals.push(format!("Temp {temp:.1} °C"));
    }
    if let Some(spo2) = input.spo2_percent {
        vitals.push(format!("SpO2 {spo2}%"));
    }
    if let Some(rr) = input.respiratory_rate {
        vitals.push(format!("RR {rr}/min"));
    }
    if !vitals.is_empty() {
        parts.push(format!("Vitals: {}", vitals.join(", ")));
    }
    if let Some(obj) = input.questionnaire_responses.as_object() {
        if !obj.is_empty() {
            parts.push(format!("Questionnaire items answered: {}", obj.len()));
        }
    }
    if red_flags.is_urgent {
        parts.push(format!("Clinical alerts: {}", red_flags.reasons.join("; ")));
    }
    parts.join(". ")
}

fn validate_i16_range(
    val: Option<i16>,
    min: i16,
    max: i16,
    field: &str,
    msg: &str,
    errors: &mut Vec<FieldError>,
) {
    if let Some(v) = val {
        if v < min || v > max {
            errors.push(FieldError {
                field: field.to_string(),
                code: "OUT_OF_RANGE".to_string(),
                message: msg.to_string(),
            });
        }
    }
}

fn validate_f64_range(
    val: Option<f64>,
    min: f64,
    max: f64,
    field: &str,
    msg: &str,
    errors: &mut Vec<FieldError>,
) {
    if let Some(v) = val {
        if !v.is_finite() || v < min || v > max {
            errors.push(FieldError {
                field: field.to_string(),
                code: "OUT_OF_RANGE".to_string(),
                message: msg.to_string(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_input() -> TriageIntakeInput {
        TriageIntakeInput {
            questionnaire_id: None,
            chief_complaint: "Persistent chest tightness on exertion for 2 days".to_string(),
            symptom_severity: TriageSeverity::Moderate,
            questionnaire_responses: json!({ "onset_days": 2, "chest_pain": true }),
            bp_systolic: Some(128),
            bp_diastolic: Some(82),
            heart_rate_bpm: Some(78),
            temperature_c: Some(36.8),
            respiratory_rate: Some(16),
            spo2_percent: Some(98),
            weight_kg: Some(76.5),
            height_cm: Some(175.0),
        }
    }

    #[test]
    fn valid_vitals_pass_and_have_no_red_flags() {
        let input = sample_input();
        assert!(input.validate().is_ok());
        let flags = input.assess_red_flags();
        assert!(!flags.is_urgent);
        let summary = build_deterministic_intake_summary(&input, &flags);
        assert!(summary.contains("BP 128/82 mmHg"));
        assert!(summary.contains("Questionnaire items answered: 2"));
    }

    #[test]
    fn systolic_less_than_diastolic_is_rejected() {
        let mut input = sample_input();
        input.bp_systolic = Some(80);
        input.bp_diastolic = Some(90);
        let err = input.validate().expect_err("invalid BP ordering must fail");
        assert_eq!(err.canonical_code(), "VALIDATION_ERROR");
    }

    #[test]
    fn out_of_range_vitals_are_rejected() {
        let mut input = sample_input();
        input.spo2_percent = Some(105);
        input.temperature_c = Some(48.0);
        assert!(input.validate().is_err());
    }

    #[test]
    fn hypoxemia_and_hypertensive_crisis_trigger_red_flags() {
        let mut input = sample_input();
        input.spo2_percent = Some(89);
        input.bp_systolic = Some(192);
        assert!(input.validate().is_ok());
        let flags = input.assess_red_flags();
        assert!(flags.is_urgent);
        assert_eq!(flags.reasons.len(), 2);
    }
}
