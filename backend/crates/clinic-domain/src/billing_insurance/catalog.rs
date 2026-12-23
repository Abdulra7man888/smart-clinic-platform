//! Billing Catalog, Subscription Plans, Patient Subscriptions & Saved Payment Method DTOs.
//! Aligned 1:1 with `api/openapi.yaml` and `db/migrations/0007_billing_and_insurance.sql`.

use crate::scheduling::models::InvoiceView;
use crate::shared::error::DomainError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// -----------------------------------------------------------------------------
// Service Pricing Catalog (`SCR-054`)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServicePricingView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub branch_id: Option<Uuid>,
    pub department_id: Option<Uuid>,
    pub doctor_id: Option<Uuid>,
    pub service_code: String,
    pub service_name: String,
    pub service_name_ar: Option<String>,
    pub visit_type: Option<String>,
    pub unit_price: f64,
    pub currency: String,
    pub vat_category: String,
    pub default_vat_rate: f64,
    pub is_active: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServicePricingInput {
    pub branch_id: Option<Uuid>,
    pub department_id: Option<Uuid>,
    pub doctor_id: Option<Uuid>,
    pub service_code: String,
    pub service_name: String,
    pub service_name_ar: Option<String>,
    pub visit_type: Option<String>,
    pub unit_price: f64,
    pub vat_category: String,
    pub default_vat_rate: f64,
}

impl ServicePricingInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.service_code.trim().is_empty() || self.service_code.trim().len() > 64 {
            return Err(DomainError::validation_field(
                "service_code",
                "INVALID_SERVICE_CODE",
                "service_code must be 1-64 characters",
            ));
        }
        if self.service_name.trim().is_empty() || self.service_name.trim().len() > 200 {
            return Err(DomainError::validation_field(
                "service_name",
                "INVALID_SERVICE_NAME",
                "service_name must be 1-200 characters",
            ));
        }
        if !self.unit_price.is_finite() || self.unit_price < 0.0 {
            return Err(DomainError::validation_field(
                "unit_price",
                "INVALID_UNIT_PRICE",
                "unit_price must be >= 0",
            ));
        }
        if let Some(vt) = self.visit_type.as_deref() {
            if !matches!(vt, "Video" | "AudioOnly" | "InPerson") {
                return Err(DomainError::validation_field(
                    "visit_type",
                    "INVALID_VISIT_TYPE",
                    "visit_type must be Video, AudioOnly, or InPerson",
                ));
            }
        }
        if !matches!(
            self.vat_category.as_str(),
            "ExemptHealthcareCitizen" | "Standard15" | "ZeroRated"
        ) {
            return Err(DomainError::validation_field(
                "vat_category",
                "INVALID_VAT_CATEGORY",
                "vat_category must be ExemptHealthcareCitizen, Standard15, or ZeroRated",
            ));
        }
        let rate_ok = (self.default_vat_rate - 0.0).abs() < 1e-6
            || (self.default_vat_rate - 15.0).abs() < 1e-6;
        if !rate_ok {
            return Err(DomainError::validation_field(
                "default_vat_rate",
                "INVALID_VAT_RATE",
                "default_vat_rate must be 0 or 15",
            ));
        }
        let expected_rate = if self.vat_category == "Standard15" {
            15.0
        } else {
            0.0
        };
        if (self.default_vat_rate - expected_rate).abs() >= 1e-6 {
            return Err(DomainError::validation_field(
                "default_vat_rate",
                "VAT_CATEGORY_RATE_MISMATCH",
                "default_vat_rate must be 15 for Standard15 and 0 for ExemptHealthcareCitizen/ZeroRated",
            ));
        }
        Ok(())
    }
}

