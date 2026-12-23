//! ZATCA VAT Reporting & Hybrid Consultant Payout Domain Models, FSM & Split Strategy
//! (`SCR-039`, `SCR-053`, `FR-6.5`).

use crate::shared::{error::DomainError, pagination::HybridPageMeta};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PayoutStatus {
    Draft,
    PendingApproval,
    Approved,
    Transferred,
    Failed,
}

impl FromStr for PayoutStatus {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Draft" => Ok(Self::Draft),
            "PendingApproval" => Ok(Self::PendingApproval),
            "Approved" => Ok(Self::Approved),
            "Transferred" => Ok(Self::Transferred),
            "Failed" => Ok(Self::Failed),
            other => Err(DomainError::Validation(format!(
                "Invalid payout status: {other}"
            ))),
        }
    }
}

impl PayoutStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Draft => "Draft",
            Self::PendingApproval => "PendingApproval",
            Self::Approved => "Approved",
            Self::Transferred => "Transferred",
            Self::Failed => "Failed",
        }
    }

    pub fn can_approve(self) -> bool {
        matches!(self, Self::Draft | Self::PendingApproval)
    }

    pub fn can_mark_transferred(self) -> bool {
        matches!(self, Self::Approved)
    }
}

/// Strategy: computes exact 2-dp `(clinic_share_amount, doctor_net_payout)` with zero halala drift,
/// guaranteeing `clinic_share_amount + doctor_net_payout == gross_revenue.round_dp(2)` per `chk_doctor_payouts_split_math`.
/// Complexity: O(1) time, O(1) space.
pub fn compute_payout_split(
    gross_revenue: Decimal,
    commission_rate_percent: Decimal,
) -> (Decimal, Decimal) {
    let gross = gross_revenue.max(Decimal::ZERO).round_dp(2);
    let rate = commission_rate_percent
        .clamp(Decimal::ZERO, Decimal::new(100, 0))
        .round_dp(2);
    let doctor_net = ((gross * rate) / Decimal::new(100, 0)).round_dp(2);
    let clinic_share = (gross - doctor_net).round_dp(2);
    (clinic_share, doctor_net)
}

/// Parses optional `YYYY-MM` query string into `(month_label, start_date, next_month_start_date)`.
pub fn parse_activity_month(
    month: Option<&str>,
) -> Result<(String, NaiveDate, NaiveDate), DomainError> {
    let (year, m) = if let Some(raw) = month.map(str::trim).filter(|s| !s.is_empty()) {
        let mut parts = raw.split('-');
        let y: i32 = parts.next().and_then(|s| s.parse().ok()).ok_or_else(|| {
            DomainError::validation_field("month", "INVALID_MONTH", "month must be YYYY-MM")
        })?;
        let mo: u32 = parts
            .next()
            .and_then(|s| s.parse().ok())
            .filter(|mo| (1..=12).contains(mo))
            .ok_or_else(|| {
                DomainError::validation_field("month", "INVALID_MONTH", "month must be YYYY-MM")
            })?;
        if parts.next().is_some() {
            return Err(DomainError::validation_field(
                "month",
                "INVALID_MONTH",
                "month must be YYYY-MM",
            ));
        }
        (y, mo)
    } else {
        let now = Utc::now().date_naive();
        (now.year(), now.month())
    };

    let start = NaiveDate::from_ymd_opt(year, m, 1).ok_or_else(|| {
        DomainError::validation_field("month", "INVALID_MONTH", "Invalid calendar month")
    })?;
    let (next_y, next_m) = if m == 12 {
        (year + 1, 1)
    } else {
        (year, m + 1)
    };
    let next_start = NaiveDate::from_ymd_opt(next_y, next_m, 1)
        .ok_or_else(|| DomainError::Internal("Failed to compute next month start".into()))?;
    Ok((format!("{year:04}-{m:02}"), start, next_start))
}

// -----------------------------------------------------------------------------
// VAT Ledger & Export (`SCR-053`)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct VatLedgerQuery {
    pub period_start: NaiveDate,
    pub period_end: NaiveDate,
}

