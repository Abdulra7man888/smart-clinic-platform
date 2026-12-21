use crate::shared::error::DomainError;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatientSummaryView {
    pub id: Uuid,
    pub mrn: String,
    pub first_name: String,
    pub last_name: String,
    pub full_name_ar: Option<String>,
    pub date_of_birth: NaiveDate,
    pub biological_sex: String,
    pub guardian_patient_id: Option<Uuid>,
    pub guardian_relationship: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatientProfileView {
    #[serde(flatten)]
    pub summary: PatientSummaryView,
    pub registered_clinic_id: Option<Uuid>,
    pub blood_type: Option<String>,
    pub nationality_code: String,
    pub is_vat_exempt_citizen: bool,
    pub national_id_type: Option<String>,
    pub national_id_masked: Option<String>,
    pub contact_email: Option<String>,
    pub contact_phone: Option<String>,
    pub address: Option<String>,
    pub emergency_contact_name: Option<String>,
    pub emergency_contact_phone: Option<String>,
    pub emergency_contact_relation: Option<String>,
    pub chronic_conditions: Vec<Value>,
    pub surgical_history: Vec<Value>,
    pub family_history: Vec<Value>,
    pub immunizations: Vec<Value>,
    pub preferred_pharmacy_name: Option<String>,
    pub preferred_pharmacy_id: Option<String>,
    #[serde(skip_serializing)]
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdatePatientRequest {
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub full_name_ar: Option<String>,
    pub date_of_birth: Option<NaiveDate>,
    pub biological_sex: Option<String>,
    pub blood_type: Option<String>,
    pub national_id_type: Option<String>,
    pub national_id_value: Option<String>,
    pub contact_email: Option<String>,
    pub contact_phone: Option<String>,
    pub address: Option<String>,
    pub emergency_contact_name: Option<String>,
    pub emergency_contact_phone: Option<String>,
    pub emergency_contact_relation: Option<String>,
    pub chronic_conditions: Option<Vec<Value>>,
    pub surgical_history: Option<Vec<Value>>,
    pub family_history: Option<Vec<Value>>,
    pub immunizations: Option<Vec<Value>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateDependentRequest {
    pub guardian_relationship: String,
    pub first_name: String,
    pub last_name: String,
    pub full_name_ar: Option<String>,
    pub date_of_birth: NaiveDate,
    pub biological_sex: String,
    #[serde(default = "default_sa")]
    pub nationality_code: String,
    pub national_id_type: Option<String>,
    pub national_id_value: Option<String>,
}

fn default_sa() -> String {
    "SA".to_string()
}

impl UpdatePatientRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if let Some(sex) = self.biological_sex.as_deref() {
            validate_biological_sex(sex)?;
        }
        if let Some(id_type) = self.national_id_type.as_deref() {
            validate_national_id_type(id_type)?;
        }
        Ok(())
    }
}

fn validate_biological_sex(sex: &str) -> Result<(), DomainError> {
    if !matches!(sex, "Male" | "Female" | "Other" | "Unknown") {
        return Err(DomainError::validation_field(
            "biological_sex",
            "INVALID_BIOLOGICAL_SEX",
            "biological_sex must be Male, Female, Other, or Unknown",
        ));
    }
    Ok(())
}

fn validate_national_id_type(id_type: &str) -> Result<(), DomainError> {
    if !matches!(id_type, "NationalID" | "Iqama" | "Passport") {
        return Err(DomainError::validation_field(
            "national_id_type",
            "INVALID_NATIONAL_ID_TYPE",
            "national_id_type must be NationalID, Iqama, or Passport",
        ));
    }
    Ok(())
}

fn validate_country_code(code: &str) -> Result<(), DomainError> {
    let trimmed = code.trim();
    if trimmed.len() != 2 || !trimmed.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(DomainError::validation_field(
            "nationality_code",
            "INVALID_COUNTRY_CODE",
            "nationality_code must be a 2-letter ISO-3166 country code (e.g., SA)",
        ));
    }
    Ok(())
}

impl CreateDependentRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if !matches!(
            self.guardian_relationship.as_str(),
            "Child" | "Spouse" | "Parent" | "ElderlyDependent" | "LegalWard"
        ) {
            return Err(DomainError::validation_field(
                "guardian_relationship",
                "INVALID_RELATIONSHIP",
                "guardian_relationship must be Child, Spouse, Parent, ElderlyDependent, or LegalWard",
            ));
        }
        if self.first_name.trim().is_empty() || self.last_name.trim().is_empty() {
            return Err(DomainError::validation_field(
                "first_name",
                "NAME_REQUIRED",
                "Dependent first and last name are required",
            ));
        }
        validate_biological_sex(&self.biological_sex)?;
        validate_country_code(&self.nationality_code)?;
        if let Some(id_type) = self.national_id_type.as_deref() {
            validate_national_id_type(id_type)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct WalkInPatientRequest {
    pub first_name: String,
    pub last_name: String,
    pub full_name_ar: Option<String>,
    pub date_of_birth: NaiveDate,
    pub biological_sex: String,
    #[serde(default = "default_sa")]
    pub nationality_code: String,
    #[serde(default)]
    pub is_vat_exempt_citizen: bool,
    pub national_id_type: Option<String>,
    pub national_id_value: Option<String>,
    pub contact_phone: String,
    pub contact_email: Option<String>,
}

impl WalkInPatientRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.first_name.trim().is_empty()
            || self.last_name.trim().is_empty()
            || self.contact_phone.trim().is_empty()
        {
            return Err(DomainError::validation_field(
                "contact_phone",
                "WALKIN_FIELDS_REQUIRED",
                "first_name, last_name, and contact_phone are required for walk-in registration",
            ));
        }
        validate_biological_sex(&self.biological_sex)?;
        validate_country_code(&self.nationality_code)?;
        if let Some(id_type) = self.national_id_type.as_deref() {
            validate_national_id_type(id_type)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PatientDashboardView {
    pub next_appointment: Option<Value>,
    pub pending_triage_count: i64,
    pub unpaid_invoices_count: i64,
    pub active_prescriptions_count: i64,
    pub unread_notifications_count: i64,
}

/// Masks a decrypted National ID / Iqama / Passport so only the last 4 characters are shown.
/// Complexity: O(L) time, O(L) space.
pub fn mask_national_id(raw: &str) -> String {
    let trimmed = raw.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 4 {
        return "****".to_string();
    }
    let visible: String = chars[chars.len() - 4..].iter().collect();
    format!("{}{}", "*".repeat(chars.len() - 4), visible)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn national_id_masking_preserves_only_last_4() {
        assert_eq!(mask_national_id("1029384756"), "******4756");
        assert_eq!(mask_national_id("1234"), "****");
    }
}
