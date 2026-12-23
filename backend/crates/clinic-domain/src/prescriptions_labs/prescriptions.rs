//! Pure domain models, Prescription Lifecycle FSM (`Draft -> Signed -> Dispensed | Revoked`),
//! canonical signing payload, and validation policies (`FR-5.1..5.3`, `SCR-005`, `SCR-022`, `SCR-033`).

use crate::{
    ehr_clinical::chart::{PrescriptionItemView, PrescriptionView},
    shared::error::{DomainError, FieldError},
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

pub const DEFAULT_PRESCRIPTION_VALIDITY_DAYS: i64 = 30;
pub const PRESCRIPTION_PDF_URL_TTL_SECONDS: u64 = 180;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PrescriptionStatus {
    Draft,
    Signed,
    Dispensed,
    Revoked,
}

impl PrescriptionStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Draft => "Draft",
            Self::Signed => "Signed",
            Self::Dispensed => "Dispensed",
            Self::Revoked => "Revoked",
        }
    }

    pub fn from_pg_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "Draft" => Ok(Self::Draft),
            "Signed" => Ok(Self::Signed),
            "Dispensed" => Ok(Self::Dispensed),
            "Revoked" => Ok(Self::Revoked),
            other => Err(DomainError::Internal(format!(
                "invalid prescription_status from database: {other}"
            ))),
        }
    }

    /// Explicit FSM check for mutating draft items (`Draft` only).
    pub fn require_draft_for_items(self) -> Result<(), DomainError> {
        if self == Self::Draft {
            Ok(())
        } else {
            Err(DomainError::StateMachineViolation {
                public_detail:
                    "Cannot modify items once a prescription is signed, dispensed, or revoked"
                        .to_string(),
                internal_detail: format!(
                    "item mutation blocked on prescription in status {self:?}"
                ),
            })
        }
    }

    /// Explicit FSM check for digital signing (`Draft -> Signed`).
    pub fn require_signable(self) -> Result<(), DomainError> {
        if self == Self::Draft {
            Ok(())
        } else {
            Err(DomainError::StateMachineViolation {
                public_detail: "Only Draft prescriptions can be signed".to_string(),
                internal_detail: format!("illegal sign transition from {self:?}"),
            })
        }
    }

    /// Explicit FSM check for revocation (`Signed -> Revoked`).
    pub fn require_revokable(self) -> Result<(), DomainError> {
        match self {
            Self::Signed => Ok(()),
            Self::Dispensed => Err(DomainError::StateMachineViolation {
                public_detail: "Dispensed prescriptions cannot be revoked".to_string(),
                internal_detail: "illegal transition Dispensed -> Revoked".to_string(),
            }),
            Self::Revoked => Err(DomainError::StateMachineViolation {
                public_detail: "Prescription has already been revoked".to_string(),
                internal_detail: "duplicate revocation attempt".to_string(),
            }),
            Self::Draft => Err(DomainError::StateMachineViolation {
                public_detail: "Unsigned draft prescriptions do not require revocation".to_string(),
                internal_detail: "illegal transition Draft -> Revoked".to_string(),
            }),
        }
    }

    /// Explicit FSM check for pharmacy selection or dispensing (`Signed` only).
    pub fn require_signed_for_fulfillment(self, action: &str) -> Result<(), DomainError> {
        if self == Self::Signed {
            Ok(())
        } else {
            Err(DomainError::StateMachineViolation {
                public_detail: format!(
                    "Only active Signed prescriptions can be {action}; current status is {}",
                    self.as_pg_str()
                ),
                internal_detail: format!("action {action} rejected in status {self:?}"),
            })
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PrescriptionItemInput {
    pub formulary_drug_id: Uuid,
    pub dosage_instruction: String,
    pub frequency: String,
    pub duration_days: i16,
    pub quantity: f64,
    #[serde(default)]
    pub refills_allowed: i16,
    pub special_instructions: Option<String>,
    pub cds_override_reason: Option<String>,
}

impl PrescriptionItemInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut errors = Vec::new();
        if !(2..=1000).contains(&self.dosage_instruction.trim().chars().count()) {
            errors.push(FieldError {
                field: "dosage_instruction".to_string(),
                code: "INVALID_LENGTH".to_string(),
                message: "dosage_instruction must be between 2 and 1000 characters".to_string(),
            });
        }
        if !(2..=100).contains(&self.frequency.trim().chars().count()) {
            errors.push(FieldError {
                field: "frequency".to_string(),
                code: "INVALID_LENGTH".to_string(),
                message: "frequency must be between 2 and 100 characters".to_string(),
            });
        }
        if !(1..=365).contains(&self.duration_days) {
            errors.push(FieldError {
                field: "duration_days".to_string(),
                code: "OUT_OF_RANGE".to_string(),
                message: "duration_days must be between 1 and 365".to_string(),
            });
        }
        if !self.quantity.is_finite() || self.quantity <= 0.0 || self.quantity > 99_999.0 {
            errors.push(FieldError {
                field: "quantity".to_string(),
                code: "OUT_OF_RANGE".to_string(),
                message: "quantity must be a positive number".to_string(),
            });
        }
        if !(0..=12).contains(&self.refills_allowed) {
            errors.push(FieldError {
                field: "refills_allowed".to_string(),
                code: "OUT_OF_RANGE".to_string(),
                message: "refills_allowed must be between 0 and 12".to_string(),
            });
        }
        if !errors.is_empty() {
            return Err(DomainError::ValidationFields {
                detail: "One or more prescription item fields are invalid".to_string(),
                field_errors: errors,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CreateDraftPrescriptionInput {
    pub replaces_prescription_id: Option<Uuid>,
    pub expires_at: Option<NaiveDate>,
    #[serde(default)]
    pub items: Vec<PrescriptionItemInput>,
}

impl CreateDraftPrescriptionInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.items.len() > 25 {
            return Err(DomainError::validation_field(
                "items",
                "TOO_MANY_ITEMS",
                "A single prescription cannot exceed 25 medication items",
            ));
        }
        for item in &self.items {
            item.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SignPrescriptionInput {
    #[serde(default)]
    pub cds_override_logged: bool,
    pub cds_override_reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RevokePrescriptionInput {
    pub revocation_reason: String,
    #[serde(default)]
    pub create_replacement_draft: bool,
}

impl RevokePrescriptionInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        let len = self.revocation_reason.trim().chars().count();
        if !(5..=2000).contains(&len) {
            return Err(DomainError::validation_field(
                "revocation_reason",
                "INVALID_LENGTH",
                "revocation_reason must be between 5 and 2000 characters",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RevokePrescriptionResponse {
    pub revoked_prescription: PrescriptionView,
    pub replacement_draft: Option<PrescriptionView>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SelectPharmacyInput {
    pub selected_pharmacy_name: String,
    pub selected_pharmacy_external_id: Option<String>,
    #[serde(default = "default_true")]
    pub dispatch_e_dispensing: bool,
}

fn default_true() -> bool {
    true
}

impl SelectPharmacyInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        let len = self.selected_pharmacy_name.trim().chars().count();
        if !(2..=200).contains(&len) {
            return Err(DomainError::validation_field(
                "selected_pharmacy_name",
                "INVALID_LENGTH",
                "selected_pharmacy_name must be between 2 and 200 characters",
            ));
        }
        if let Some(ext) = &self.selected_pharmacy_external_id {
            if ext.trim().chars().count() > 100 {
                return Err(DomainError::validation_field(
                    "selected_pharmacy_external_id",
                    "TOO_LONG",
                    "selected_pharmacy_external_id must not exceed 100 characters",
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct DispensePrescriptionInput {
    pub dispensed_by_pharmacy_ref: String,
}

impl DispensePrescriptionInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        let len = self.dispensed_by_pharmacy_ref.trim().chars().count();
        if !(2..=150).contains(&len) {
            return Err(DomainError::validation_field(
                "dispensed_by_pharmacy_ref",
                "INVALID_LENGTH",
                "dispensed_by_pharmacy_ref must be between 2 and 150 characters",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PharmacyDispenseWebhookInput {
    pub prescription_number: String,
    pub dispensed_by_pharmacy_ref: String,
    pub dispensed_at: DateTime<Utc>,
}

impl PharmacyDispenseWebhookInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.prescription_number.trim().is_empty() {
            return Err(DomainError::validation_field(
                "prescription_number",
                "REQUIRED",
                "prescription_number is required",
            ));
        }
        if !(2..=150).contains(&self.dispensed_by_pharmacy_ref.trim().chars().count()) {
            return Err(DomainError::validation_field(
                "dispensed_by_pharmacy_ref",
                "INVALID_LENGTH",
                "dispensed_by_pharmacy_ref must be between 2 and 150 characters",
            ));
        }
        Ok(())
    }
}

/// Minimal non-PHI payload returned by `verify_prescription_by_qr()` for public `SCR-005`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicPrescriptionVerificationView {
    pub prescription_number: String,
    pub status: String,
    pub signed_at: Option<DateTime<Utc>>,
    pub expires_at: Option<NaiveDate>,
    pub dispensed_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub revocation_reason: Option<String>,
    pub clinic_name: String,
    pub doctor_full_name: String,
    pub doctor_license: String,
    pub patient_initials: String,
    pub item_count: i64,
}

/// Builds a deterministic canonical payload over prescription metadata & items for digital signing.
/// Complexity: O(I) time and space where I = item count.
pub fn build_canonical_rx_payload(
    rx_id: Uuid,
    rx_number: &str,
    patient_id: Uuid,
    doctor_id: Uuid,
    items: &[PrescriptionItemView],
) -> String {
    let item_summaries: Vec<_> = items
        .iter()
        .map(|it| {
            json!({
                "drug_id": it.formulary_drug_id,
                "name": it.drug_name_snapshot,
                "strength": it.strength_snapshot,
                "dosage": it.dosage_instruction,
                "freq": it.frequency,
                "days": it.duration_days,
                "qty": it.quantity,
                "refills": it.refills_allowed,
            })
        })
        .collect();
    json!({
        "id": rx_id,
        "number": rx_number,
        "patient_id": patient_id,
        "doctor_id": doctor_id,
        "items": item_summaries,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prescription_fsm_enforces_canonical_transitions() {
        assert!(PrescriptionStatus::Draft.require_draft_for_items().is_ok());
        assert!(PrescriptionStatus::Draft.require_signable().is_ok());
        assert!(PrescriptionStatus::Draft.require_revokable().is_err());
        assert!(PrescriptionStatus::Signed.require_revokable().is_ok());
        assert!(PrescriptionStatus::Signed
            .require_signed_for_fulfillment("dispensed")
            .is_ok());
        assert!(PrescriptionStatus::Dispensed.require_revokable().is_err());
        assert!(PrescriptionStatus::Revoked
            .require_signed_for_fulfillment("dispensed")
            .is_err());
    }

    #[test]
    fn validates_prescription_item_and_revoke_reason() {
        let valid_item = PrescriptionItemInput {
            formulary_drug_id: Uuid::now_v7(),
            dosage_instruction: "1 tablet by mouth nightly".to_string(),
            frequency: "Once daily".to_string(),
            duration_days: 30,
            quantity: 30.0,
            refills_allowed: 2,
            special_instructions: None,
            cds_override_reason: None,
        };
        assert!(valid_item.validate().is_ok());

        let bad_revoke = RevokePrescriptionInput {
            revocation_reason: "no".to_string(),
            create_replacement_draft: false,
        };
        assert!(bad_revoke.validate().is_err());
    }
}
