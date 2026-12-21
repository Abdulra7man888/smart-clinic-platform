use crate::shared::{auth::Locale, error::DomainError};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClinicView {
    pub id: Uuid,
    pub name: String,
    pub name_ar: String,
    pub slug: String,
    pub logo_url: Option<String>,
    pub primary_color: String,
    pub tax_registration_number: Option<String>,
    pub commercial_registration_number: Option<String>,
    pub default_currency: String,
    pub default_timezone: String,
    pub default_locale: Locale,
    pub cancellation_free_window_hours: i16,
    pub no_show_grace_minutes: i16,
    pub late_cancel_fee_percent: f64,
    pub break_glass_ttl_minutes: i16,
    pub retention_years_clinical: i16,
    pub retention_years_financial: i16,
    pub notification_channels_config: Value,
    pub status: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClinicInput {
    pub name: String,
    pub name_ar: String,
    pub slug: String,
    pub logo_url: Option<String>,
    #[serde(default = "default_teal")]
    pub primary_color: String,
    pub tax_registration_number: Option<String>,
    pub commercial_registration_number: Option<String>,
}

fn default_teal() -> String {
    "#007A78".to_string()
}

impl ClinicInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.name.trim().is_empty() || self.name_ar.trim().is_empty() {
            return Err(DomainError::validation_field(
                "name",
                "NAME_REQUIRED",
                "Both English and Arabic clinic names are required",
            ));
        }
        let slug = self.slug.trim();
        if slug.len() < 2 || !slug.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(DomainError::validation_field(
                "slug",
                "INVALID_SLUG",
                "Slug must contain only letters, digits, and hyphens",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClinicSettingsUpdate {
    pub name: Option<String>,
    pub name_ar: Option<String>,
    pub logo_url: Option<String>,
    pub primary_color: Option<String>,
    pub default_locale: Option<Locale>,
    pub cancellation_free_window_hours: Option<i16>,
    pub no_show_grace_minutes: Option<i16>,
    pub late_cancel_fee_percent: Option<f64>,
    pub break_glass_ttl_minutes: Option<i16>,
    pub retention_years_clinical: Option<i16>,
    pub retention_years_financial: Option<i16>,
    pub notification_channels_config: Option<Value>,
}

impl ClinicSettingsUpdate {
    pub fn validate(&self) -> Result<(), DomainError> {
        if let Some(ttl) = self.break_glass_ttl_minutes {
            if !(15..=60).contains(&ttl) {
                return Err(DomainError::validation_field(
                    "break_glass_ttl_minutes",
                    "OUT_OF_RANGE",
                    "break_glass_ttl_minutes must be between 15 and 60 minutes (AD-12)",
                ));
            }
        }
        if let Some(pct) = self.late_cancel_fee_percent {
            if !(0.0..=100.0).contains(&pct) {
                return Err(DomainError::validation_field(
                    "late_cancel_fee_percent",
                    "OUT_OF_RANGE",
                    "late_cancel_fee_percent must be between 0 and 100",
                ));
            }
        }
        if let Some(yrs) = self.retention_years_clinical {
            if yrs < 5 {
                return Err(DomainError::validation_field(
                    "retention_years_clinical",
                    "MIN_RETENTION",
                    "Clinical retention must be at least 5 years",
                ));
            }
        }
        if let Some(yrs) = self.retention_years_financial {
            if yrs < 5 {
                return Err(DomainError::validation_field(
                    "retention_years_financial",
                    "MIN_RETENTION",
                    "Financial retention must be at least 5 years",
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BranchView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub name: String,
    pub name_ar: String,
    pub code: String,
    pub branch_type: String,
    pub address_line1: Option<String>,
    pub city: Option<String>,
    pub country_code: String,
    pub timezone: String,
    pub phone: Option<String>,
    pub operating_hours: Value,
    pub is_active: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BranchInput {
    pub name: String,
    pub name_ar: String,
    pub code: String,
    pub branch_type: String,
    pub address_line1: Option<String>,
    pub city: Option<String>,
    #[serde(default = "default_tz")]
    pub timezone: String,
    pub phone: Option<String>,
    #[serde(default)]
    pub operating_hours: Option<Value>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

fn default_tz() -> String {
    "Asia/Riyadh".to_string()
}

fn default_true() -> bool {
    true
}

impl BranchInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.name.trim().is_empty() || self.code.trim().is_empty() {
            return Err(DomainError::validation_field(
                "name",
                "BRANCH_FIELDS_REQUIRED",
                "Branch name and code are required",
            ));
        }
        if !matches!(self.branch_type.as_str(), "Physical" | "Virtual" | "Hybrid") {
            return Err(DomainError::validation_field(
                "branch_type",
                "INVALID_BRANCH_TYPE",
                "branch_type must be Physical, Virtual, or Hybrid",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DepartmentView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    pub name: String,
    pub name_ar: String,
    pub specialty_code: String,
    pub description: Option<String>,
    pub description_ar: Option<String>,
    pub icon_name: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DepartmentInput {
    pub branch_id: Uuid,
    pub name: String,
    pub name_ar: String,
    pub specialty_code: String,
    pub description: Option<String>,
    pub description_ar: Option<String>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

impl DepartmentInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.name.trim().is_empty()
            || self.name_ar.trim().is_empty()
            || self.specialty_code.trim().is_empty()
        {
            return Err(DomainError::validation_field(
                "name",
                "DEPARTMENT_FIELDS_REQUIRED",
                "Department English name, Arabic name, and specialty_code are required",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    pub department_id: Option<Uuid>,
    pub room_number: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub floor: Option<String>,
    pub room_type: String,
    pub equipment_tags: Vec<String>,
    pub operational_status: String,
    pub is_active: bool,
    #[serde(skip_serializing)]
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RoomInput {
    pub branch_id: Uuid,
    pub department_id: Option<Uuid>,
    pub room_number: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub floor: Option<String>,
    #[serde(default = "default_room_type")]
    pub room_type: String,
    #[serde(default)]
    pub equipment_tags: Vec<String>,
}

fn default_room_type() -> String {
    "Consultation".to_string()
}

impl RoomInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.room_number.trim().is_empty() || self.name.trim().is_empty() {
            return Err(DomainError::validation_field(
                "room_number",
                "ROOM_FIELDS_REQUIRED",
                "room_number and name are required",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConsentTemplateInput {
    pub consent_type: String,
    pub version: String,
    pub title: String,
    pub title_ar: String,
    pub body_markdown: String,
    pub body_markdown_ar: String,
    #[serde(default = "default_true")]
    pub is_mandatory: bool,
    pub effective_from: Option<DateTime<Utc>>,
}

impl ConsentTemplateInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        if !matches!(
            self.consent_type.as_str(),
            "Telemedicine"
                | "PrivacyPolicy"
                | "SessionRecording"
                | "AIScribe"
                | "DataProcessing"
                | "GuardianConsent"
        ) {
            return Err(DomainError::validation_field(
                "consent_type",
                "INVALID_CONSENT_TYPE",
                "Unsupported consent_type",
            ));
        }
        if self.version.trim().is_empty()
            || self.title.trim().is_empty()
            || self.body_markdown.trim().is_empty()
        {
            return Err(DomainError::validation_field(
                "version",
                "CONSENT_FIELDS_REQUIRED",
                "Version, title, and body_markdown are required",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clinic_settings_validates_break_glass_ttl_bounds() {
        let too_low = ClinicSettingsUpdate {
            name: None,
            name_ar: None,
            logo_url: None,
            primary_color: None,
            default_locale: None,
            cancellation_free_window_hours: None,
            no_show_grace_minutes: None,
            late_cancel_fee_percent: None,
            break_glass_ttl_minutes: Some(10),
            retention_years_clinical: None,
            retention_years_financial: None,
            notification_channels_config: None,
        };
        assert!(too_low.validate().is_err());

        let valid = ClinicSettingsUpdate {
            break_glass_ttl_minutes: Some(45),
            ..too_low
        };
        assert!(valid.validate().is_ok());
    }
}