// -----------------------------------------------------------------------------
// Promo Codes (`SCR-054`, `SCR-013`)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromoCodeView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub code: String,
    pub description: Option<String>,
    pub discount_type: String,
    pub discount_value: f64,
    pub max_uses: Option<i32>,
    pub current_uses: i32,
    pub valid_from: DateTime<Utc>,
    pub valid_until: Option<DateTime<Utc>>,
    pub is_active: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PromoCodeInput {
    pub code: String,
    pub description: Option<String>,
    pub discount_type: String,
    pub discount_value: f64,
    pub max_uses: Option<i32>,
    pub valid_until: Option<DateTime<Utc>>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

impl PromoCodeInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        let code = self.code.trim();
        if code.is_empty() || code.len() > 64 {
            return Err(DomainError::validation_field(
                "code",
                "INVALID_PROMO_CODE",
                "Promo code must be 1-64 characters",
            ));
        }
        if !matches!(self.discount_type.as_str(), "Percentage" | "FixedAmount") {
            return Err(DomainError::validation_field(
                "discount_type",
                "INVALID_DISCOUNT_TYPE",
                "discount_type must be Percentage or FixedAmount",
            ));
        }
        if !self.discount_value.is_finite() || self.discount_value <= 0.0 {
            return Err(DomainError::validation_field(
                "discount_value",
                "INVALID_DISCOUNT_VALUE",
                "discount_value must be strictly greater than zero",
            ));
        }
        if self.discount_type == "Percentage" && self.discount_value > 100.0 {
            return Err(DomainError::validation_field(
                "discount_value",
                "PERCENTAGE_OUT_OF_RANGE",
                "Percentage discount_value cannot exceed 100",
            ));
        }
        if let Some(max_u) = self.max_uses {
            if max_u <= 0 {
                return Err(DomainError::validation_field(
                    "max_uses",
                    "INVALID_MAX_USES",
                    "max_uses must be > 0 when specified",
                ));
            }
        }
        Ok(())
    }
}

// -----------------------------------------------------------------------------
// Subscription Plans & Patient Subscriptions (`SCR-025`, `SCR-054`)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscriptionPlanView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub description: Option<String>,
    pub plan_type: String,
    pub price: f64,
    pub currency: String,
    pub billing_interval_days: Option<i32>,
    pub included_visits_count: Option<i32>,
    pub included_visit_types: Vec<String>,
    pub vat_rate: f64,
    pub is_active: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SubscriptionPlanInput {
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub description: Option<String>,
    pub plan_type: String,
    pub price: f64,
    pub billing_interval_days: Option<i32>,
    pub included_visits_count: Option<i32>,
    pub included_visit_types: Option<Vec<String>>,
    pub vat_rate: f64,
}

