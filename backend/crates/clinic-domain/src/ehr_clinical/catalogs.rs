//! Admin Clinical Catalog models: ClinicalNoteTemplate & TriageQuestionnaire inputs (`SCR-059`).

use crate::shared::error::{DomainError, FieldError};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClinicalNoteTemplateView {
    pub id: Uuid,
    pub clinic_id: Option<Uuid>,
    pub department_id: Option<Uuid>,
    pub name: String,
    pub name_ar: Option<String>,
    pub specialty_code: Option<String>,
    pub template_schema: Value,
    pub default_soap_sections: Value,
    pub is_active: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClinicalNoteTemplateInput {
    pub department_id: Option<Uuid>,
    pub name: String,
    pub name_ar: Option<String>,
    pub specialty_code: Option<String>,
    #[serde(default = "default_empty_object")]
    pub template_schema: Value,
    #[serde(default = "default_soap_sections")]
    pub default_soap_sections: Value,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TriageQuestionnaireInput {
    pub department_id: Option<Uuid>,
    pub name: String,
    pub name_ar: Option<String>,
    pub questions_schema: Vec<Value>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

fn default_empty_object() -> Value {
    Value::Object(serde_json::Map::new())
}

fn default_soap_sections() -> Value {
    json!({
        "subjective": "",
        "objective": "",
        "assessment": "",
        "plan": ""
    })
}

fn default_true() -> bool {
    true
}

impl ClinicalNoteTemplateInput {
    /// Validates note template metadata and JSON object shapes.
    /// Complexity: O(1) time, O(1) space.
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut errors = Vec::new();
        let name_len = self.name.trim().chars().count();
        if !(2..=150).contains(&name_len) {
            errors.push(FieldError {
                field: "name".to_string(),
                code: "INVALID_LENGTH".to_string(),
                message: "Template name must be between 2 and 150 characters".to_string(),
            });
        }
        if let Some(ar) = &self.name_ar {
            if ar.trim().chars().count() > 150 {
                errors.push(FieldError {
                    field: "name_ar".to_string(),
                    code: "TOO_LONG".to_string(),
                    message: "Arabic template name must not exceed 150 characters".to_string(),
                });
            }
        }
        if let Some(code) = &self.specialty_code {
            if code.trim().chars().count() > 64 {
                errors.push(FieldError {
                    field: "specialty_code".to_string(),
                    code: "TOO_LONG".to_string(),
                    message: "specialty_code must not exceed 64 characters".to_string(),
                });
            }
        }
        if !self.template_schema.is_object() {
            errors.push(FieldError {
                field: "template_schema".to_string(),
                code: "INVALID_OBJECT".to_string(),
                message: "template_schema must be a JSON object".to_string(),
            });
        }
        if !self.default_soap_sections.is_object() {
            errors.push(FieldError {
                field: "default_soap_sections".to_string(),
                code: "INVALID_OBJECT".to_string(),
                message: "default_soap_sections must be a JSON object".to_string(),
            });
        }
        if !errors.is_empty() {
            return Err(DomainError::ValidationFields {
                detail: "One or more clinical note template fields are invalid".to_string(),
                field_errors: errors,
            });
        }
        Ok(())
    }
}

impl TriageQuestionnaireInput {
    /// Validates questionnaire metadata and ensures every question entry is a JSON object.
    /// Complexity: O(Q) time where Q = number of questions, O(1) extra space.
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut errors = Vec::new();
        let name_len = self.name.trim().chars().count();
        if !(2..=150).contains(&name_len) {
            errors.push(FieldError {
                field: "name".to_string(),
                code: "INVALID_LENGTH".to_string(),
                message: "Questionnaire name must be between 2 and 150 characters".to_string(),
            });
        }
        if let Some(ar) = &self.name_ar {
            if ar.trim().chars().count() > 150 {
                errors.push(FieldError {
                    field: "name_ar".to_string(),
                    code: "TOO_LONG".to_string(),
                    message: "Arabic questionnaire name must not exceed 150 characters".to_string(),
                });
            }
        }
        if self.questions_schema.is_empty() {
            errors.push(FieldError {
                field: "questions_schema".to_string(),
                code: "EMPTY_SCHEMA".to_string(),
                message: "questions_schema must contain at least one question object".to_string(),
            });
        } else if self.questions_schema.iter().any(|q| !q.is_object()) {
            errors.push(FieldError {
                field: "questions_schema".to_string(),
                code: "INVALID_QUESTION_ITEM".to_string(),
                message: "Every item in questions_schema must be a JSON object".to_string(),
            });
        }

        if !errors.is_empty() {
            return Err(DomainError::ValidationFields {
                detail: "One or more triage questionnaire fields are invalid".to_string(),
                field_errors: errors,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_template_validation_accepts_valid_and_rejects_bad_schema() {
        let valid = ClinicalNoteTemplateInput {
            department_id: None,
            name: "Cardiology Follow-Up".to_string(),
            name_ar: Some("متابعة أمراض القلب".to_string()),
            specialty_code: Some("CARD".to_string()),
            template_schema: json!({ "fields": ["ecg_rhythm"] }),
            default_soap_sections: default_soap_sections(),
            is_active: true,
        };
        assert!(valid.validate().is_ok());

        let mut bad = valid;
        bad.template_schema = json!(["not-an-object"]);
        assert!(bad.validate().is_err());
    }

    #[test]
    fn triage_questionnaire_requires_non_empty_object_items() {
        let q = TriageQuestionnaireInput {
            department_id: None,
            name: "General Pre-Visit Intake".to_string(),
            name_ar: None,
            questions_schema: vec![json!({ "id": "q1", "label": "Symptom onset days" })],
            is_active: true,
        };
        assert!(q.validate().is_ok());

        let empty = TriageQuestionnaireInput {
            questions_schema: vec![],
            ..q
        };
        assert!(empty.validate().is_err());
    }
}
