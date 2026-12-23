//! Insurance Policy & CPT/ICD-10 Claim Domain Models, Validation & Explicit FSM (`SCR-025`, `051`, `052`).

use crate::shared::{error::DomainError, pagination::HybridPageMeta};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use uuid::Uuid;

/// Masks a decrypted policy number or member ID preserving only the last 4 characters.
/// Complexity: O(L) time, O(L) space.
pub fn mask_sensitive_id(raw: &str) -> String {
    let trimmed = raw.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 4 {
        return "****".to_string();
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("****{tail}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InsuranceClaimStatus {
    Submitted,
    Approved,
    Denied,
    Appealed,
}

impl FromStr for InsuranceClaimStatus {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Submitted" => Ok(Self::Submitted),
            "Approved" => Ok(Self::Approved),
            "Denied" => Ok(Self::Denied),
            "Appealed" => Ok(Self::Appealed),
            other => Err(DomainError::Validation(format!(
                "Invalid insurance claim status: {other}"
            ))),
        }
    }
}

impl InsuranceClaimStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Submitted => "Submitted",
            Self::Approved => "Approved",
            Self::Denied => "Denied",
            Self::Appealed => "Appealed",
        }
    }

    pub fn can_adjudicate(self) -> bool {
        matches!(self, Self::Submitted | Self::Appealed)
    }

    pub fn can_appeal(self) -> bool {
        matches!(self, Self::Denied)
    }

    pub fn can_rebill(self) -> bool {
        matches!(self, Self::Denied | Self::Approved)
    }
}

// -----------------------------------------------------------------------------
// Insurance Policies (`SCR-025`, `SCR-051`)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InsurancePolicyView {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub insurer_name: String,
    pub insurer_code: Option<String>,
    pub policy_number_masked: Option<String>,
    pub member_id_masked: Option<String>,
    pub plan_tier: Option<String>,
    pub copay_amount: Option<f64>,
    pub copay_percent: Option<f64>,
    pub annual_deductible: Option<f64>,
    pub deductible_met: f64,
    pub coverage_start_date: NaiveDate,
    pub coverage_end_date: NaiveDate,
    pub eligibility_status: String,
    pub eligibility_verified_at: Option<DateTime<Utc>>,
    pub is_primary: bool,
    pub is_active: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InsurancePolicyInput {
    pub insurer_name: String,
    pub insurer_code: Option<String>,
    pub policy_number: String,
    pub member_id: String,
    pub plan_tier: Option<String>,
    pub coverage_start_date: NaiveDate,
    pub coverage_end_date: NaiveDate,
    pub card_front_storage_key: Option<String>,
    pub card_back_storage_key: Option<String>,
    #[serde(default = "default_true")]
    pub is_primary: bool,
}

