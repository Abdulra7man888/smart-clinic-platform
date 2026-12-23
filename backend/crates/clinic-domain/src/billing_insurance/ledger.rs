//! Invoice Lifecycle FSM, ZATCA TLV QR Encoder, Credit/Debit Notes, Fee Items,
//! Refunds, Payment Ledger & Webhook DTOs (strictly pure domain logic).

use crate::scheduling::models::{InvoiceView, PaymentView};
use crate::shared::{error::DomainError, pagination::HybridPageMeta};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use uuid::Uuid;

/// Explicit Invoice Finite State Machine mirroring `trg_01_invoices_lifecycle_and_lock`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InvoiceStatus {
    Draft,
    Issued,
    PartiallyPaid,
    Paid,
    Refunded,
    Voided,
}

impl FromStr for InvoiceStatus {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Draft" => Ok(Self::Draft),
            "Issued" => Ok(Self::Issued),
            "PartiallyPaid" => Ok(Self::PartiallyPaid),
            "Paid" => Ok(Self::Paid),
            "Refunded" => Ok(Self::Refunded),
            "Voided" => Ok(Self::Voided),
            other => Err(DomainError::Validation(format!(
                "Invalid invoice status: {other}"
            ))),
        }
    }
}

impl InvoiceStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Draft => "Draft",
            Self::Issued => "Issued",
            Self::PartiallyPaid => "PartiallyPaid",
            Self::Paid => "Paid",
            Self::Refunded => "Refunded",
            Self::Voided => "Voided",
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        if self == next {
            return true;
        }
        matches!(
            (self, next),
            (Self::Draft, Self::Issued | Self::Voided)
                | (
                    Self::Issued,
                    Self::PartiallyPaid | Self::Paid | Self::Voided
                )
                | (Self::PartiallyPaid, Self::Paid | Self::Refunded)
                | (Self::Paid, Self::Refunded)
        )
    }

    pub fn can_issue_credit_or_debit_note(self) -> bool {
        matches!(
            self,
            Self::Issued | Self::PartiallyPaid | Self::Paid | Self::Refunded
        )
    }

    pub fn can_void(self) -> bool {
        matches!(self, Self::Draft | Self::Issued)
    }
}

/// Splits a VAT-inclusive gross amount into `(taxable_amount, vat_amount)` with zero halala drift,
/// guaranteeing `taxable_amount + vat_amount == gross.round_dp(2)` for all ZATCA credit notes.
/// Complexity: O(1) time, O(1) space.
pub fn split_vat_inclusive_amount(gross: Decimal, vat_rate_percent: Decimal) -> (Decimal, Decimal) {
    let gross_2dp = gross.max(Decimal::ZERO).round_dp(2);
    if vat_rate_percent <= Decimal::ZERO {
        return (gross_2dp, Decimal::ZERO);
    }
    let divisor = Decimal::ONE + (vat_rate_percent / Decimal::new(100, 0));
    let taxable = (gross_2dp / divisor).round_dp(2);
    let vat = (gross_2dp - taxable).round_dp(2);
    (taxable, vat)
}

/// Encodes ZATCA Fatoora Phase 1/2 Tag-Length-Value (Tags 1–5) payload as Base64.
/// Complexity: O(L) time, O(L) space where L is the total UTF-8 byte length of the 5 fields.
pub fn encode_zatca_tlv_qr(
    seller_name: &str,
    vat_registration_number: &str,
    timestamp_rfc3339: &str,
    invoice_total: &str,
    vat_total: &str,
) -> String {
    let fields = [
        (1u8, seller_name.as_bytes()),
        (2u8, vat_registration_number.as_bytes()),
        (3u8, timestamp_rfc3339.as_bytes()),
        (4u8, invoice_total.as_bytes()),
        (5u8, vat_total.as_bytes()),
    ];
    let mut tlv = Vec::with_capacity(
        fields
            .iter()
            .map(|(_, v)| 2 + v.len().min(255))
            .sum::<usize>(),
    );
    for (tag, val) in fields {
        let len = val.len().min(255);
        tlv.push(tag);
        tlv.push(len as u8);
        tlv.extend_from_slice(&val[..len]);
    }
    base64_encode_std(&tlv)
}