impl SubscriptionPlanInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.code.trim().is_empty() || self.code.trim().len() > 64 {
            return Err(DomainError::validation_field(
                "code",
                "INVALID_PLAN_CODE",
                "code must be 1-64 characters",
            ));
        }
        if self.name.trim().is_empty() || self.name.trim().len() > 200 {
            return Err(DomainError::validation_field(
                "name",
                "INVALID_PLAN_NAME",
                "name must be 1-200 characters",
            ));
        }
        if !matches!(
            self.plan_type.as_str(),
            "MonthlyMembership" | "MultiVisitPackage"
        ) {
            return Err(DomainError::validation_field(
                "plan_type",
                "INVALID_PLAN_TYPE",
                "plan_type must be MonthlyMembership or MultiVisitPackage",
            ));
        }
        if !self.price.is_finite() || self.price < 0.0 {
            return Err(DomainError::validation_field(
                "price",
                "INVALID_PRICE",
                "price must be >= 0",
            ));
        }
        if self.billing_interval_days.is_some_and(|d| d <= 0) {
            return Err(DomainError::validation_field(
                "billing_interval_days",
                "INVALID_INTERVAL",
                "billing_interval_days must be > 0",
            ));
        }
        if self.included_visits_count.is_some_and(|c| c <= 0) {
            return Err(DomainError::validation_field(
                "included_visits_count",
                "INVALID_VISITS_COUNT",
                "included_visits_count must be > 0",
            ));
        }
        if let Some(ref types) = self.included_visit_types {
            for t in types {
                if !matches!(t.as_str(), "Video" | "AudioOnly" | "InPerson") {
                    return Err(DomainError::validation_field(
                        "included_visit_types",
                        "INVALID_VISIT_TYPE",
                        "included_visit_types entries must be Video, AudioOnly, or InPerson",
                    ));
                }
            }
        }
        let rate_ok = (self.vat_rate - 0.0).abs() < 1e-6 || (self.vat_rate - 15.0).abs() < 1e-6;
        if !rate_ok {
            return Err(DomainError::validation_field(
                "vat_rate",
                "INVALID_VAT_RATE",
                "vat_rate must be 0 or 15",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatientSubscriptionView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub patient_id: Uuid,
    pub subscription_plan_id: Uuid,
    pub status: String,
    pub remaining_visits: Option<i32>,
    pub current_period_start: DateTime<Utc>,
    pub current_period_end: DateTime<Utc>,
    pub auto_renew: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EnrollSubscriptionRequest {
    pub subscription_plan_id: Uuid,
    #[serde(default = "default_true")]
    pub auto_renew: bool,
    pub saved_payment_method_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrollSubscriptionResponse {
    pub subscription: PatientSubscriptionView,
    pub invoice: InvoiceView,
}

// -----------------------------------------------------------------------------
// Saved Payment Methods (`SCR-013`, `SCR-025`)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedPaymentMethodView {
    pub id: Uuid,
    pub gateway_provider: String,
    pub method_type: String,
    pub card_brand: Option<String>,
    pub last4: Option<String>,
    pub exp_month: Option<i16>,
    pub exp_year: Option<i16>,
    pub cardholder_name: Option<String>,
    pub is_default: bool,
    pub is_active: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateSavedPaymentMethodRequest {
    pub gateway_provider: String,
    pub gateway_token: String,
    pub method_type: String,
    pub card_brand: Option<String>,
    pub last4: Option<String>,
    pub exp_month: Option<i16>,
    pub exp_year: Option<i16>,
    pub cardholder_name: Option<String>,
    #[serde(default)]
    pub is_default: bool,
}

impl CreateSavedPaymentMethodRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.gateway_provider.trim().is_empty() || self.gateway_provider.trim().len() > 50 {
            return Err(DomainError::validation_field(
                "gateway_provider",
                "INVALID_GATEWAY_PROVIDER",
                "gateway_provider must be 1-50 characters",
            ));
        }
        if self.gateway_token.trim().is_empty() || self.gateway_token.len() > 512 {
            return Err(DomainError::validation_field(
                "gateway_token",
                "INVALID_GATEWAY_TOKEN",
                "gateway_token is required",
            ));
        }
        if !matches!(
            self.method_type.as_str(),
            "Card"
                | "ApplePay"
                | "Mada"
                | "STCPay"
                | "Insurance"
                | "Cash"
                | "BankTransfer"
                | "SubscriptionCredit"
        ) {
            return Err(DomainError::validation_field(
                "method_type",
                "INVALID_PAYMENT_METHOD",
                "Unsupported payment method_type",
            ));
        }
        if let Some(ref l4) = self.last4 {
            if l4.len() != 4 || !l4.chars().all(|c| c.is_ascii_digit()) {
                return Err(DomainError::validation_field(
                    "last4",
                    "INVALID_LAST4",
                    "last4 must be exactly 4 ASCII digits",
                ));
            }
        }
        if let Some(m) = self.exp_month {
            if !(1..=12).contains(&m) {
                return Err(DomainError::validation_field(
                    "exp_month",
                    "INVALID_EXP_MONTH",
                    "exp_month must be between 1 and 12",
                ));
            }
        }
        if let Some(y) = self.exp_year {
            if y < 2024 {
                return Err(DomainError::validation_field(
                    "exp_year",
                    "INVALID_EXP_YEAR",
                    "exp_year must be >= 2024",
                ));
            }
        }
        Ok(())
    }
}

fn default_true() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn promo_percentage_over_100_rejected() {
        let bad = PromoCodeInput {
            code: "MEGA150".into(),
            description: None,
            discount_type: "Percentage".into(),
            discount_value: 150.0,
            max_uses: Some(10),
            valid_until: None,
            is_active: true,
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn saved_card_last4_and_expiry_validated() {
        let ok = CreateSavedPaymentMethodRequest {
            gateway_provider: "moyasar".into(),
            gateway_token: "tok_test_12345".into(),
            method_type: "Mada".into(),
            card_brand: Some("Mada".into()),
            last4: Some("4821".into()),
            exp_month: Some(8),
            exp_year: Some(2028),
            cardholder_name: Some("Sara Al-Mansour".into()),
            is_default: true,
        };
        assert!(ok.validate().is_ok());

        let bad_l4 = CreateSavedPaymentMethodRequest {
            last4: Some("12a4".into()),
            ..ok
        };
        assert!(bad_l4.validate().is_err());
    }
}
