use crate::shared::error::DomainError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const MIN_BREAK_GLASS_JUSTIFICATION_LEN: usize = 15;
pub const MAX_BREAK_GLASS_JUSTIFICATION_LEN: usize = 1000;
pub const MIN_ADMIN_REVIEW_NOTES_LEN: usize = 10;

#[derive(Debug, Clone, Deserialize)]
pub struct BreakGlassLookupRequest {
    pub mrn: Option<String>,
    pub national_id_value: Option<String>,
}

impl BreakGlassLookupRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        let has_mrn = self
            .mrn
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let has_nid = self
            .national_id_value
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if !has_mrn && !has_nid {
            return Err(DomainError::validation_field(
                "mrn",
                "IDENTIFIER_REQUIRED",
                "Either mrn or national_id_value must be supplied",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BreakGlassLookupResponse {
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_initials: String,
    pub has_care_relationship: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ActivateBreakGlassRequest {
    pub patient_id: Uuid,
    pub clinical_justification: String,
}

impl ActivateBreakGlassRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        let len = self.clinical_justification.trim().len();
        if len < MIN_BREAK_GLASS_JUSTIFICATION_LEN {
            return Err(DomainError::validation_field(
                "clinical_justification",
                "JUSTIFICATION_TOO_SHORT",
                format!(
                    "Clinical justification must be at least {MIN_BREAK_GLASS_JUSTIFICATION_LEN} characters"
                ),
            ));
        }
        if len > MAX_BREAK_GLASS_JUSTIFICATION_LEN {
            return Err(DomainError::validation_field(
                "clinical_justification",
                "JUSTIFICATION_TOO_LONG",
                format!(
                    "Clinical justification must not exceed {MAX_BREAK_GLASS_JUSTIFICATION_LEN} characters"
                ),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReviewBreakGlassRequest {
    pub admin_review_status: String,
    pub admin_review_notes: String,
}

impl ReviewBreakGlassRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.admin_review_status != "ReviewedApproved"
            && self.admin_review_status != "FlaggedViolation"
        {
            return Err(DomainError::validation_field(
                "admin_review_status",
                "INVALID_REVIEW_STATUS",
                "admin_review_status must be ReviewedApproved or FlaggedViolation",
            ));
        }
        if self.admin_review_notes.trim().len() < MIN_ADMIN_REVIEW_NOTES_LEN {
            return Err(DomainError::validation_field(
                "admin_review_notes",
                "NOTES_TOO_SHORT",
                format!(
                    "admin_review_notes must be at least {MIN_ADMIN_REVIEW_NOTES_LEN} characters"
                ),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BreakGlassEventView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub clinician_user_id: Uuid,
    pub patient_id: Uuid,
    pub audit_log_id: Uuid,
    pub audit_log_created_at: DateTime<Utc>,
    pub clinical_justification: String,
    pub granted_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub revoked_early_at: Option<DateTime<Utc>>,
    pub admin_review_status: String,
    pub reviewed_by_admin_user_id: Option<Uuid>,
    pub reviewed_at: Option<DateTime<Utc>>,
    pub admin_review_notes: Option<String>,
    pub access_scope: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn break_glass_justification_enforces_min_15_chars() {
        let bad = ActivateBreakGlassRequest {
            patient_id: Uuid::nil(),
            clinical_justification: "  too short  ".to_string(),
        };
        assert!(bad.validate().is_err());

        let ok = ActivateBreakGlassRequest {
            patient_id: Uuid::nil(),
            clinical_justification: "Unresponsive ED patient presenting with acute chest pain."
                .to_string(),
        };
        assert!(ok.validate().is_ok());
    }
}
