//! Lean Checkout Invoice, Promo Validation, and Payment Capture DTOs (`SCR-013`, OpenAPI 1:1).

use crate::shared::error::DomainError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceItemView {
    pub id: Uuid,
    pub service_pricing_id: Option<Uuid>,
    pub item_type: String,
    pub cpt_code: Option<String>,
    pub description: String,
    pub description_ar: Option<String>,
    pub quantity: f64,
    pub unit_price: f64,
    pub vat_rate: f64,
    pub vat_amount: f64,
    pub line_total: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub branch_id: Option<Uuid>,
    pub patient_id: Uuid,
    pub appointment_id: Option<Uuid>,
    pub credit_note_for_invoice_id: Option<Uuid>,
    pub invoice_type: String,
    pub invoice_number: String,
    pub idempotency_key: String,
    pub status: String,
    pub currency: String,
    pub subtotal_amount: f64,
    pub discount_amount: f64,
    pub taxable_amount: f64,
    pub vat_rate_applied: Option<f64>,
    pub vat_amount: f64,
    pub total_amount: f64,
    pub insurance_covered_amount: f64,
    pub patient_responsibility_amount: f64,
    pub amount_paid: f64,
    pub amount_refunded: f64,
    pub zatca_invoice_uuid: Option<Uuid>,
    pub zatca_qr_tlv_base64: Option<String>,
    pub zatca_clearance_status: String,
    pub issued_at: Option<DateTime<Utc>>,
    pub paid_at: Option<DateTime<Utc>>,
    pub voided_at: Option<DateTime<Utc>>,
    pub void_reason: Option<String>,
    pub items: Vec<InvoiceItemView>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CapturePaymentRequest {
    pub payment_type: Option<String>,
    pub payment_method: String,
    pub saved_payment_method_id: Option<Uuid>,
    pub gateway_source_token: Option<String>,
    pub amount: f64,
}

impl CapturePaymentRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.amount <= 0.0 || !self.amount.is_finite() {
            return Err(DomainError::validation_field(
                "amount",
                "INVALID_AMOUNT",
                "Payment amount must be strictly greater than zero",
            ));
        }
        if !matches!(
            self.payment_method.as_str(),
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
                "payment_method",
                "INVALID_PAYMENT_METHOD",
                "Unsupported payment_method",
            ));
        }
        if let Some(pt) = self.payment_type.as_deref() {
            if !matches!(pt, "Capture" | "PreAuthHold") {
                return Err(DomainError::validation_field(
                    "payment_type",
                    "INVALID_PAYMENT_TYPE",
                    "payment_type must be Capture or PreAuthHold",
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub invoice_id: Uuid,
    pub patient_id: Uuid,
    pub parent_payment_id: Option<Uuid>,
    pub idempotency_key: String,
    pub payment_type: String,
    pub payment_method: String,
    pub gateway_provider: Option<String>,
    pub gateway_transaction_id: Option<String>,
    pub amount: f64,
    pub currency: String,
    pub status: String,
    pub three_ds_redirect_url: Option<String>,
    pub failure_code: Option<String>,
    pub failure_message: Option<String>,
    pub refund_reason: Option<String>,
    pub processed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ValidatePromoCodeRequest {
    pub clinic_id: Uuid,
    pub code: String,
    pub subtotal_amount: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidatePromoCodeResponse {
    pub valid: bool,
    pub promo_code_id: Option<Uuid>,
    pub discount_type: Option<String>,
    pub discount_amount: f64,
    pub reason: Option<String>,
}