impl InsurancePolicyInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.insurer_name.trim().is_empty() || self.insurer_name.trim().len() > 200 {
            return Err(DomainError::validation_field(
                "insurer_name",
                "INVALID_INSURER_NAME",
                "insurer_name must be 1-200 characters",
            ));
        }
        if self.policy_number.trim().len() < 3 || self.policy_number.trim().len() > 100 {
            return Err(DomainError::validation_field(
                "policy_number",
                "INVALID_POLICY_NUMBER",
                "policy_number must be 3-100 characters",
            ));
        }
        if self.member_id.trim().len() < 3 || self.member_id.trim().len() > 100 {
            return Err(DomainError::validation_field(
                "member_id",
                "INVALID_MEMBER_ID",
                "member_id must be 3-100 characters",
            ));
        }
        if self.coverage_end_date < self.coverage_start_date {
            return Err(DomainError::validation_field(
                "coverage_end_date",
                "INVALID_COVERAGE_DATES",
                "coverage_end_date must be on or after coverage_start_date",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListEligibilityQueueQuery {
    pub eligibility_status: Option<String>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

impl ListEligibilityQueueQuery {
    pub fn validate(&self) -> Result<(), DomainError> {
        if let Some(ref st) = self.eligibility_status {
            validate_eligibility_status(st)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InsurancePolicyListResponse {
    pub data: Vec<InsurancePolicyView>,
    pub meta: HybridPageMeta,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VerifyEligibilityRequest {
    #[serde(default = "default_nphies_mode")]
    pub mode: String,
    pub eligibility_status: Option<String>,
    pub copay_amount: Option<f64>,
    pub copay_percent: Option<f64>,
    pub annual_deductible: Option<f64>,
    pub deductible_met: Option<f64>,
}

impl VerifyEligibilityRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if !matches!(self.mode.as_str(), "NphiesLive" | "ManualOverride") {
            return Err(DomainError::validation_field(
                "mode",
                "INVALID_VERIFICATION_MODE",
                "mode must be NphiesLive or ManualOverride",
            ));
        }
        if self.mode == "ManualOverride" {
            let st = self.eligibility_status.as_deref().ok_or_else(|| {
                DomainError::validation_field(
                    "eligibility_status",
                    "STATUS_REQUIRED",
                    "eligibility_status is required for ManualOverride",
                )
            })?;
            validate_eligibility_status(st)?;
        } else if let Some(ref st) = self.eligibility_status {
            validate_eligibility_status(st)?;
        }
        if self.copay_amount.is_some_and(|v| !v.is_finite() || v < 0.0) {
            return Err(DomainError::validation_field(
                "copay_amount",
                "INVALID_COPAY_AMOUNT",
                "copay_amount must be >= 0",
            ));
        }
        if self
            .copay_percent
            .is_some_and(|v| !v.is_finite() || !(0.0..=100.0).contains(&v))
        {
            return Err(DomainError::validation_field(
                "copay_percent",
                "INVALID_COPAY_PERCENT",
                "copay_percent must be between 0 and 100",
            ));
        }
        if self
            .annual_deductible
            .is_some_and(|v| !v.is_finite() || v < 0.0)
        {
            return Err(DomainError::validation_field(
                "annual_deductible",
                "INVALID_DEDUCTIBLE",
                "annual_deductible must be >= 0",
            ));
        }
        if self
            .deductible_met
            .is_some_and(|v| !v.is_finite() || v < 0.0)
        {
            return Err(DomainError::validation_field(
                "deductible_met",
                "INVALID_DEDUCTIBLE_MET",
                "deductible_met must be >= 0",
            ));
        }
        Ok(())
    }
}

// -----------------------------------------------------------------------------
// Insurance Claims (`SCR-052`)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InsuranceClaimView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub invoice_id: Uuid,
    pub insurance_policy_id: Uuid,
    pub patient_id: Uuid,
    pub claim_number: String,
    pub external_claim_ref: Option<String>,
    pub cpt_codes: Vec<String>,
    pub icd10_codes: Vec<String>,
    pub claimed_amount: f64,
    pub approved_amount: Option<f64>,
    pub patient_balance_transferred: f64,
    pub status: String,
    pub denial_reason_code: Option<String>,
    pub denial_reason_text: Option<String>,
    pub appeal_notes: Option<String>,
    pub appealed_at: Option<DateTime<Utc>>,
    pub submitted_at: DateTime<Utc>,
    pub adjudicated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListInsuranceClaimsQuery {
    pub status: Option<String>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

impl ListInsuranceClaimsQuery {
    pub fn validate(&self) -> Result<(), DomainError> {
        if let Some(ref st) = self.status {
            InsuranceClaimStatus::from_str(st)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InsuranceClaimListResponse {
    pub data: Vec<InsuranceClaimView>,
    pub meta: HybridPageMeta,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateInsuranceClaimRequest {
    pub invoice_id: Uuid,
    pub insurance_policy_id: Uuid,
    pub cpt_codes: Vec<String>,
    pub icd10_codes: Vec<String>,
    pub claimed_amount: f64,
}

impl CreateInsuranceClaimRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        validate_code_list("cpt_codes", &self.cpt_codes)?;
        validate_code_list("icd10_codes", &self.icd10_codes)?;
        if !self.claimed_amount.is_finite() || self.claimed_amount <= 0.0 {
            return Err(DomainError::validation_field(
                "claimed_amount",
                "INVALID_CLAIMED_AMOUNT",
                "claimed_amount must be strictly greater than zero",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct AdjudicateClaimRequest {
    pub status: String,
    pub approved_amount: Option<f64>,
    pub denial_reason_code: Option<String>,
    pub denial_reason_text: Option<String>,
    pub eob_document_storage_key: Option<String>,
}

impl AdjudicateClaimRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        match self.status.as_str() {
            "Approved" => {
                if self
                    .approved_amount
                    .is_some_and(|v| !v.is_finite() || v < 0.0)
                {
                    return Err(DomainError::validation_field(
                        "approved_amount",
                        "INVALID_APPROVED_AMOUNT",
                        "approved_amount must be >= 0",
                    ));
                }
            }
            "Denied" => {
                if self
                    .denial_reason_text
                    .as_deref()
                    .map(str::trim)
                    .unwrap_or_default()
                    .len()
                    < 3
                {
                    return Err(DomainError::validation_field(
                        "denial_reason_text",
                        "DENIAL_REASON_REQUIRED",
                        "denial_reason_text is required when denying a claim",
                    ));
                }
            }
            _ => {
                return Err(DomainError::validation_field(
                    "status",
                    "INVALID_ADJUDICATION_STATUS",
                    "Adjudication status must be Approved or Denied",
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct AppealClaimRequest {
    pub appeal_notes: String,
    pub cpt_codes: Option<Vec<String>>,
    pub icd10_codes: Option<Vec<String>>,
}

impl AppealClaimRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.appeal_notes.trim().len() < 5 {
            return Err(DomainError::validation_field(
                "appeal_notes",
                "APPEAL_NOTES_TOO_SHORT",
                "appeal_notes must be at least 5 characters",
            ));
        }
        if let Some(ref cpts) = self.cpt_codes {
            validate_code_list("cpt_codes", cpts)?;
        }
        if let Some(ref icds) = self.icd10_codes {
            validate_code_list("icd10_codes", icds)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RebillPatientRequest {
    pub transfer_amount: f64,
    #[serde(default = "default_true")]
    pub notify_patient: bool,
}

impl RebillPatientRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if !self.transfer_amount.is_finite() || self.transfer_amount <= 0.0 {
            return Err(DomainError::validation_field(
                "transfer_amount",
                "INVALID_TRANSFER_AMOUNT",
                "transfer_amount must be strictly greater than zero",
            ));
        }
        Ok(())
    }
}

fn validate_eligibility_status(st: &str) -> Result<(), DomainError> {
    if !matches!(st, "Unverified" | "Eligible" | "Ineligible" | "Expired") {
        return Err(DomainError::validation_field(
            "eligibility_status",
            "INVALID_ELIGIBILITY_STATUS",
            "eligibility_status must be Unverified, Eligible, Ineligible, or Expired",
        ));
    }
    Ok(())
}

fn validate_code_list(field: &str, codes: &[String]) -> Result<(), DomainError> {
    if codes.is_empty() || codes.iter().any(|c| c.trim().is_empty() || c.len() > 32) {
        return Err(DomainError::validation_field(
            field,
            "INVALID_MEDICAL_CODES",
            "At least one valid non-empty medical code (1-32 chars) is required",
        ));
    }
    Ok(())
}

fn default_true() -> bool {
    true
}

fn default_nphies_mode() -> String {
    "NphiesLive".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claim_fsm_and_masking_enforce_invariants() {
        assert!(InsuranceClaimStatus::Submitted.can_adjudicate());
        assert!(InsuranceClaimStatus::Appealed.can_adjudicate());
        assert!(!InsuranceClaimStatus::Approved.can_adjudicate());
        assert!(InsuranceClaimStatus::Denied.can_appeal());
        assert!(!InsuranceClaimStatus::Submitted.can_appeal());
        assert!(InsuranceClaimStatus::Denied.can_rebill());
        assert!(InsuranceClaimStatus::Approved.can_rebill());
        assert_eq!(mask_sensitive_id("BP-884102"), "****4102");
        assert_eq!(mask_sensitive_id("1234"), "****");
    }
}