fn base64_encode_std(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

// -----------------------------------------------------------------------------
// Ledger Query, Credit/Debit Notes, Fee Items, Payment Link, Void, Refund, Webhook
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListInvoicesQuery {
    pub status: Option<String>,
    pub zatca_status: Option<String>,
    pub cursor: Option<Uuid>,
    pub limit: Option<i64>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

impl ListInvoicesQuery {
    pub fn validate(&self) -> Result<(), DomainError> {
        if let Some(ref st) = self.status {
            InvoiceStatus::from_str(st)?;
        }
        if let Some(ref zs) = self.zatca_status {
            if !matches!(zs.as_str(), "Pending" | "Reported" | "Cleared" | "Rejected") {
                return Err(DomainError::validation_field(
                    "zatca_status",
                    "INVALID_ZATCA_STATUS",
                    "zatca_status must be Pending, Reported, Cleared, or Rejected",
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceListResponse {
    pub data: Vec<InvoiceView>,
    pub meta: HybridPageMeta,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListPaymentsQuery {
    pub status: Option<String>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

impl ListPaymentsQuery {
    pub fn validate(&self) -> Result<(), DomainError> {
        if let Some(ref st) = self.status {
            if !matches!(
                st.as_str(),
                "Pending" | "Authorized" | "Captured" | "Failed" | "Voided" | "Refunded"
            ) {
                return Err(DomainError::validation_field(
                    "status",
                    "INVALID_PAYMENT_STATUS",
                    "Unsupported payment status filter",
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentListResponse {
    pub data: Vec<PaymentView>,
    pub meta: HybridPageMeta,
}

#[derive(Debug, Clone, Deserialize)]
pub struct IssueCreditNoteRequest {
    pub note_type: String,
    pub reason: String,
    pub adjustment_amount: f64,
}

impl IssueCreditNoteRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if !matches!(self.note_type.as_str(), "CreditNote" | "DebitNote") {
            return Err(DomainError::validation_field(
                "note_type",
                "INVALID_NOTE_TYPE",
                "note_type must be CreditNote or DebitNote",
            ));
        }
        if self.reason.trim().len() < 5 {
            return Err(DomainError::validation_field(
                "reason",
                "REASON_TOO_SHORT",
                "reason must be at least 5 characters",
            ));
        }
        if !self.adjustment_amount.is_finite() || self.adjustment_amount <= 0.0 {
            return Err(DomainError::validation_field(
                "adjustment_amount",
                "INVALID_ADJUSTMENT_AMOUNT",
                "adjustment_amount must be strictly greater than zero",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct AddFeeItemRequest {
    pub item_type: String,
    pub unit_price: f64,
    pub description: String,
}

impl AddFeeItemRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if !matches!(self.item_type.as_str(), "LateCancelFee" | "NoShowFee") {
            return Err(DomainError::validation_field(
                "item_type",
                "INVALID_FEE_ITEM_TYPE",
                "item_type must be LateCancelFee or NoShowFee",
            ));
        }
        if !self.unit_price.is_finite() || self.unit_price <= 0.0 {
            return Err(DomainError::validation_field(
                "unit_price",
                "INVALID_UNIT_PRICE",
                "unit_price must be strictly greater than zero",
            ));
        }
        if self.description.trim().is_empty() || self.description.trim().len() > 255 {
            return Err(DomainError::validation_field(
                "description",
                "INVALID_DESCRIPTION",
                "description must be 1-255 characters",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct SendPaymentLinkRequest {
    pub channel: String,
}

impl SendPaymentLinkRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if !matches!(self.channel.as_str(), "Email" | "SMS" | "WhatsApp") {
            return Err(DomainError::validation_field(
                "channel",
                "INVALID_CHANNEL",
                "channel must be Email, SMS, or WhatsApp",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SendPaymentLinkResponse {
    pub queued: bool,
    pub channel: String,
    pub invoice_id: Uuid,
    pub outbox_event_id: Uuid,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VoidInvoiceRequest {
    pub void_reason: String,
}

impl VoidInvoiceRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.void_reason.trim().len() < 5 {
            return Err(DomainError::validation_field(
                "void_reason",
                "REASON_TOO_SHORT",
                "void_reason must be at least 5 characters",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct IssueRefundRequest {
    pub amount: f64,
    pub refund_reason: String,
}

impl IssueRefundRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if !self.amount.is_finite() || self.amount <= 0.0 {
            return Err(DomainError::validation_field(
                "amount",
                "INVALID_REFUND_AMOUNT",
                "Refund amount must be strictly greater than zero",
            ));
        }
        if self.refund_reason.trim().len() < 5 {
            return Err(DomainError::validation_field(
                "refund_reason",
                "REASON_TOO_SHORT",
                "refund_reason must be at least 5 characters",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentWebhookAck {
    pub webhook_event_id: Uuid,
    pub processing_status: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invoice_fsm_enforces_zatca_transitions() {
        assert!(InvoiceStatus::Draft.can_transition_to(InvoiceStatus::Issued));
        assert!(InvoiceStatus::Issued.can_transition_to(InvoiceStatus::Voided));
        assert!(InvoiceStatus::Issued.can_transition_to(InvoiceStatus::Paid));
        assert!(InvoiceStatus::Paid.can_transition_to(InvoiceStatus::Refunded));
        assert!(!InvoiceStatus::Paid.can_transition_to(InvoiceStatus::Voided));
        assert!(!InvoiceStatus::Voided.can_transition_to(InvoiceStatus::Paid));
        assert!(!InvoiceStatus::Refunded.can_transition_to(InvoiceStatus::Issued));
    }

    #[test]
    fn zatca_tlv_qr_encodes_all_five_tags_deterministically() {
        let b64 = encode_zatca_tlv_qr(
            "Al-Shifa Clinic",
            "300000000000003",
            "2026-12-23T10:00:00Z",
            "287.50",
            "37.50",
        );
        assert!(!b64.is_empty());
        assert_eq!(b64.len() % 4, 0);
        // Tag 1 (0x01) + len 15 (0x0f) + 'A' (0x41) -> 0x01 0x0f 0x41 -> "AQ9B"
        assert!(b64.starts_with("AQ9B"));
    }

    #[test]
    fn split_vat_inclusive_amount_has_zero_halala_drift_across_edge_cases() {
        let rate = Decimal::new(1500, 2);
        for cents in [4i64, 100, 2005, 3334, 5000, 10000, 28750, 99999] {
            let gross = Decimal::new(cents, 2);
            let (taxable, vat) = split_vat_inclusive_amount(gross, rate);
            assert_eq!(taxable + vat, gross, "penny drift on gross={gross}");
            assert!(taxable >= Decimal::ZERO && vat >= Decimal::ZERO);
        }
        let (ex_taxable, ex_vat) =
            split_vat_inclusive_amount(Decimal::new(25000, 2), Decimal::ZERO);
        assert_eq!(ex_taxable, Decimal::new(25000, 2));
        assert_eq!(ex_vat, Decimal::ZERO);
    }
}