impl VatLedgerQuery {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.period_end < self.period_start {
            return Err(DomainError::validation_field(
                "period_end",
                "INVALID_DATE_RANGE",
                "period_end must be on or after period_start",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct VatExportQuery {
    pub period_start: NaiveDate,
    pub period_end: NaiveDate,
    pub format: Option<String>,
}

impl VatExportQuery {
    pub fn validate(&self) -> Result<&str, DomainError> {
        if self.period_end < self.period_start {
            return Err(DomainError::validation_field(
                "period_end",
                "INVALID_DATE_RANGE",
                "period_end must be on or after period_start",
            ));
        }
        let fmt = self.format.as_deref().unwrap_or("csv");
        if !matches!(fmt, "csv" | "pdf") {
            return Err(DomainError::validation_field(
                "format",
                "INVALID_EXPORT_FORMAT",
                "format must be csv or pdf",
            ));
        }
        Ok(fmt)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VatLedgerReport {
    pub period_start: NaiveDate,
    pub period_end: NaiveDate,
    pub currency: String,
    pub exempt_healthcare_total: f64,
    pub taxable_15_subtotal: f64,
    pub vat_15_collected: f64,
    pub credit_notes_total: f64,
    pub net_vat_payable: f64,
    pub zatca_cleared_count: i64,
    pub zatca_pending_count: i64,
    pub zatca_rejected_count: i64,
}

// -----------------------------------------------------------------------------
// Doctor Payouts & Activity Summary (`SCR-039`, `SCR-053`)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorPayoutView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub doctor_id: Uuid,
    pub payout_batch_number: String,
    pub period_start_date: NaiveDate,
    pub period_end_date: NaiveDate,
    pub completed_encounters_count: i32,
    pub gross_consultation_revenue: f64,
    pub commission_rate_percent: f64,
    pub clinic_share_amount: f64,
    pub doctor_net_payout: f64,
    pub currency: String,
    pub status: String,
    pub approved_at: Option<DateTime<Utc>>,
    pub transferred_at: Option<DateTime<Utc>>,
    pub bank_transfer_reference: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListDoctorPayoutsQuery {
    pub status: Option<String>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

impl ListDoctorPayoutsQuery {
    pub fn validate(&self) -> Result<(), DomainError> {
        if let Some(ref st) = self.status {
            PayoutStatus::from_str(st)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorPayoutListResponse {
    pub data: Vec<DoctorPayoutView>,
    pub meta: HybridPageMeta,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GenerateDoctorPayoutRequest {
    pub doctor_id: Uuid,
    pub period_start_date: NaiveDate,
    pub period_end_date: NaiveDate,
}

impl GenerateDoctorPayoutRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.period_end_date < self.period_start_date {
            return Err(DomainError::validation_field(
                "period_end_date",
                "INVALID_PERIOD_RANGE",
                "period_end_date must be on or after period_start_date",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct MarkPayoutTransferredRequest {
    pub bank_transfer_reference: String,
}

impl MarkPayoutTransferredRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        let r = self.bank_transfer_reference.trim();
        if r.len() < 3 || r.len() > 128 {
            return Err(DomainError::validation_field(
                "bank_transfer_reference",
                "INVALID_BANK_REF",
                "bank_transfer_reference must be 3-128 characters",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorOwnPayoutsResponse {
    pub compensation_model: String,
    pub salaried_excluded: bool,
    pub data: Vec<DoctorPayoutView>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DoctorActivityQuery {
    pub month: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorActivitySummary {
    pub month: String,
    pub compensation_model: String,
    pub completed_encounters_count: i64,
    pub video_count: i64,
    pub in_person_count: i64,
    pub async_count: i64,
    pub average_rating: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payout_split_preserves_exact_gross_sum_and_fsm() {
        let gross = Decimal::new(33333, 2);
        let rate = Decimal::new(3500, 2);
        let (clinic_share, doc_net) = compute_payout_split(gross, rate);
        assert_eq!(clinic_share + doc_net, gross);
        assert_eq!(doc_net, Decimal::new(11667, 2));

        assert!(PayoutStatus::Draft.can_approve());
        assert!(!PayoutStatus::Approved.can_approve());
        assert!(PayoutStatus::Approved.can_mark_transferred());
        assert!(!PayoutStatus::Draft.can_mark_transferred());
    }

    #[test]
    fn activity_month_parser_handles_december_rollover() {
        let (label, start, next) = parse_activity_month(Some("2026-12")).unwrap();
        assert_eq!(label, "2026-12");
        assert_eq!(start, NaiveDate::from_ymd_opt(2026, 12, 1).unwrap());
        assert_eq!(next, NaiveDate::from_ymd_opt(2027, 1, 1).unwrap());
        assert!(parse_activity_month(Some("2026-13")).is_err());
    }
}
