//! Longitudinal Patient Allergy models, validation & collection ETag calculation
//! (`SCR-026`, `SCR-027`, `SCR-031`, `SCR-037B`, `SCR-042`).

use crate::shared::{
    error::{DomainError, FieldError},
    etag::format_weak_etag,
};
use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AllergenType {
    Drug,
    Food,
    Environmental,
    Latex,
    Other,
}

impl AllergenType {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Drug => "Drug",
            Self::Food => "Food",
            Self::Environmental => "Environmental",
            Self::Latex => "Latex",
            Self::Other => "Other",
        }
    }

    pub fn from_pg_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "Drug" => Ok(Self::Drug),
            "Food" => Ok(Self::Food),
            "Environmental" => Ok(Self::Environmental),
            "Latex" => Ok(Self::Latex),
            "Other" => Ok(Self::Other),
            other => Err(DomainError::Internal(format!(
                "invalid allergen_type from database: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AllergySeverity {
    Mild,
    Moderate,
    Severe,
    LifeThreatening,
}

impl AllergySeverity {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Mild => "Mild",
            Self::Moderate => "Moderate",
            Self::Severe => "Severe",
            Self::LifeThreatening => "LifeThreatening",
        }
    }

    pub fn from_pg_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "Mild" => Ok(Self::Mild),
            "Moderate" => Ok(Self::Moderate),
            "Severe" => Ok(Self::Severe),
            "LifeThreatening" => Ok(Self::LifeThreatening),
            other => Err(DomainError::Internal(format!(
                "invalid allergy_severity from database: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AllergyStatus {
    Active,
    Inactive,
    Refuted,
}

impl AllergyStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Inactive => "Inactive",
            Self::Refuted => "Refuted",
        }
    }

    pub fn from_pg_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "Active" => Ok(Self::Active),
            "Inactive" => Ok(Self::Inactive),
            "Refuted" => Ok(Self::Refuted),
            other => Err(DomainError::Internal(format!(
                "invalid allergy_status from database: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllergyView {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub allergen_name: String,
    pub allergen_type: AllergenType,
    pub rxnorm_or_atc_code: Option<String>,
    pub reaction: String,
    pub severity: AllergySeverity,
    pub status: AllergyStatus,
    pub onset_date: Option<NaiveDate>,
    pub verified_by_doctor_id: Option<Uuid>,
    /// Internal timestamp for RFC 7232 weak ETag (`W/"<epoch_ms>"`).
    #[serde(skip_serializing)]
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AllergyInput {
    pub allergen_name: String,
    pub allergen_type: AllergenType,
    pub rxnorm_or_atc_code: Option<String>,
    pub reaction: String,
    pub severity: AllergySeverity,
    pub status: Option<AllergyStatus>,
    pub onset_date: Option<NaiveDate>,
}

impl AllergyInput {
    /// Validates allergy fields against database and clinical length limits.
    /// Complexity: O(1) time, O(1) space.
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut errors = Vec::new();
        let name_len = self.allergen_name.trim().chars().count();
        if !(1..=200).contains(&name_len) {
            errors.push(FieldError {
                field: "allergen_name".to_string(),
                code: "INVALID_LENGTH".to_string(),
                message: "Allergen name must be between 1 and 200 characters".to_string(),
            });
        }
        let reaction_len = self.reaction.trim().chars().count();
        if !(1..=2000).contains(&reaction_len) {
            errors.push(FieldError {
                field: "reaction".to_string(),
                code: "INVALID_LENGTH".to_string(),
                message: "Reaction description must be between 1 and 2000 characters".to_string(),
            });
        }
        if let Some(code) = &self.rxnorm_or_atc_code {
            if code.trim().chars().count() > 32 {
                errors.push(FieldError {
                    field: "rxnorm_or_atc_code".to_string(),
                    code: "TOO_LONG".to_string(),
                    message: "rxnorm_or_atc_code must not exceed 32 characters".to_string(),
                });
            }
        }
        if !errors.is_empty() {
            return Err(DomainError::ValidationFields {
                detail: "One or more allergy fields are invalid".to_string(),
                field_errors: errors,
            });
        }
        Ok(())
    }
}

/// Computes a deterministic weak ETag for a patient's allergy collection from max `updated_at`.
/// Complexity: O(N) time, O(1) space.
pub fn compute_collection_etag(allergies: &[AllergyView]) -> String {
    let latest = allergies
        .iter()
        .map(|a| a.updated_at)
        .max()
        .unwrap_or_else(|| Utc.timestamp_millis_opt(0).single().unwrap_or_default());
    format_weak_etag(latest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_allergy_input_and_computes_collection_etag() {
        let input = AllergyInput {
            allergen_name: "Penicillin".to_string(),
            allergen_type: AllergenType::Drug,
            rxnorm_or_atc_code: Some("J01CA04".to_string()),
            reaction: "Hives and airway swelling".to_string(),
            severity: AllergySeverity::Severe,
            status: Some(AllergyStatus::Active),
            onset_date: None,
        };
        assert!(input.validate().is_ok());

        let empty_etag = compute_collection_etag(&[]);
        assert_eq!(empty_etag, "W/\"0\"");

        let mut bad = input;
        bad.allergen_name = "   ".to_string();
        assert!(bad.validate().is_err());
    }
}
