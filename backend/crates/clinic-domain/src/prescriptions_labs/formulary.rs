//! Formulary Drug catalog domain models and validation policies (`SCR-059`, `SCR-033`).

use crate::shared::error::{DomainError, FieldError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormularyDrugView {
    pub id: Uuid,
    pub clinic_id: Option<Uuid>,
    pub generic_name: String,
    pub brand_name: Option<String>,
    pub brand_name_ar: Option<String>,
    pub active_ingredients: Vec<String>,
    pub rxnorm_code: Option<String>,
    pub atc_code: Option<String>,
    pub sfda_code: Option<String>,
    pub strength: String,
    pub dosage_form: String,
    pub route: String,
    pub drug_class: Option<String>,
    pub allergy_cross_reactivity_classes: Vec<String>,
    pub is_controlled_substance: bool,
    pub is_active: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FormularyDrugInput {
    pub generic_name: String,
    pub brand_name: Option<String>,
    pub brand_name_ar: Option<String>,
    #[serde(default)]
    pub active_ingredients: Vec<String>,
    pub rxnorm_code: Option<String>,
    pub atc_code: Option<String>,
    pub sfda_code: Option<String>,
    pub strength: String,
    pub dosage_form: String,
    #[serde(default = "default_route")]
    pub route: String,
    pub drug_class: Option<String>,
    #[serde(default)]
    pub allergy_cross_reactivity_classes: Vec<String>,
    #[serde(default)]
    pub interaction_codes: Option<Vec<Value>>,
    #[serde(default)]
    pub is_controlled_substance: bool,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

fn default_route() -> String {
    "Oral".to_string()
}

fn default_true() -> bool {
    true
}

impl FormularyDrugInput {
    /// Validates OpenAPI and PostgreSQL column constraints for `formulary_drugs`.
    /// Complexity: O(K) time and O(K) space where K = total array elements.
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut errors = Vec::new();
        check_required_len("generic_name", &self.generic_name, 1, 200, &mut errors);
        check_required_len("strength", &self.strength, 1, 64, &mut errors);
        check_required_len("dosage_form", &self.dosage_form, 1, 64, &mut errors);
        check_required_len("route", &self.route, 1, 64, &mut errors);

        check_optional_len("brand_name", self.brand_name.as_deref(), 200, &mut errors);
        check_optional_len(
            "brand_name_ar",
            self.brand_name_ar.as_deref(),
            200,
            &mut errors,
        );
        check_optional_len("rxnorm_code", self.rxnorm_code.as_deref(), 32, &mut errors);
        check_optional_len("atc_code", self.atc_code.as_deref(), 16, &mut errors);
        check_optional_len("sfda_code", self.sfda_code.as_deref(), 64, &mut errors);
        check_optional_len("drug_class", self.drug_class.as_deref(), 100, &mut errors);

        if let Some(codes) = &self.interaction_codes {
            if codes.iter().any(|v| !v.is_object()) {
                errors.push(FieldError {
                    field: "interaction_codes".to_string(),
                    code: "INVALID_OBJECT_ARRAY".to_string(),
                    message: "Each entry in interaction_codes must be a JSON object".to_string(),
                });
            }
        }

        if !errors.is_empty() {
            return Err(DomainError::ValidationFields {
                detail: "One or more formulary drug fields are invalid".to_string(),
                field_errors: errors,
            });
        }
        Ok(())
    }

    /// Trims and deduplicates string tag lists preserving insertion order.
    /// Complexity: O(K) time, O(K) space via HashSet.
    pub fn normalized_ingredients(&self) -> Vec<String> {
        dedup_trimmed(&self.active_ingredients)
    }

    /// Trims and deduplicates CDS cross-reactivity classes preserving insertion order.
    /// Complexity: O(K) time, O(K) space via HashSet.
    pub fn normalized_allergy_classes(&self) -> Vec<String> {
        dedup_trimmed(&self.allergy_cross_reactivity_classes)
    }
}

/// Validates bilingual formulary search query (`minLength: 2` per OpenAPI).
/// Complexity: O(L) time, O(L) space.
pub fn validate_formulary_search_query(raw: &str) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    if trimmed.chars().count() < 2 {
        return Err(DomainError::validation_field(
            "q",
            "TOO_SHORT",
            "Search query must be at least 2 characters",
        ));
    }
    if trimmed.len() > 150 {
        return Err(DomainError::validation_field(
            "q",
            "TOO_LONG",
            "Search query must not exceed 150 characters",
        ));
    }
    Ok(trimmed.to_string())
}

fn dedup_trimmed(items: &[String]) -> Vec<String> {
    let mut seen = HashSet::with_capacity(items.len());
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let trimmed = item.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_ascii_lowercase()) {
            out.push(trimmed.to_string());
        }
    }
    out
}

fn check_required_len(
    field: &str,
    val: &str,
    min: usize,
    max: usize,
    errors: &mut Vec<FieldError>,
) {
    let len = val.trim().chars().count();
    if len < min || len > max {
        errors.push(FieldError {
            field: field.to_string(),
            code: "INVALID_LENGTH".to_string(),
            message: format!("{field} must be between {min} and {max} characters"),
        });
    }
}

fn check_optional_len(field: &str, val: Option<&str>, max: usize, errors: &mut Vec<FieldError>) {
    if let Some(s) = val {
        if s.trim().chars().count() > max {
            errors.push(FieldError {
                field: field.to_string(),
                code: "TOO_LONG".to_string(),
                message: format!("{field} must not exceed {max} characters"),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_drug() -> FormularyDrugInput {
        FormularyDrugInput {
            generic_name: "Amoxicillin".to_string(),
            brand_name: Some("Amoxil".to_string()),
            brand_name_ar: Some("أموكسيل".to_string()),
            active_ingredients: vec![
                "Amoxicillin".to_string(),
                " amoxicillin ".to_string(),
                "Clavulanate".to_string(),
            ],
            rxnorm_code: Some("723".to_string()),
            atc_code: Some("J01CA04".to_string()),
            sfda_code: Some("SFDA-33104".to_string()),
            strength: "500 mg".to_string(),
            dosage_form: "Capsule".to_string(),
            route: "Oral".to_string(),
            drug_class: Some("Penicillin".to_string()),
            allergy_cross_reactivity_classes: vec![
                "Penicillin".to_string(),
                "Beta-Lactam".to_string(),
                "penicillin".to_string(),
            ],
            interaction_codes: Some(vec![json!({ "atc": "B01AA03", "severity": "Moderate" })]),
            is_controlled_substance: false,
            is_active: true,
        }
    }

    #[test]
    fn valid_formulary_drug_normalizes_lists() {
        let drug = sample_drug();
        assert!(drug.validate().is_ok());
        assert_eq!(
            drug.normalized_ingredients(),
            vec!["Amoxicillin", "Clavulanate"]
        );
        assert_eq!(
            drug.normalized_allergy_classes(),
            vec!["Penicillin", "Beta-Lactam"]
        );
    }

    #[test]
    fn rejects_short_search_and_non_object_interactions() {
        assert!(validate_formulary_search_query("a").is_err());
        assert_eq!(validate_formulary_search_query(" أم ").unwrap(), "أم");

        let mut bad = sample_drug();
        bad.interaction_codes = Some(vec![json!("not-an-object")]);
        assert!(bad.validate().is_err());
    }
}
