//! Strategy Pattern for ZATCA VAT (0% Citizen Healthcare Exemption vs. 15% Standard)
//! and Promotional Discount Calculation (`Percentage` vs. `FixedAmount`).
//! Keeps financial domain math 100% pure, decimal-exact, and unit-tested inside `clinic-domain`
//! so `clinic-infra` repositories execute SQL only (strict SRP & DIP).

use rust_decimal::Decimal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VatPolicy {
    /// Saudi citizen healthcare services (ZATCA 0% ExemptHealthcareCitizen).
    ExemptHealthcareCitizen,
    /// Standard 15% KSA VAT (ZATCA Standard15).
    Standard15,
}

impl VatPolicy {
    pub fn for_patient(is_vat_exempt_citizen: bool) -> Self {
        if is_vat_exempt_citizen {
            Self::ExemptHealthcareCitizen
        } else {
            Self::Standard15
        }
    }

    pub fn rate_percent(self) -> Decimal {
        match self {
            Self::ExemptHealthcareCitizen => Decimal::new(0, 2),
            Self::Standard15 => Decimal::new(1500, 2),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PromoDiscountStrategy {
    Percentage(Decimal),
    FixedAmount(Decimal),
}

impl PromoDiscountStrategy {
    pub fn from_type_and_value(discount_type: &str, value: Decimal) -> Option<Self> {
        let clamped = value.max(Decimal::ZERO);
        match discount_type {
            "Percentage" => Some(Self::Percentage(clamped.min(Decimal::new(100, 0)))),
            "FixedAmount" => Some(Self::FixedAmount(clamped)),
            _ => None,
        }
    }

    /// Computes a 2-decimal-place discount clamped to `[0.00, subtotal]`.
    pub fn compute_discount(self, subtotal: Decimal) -> Decimal {
        let safe_sub = subtotal.max(Decimal::ZERO).round_dp(2);
        let raw = match self {
            Self::Percentage(pct) => (safe_sub * pct) / Decimal::new(100, 0),
            Self::FixedAmount(fixed) => fixed,
        };
        raw.min(safe_sub).max(Decimal::ZERO).round_dp(2)
    }
}

/// Exact 2-dp invoice breakdown satisfying all PostgreSQL `chk_invoices_*` and `chk_invoice_items_*` invariants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvoiceTotalsBreakdown {
    pub subtotal_amount: Decimal,
    pub discount_amount: Decimal,
    pub taxable_amount: Decimal,
    pub vat_rate_applied: Decimal,
    pub vat_amount: Decimal,
    pub total_amount: Decimal,
    pub consultation_line_vat: Decimal,
    pub consultation_line_total: Decimal,
    pub discount_line_vat: Decimal,
    pub discount_line_total: Decimal,
}

/// Computes exact invoice header and line-item totals using the supplied VAT policy and discount.
pub fn compute_invoice_breakdown(
    unit_price: Decimal,
    discount_amount: Decimal,
    vat_policy: VatPolicy,
) -> InvoiceTotalsBreakdown {
    let subtotal = unit_price.max(Decimal::ZERO).round_dp(2);
    let discount = discount_amount.min(subtotal).max(Decimal::ZERO).round_dp(2);
    let taxable = (subtotal - discount).round_dp(2);
    let vat_rate = vat_policy.rate_percent();
    let vat_amount = ((taxable * vat_rate) / Decimal::new(100, 0)).round_dp(2);
    let total_amount = (taxable + vat_amount).round_dp(2);

    let line1_vat = ((subtotal * vat_rate) / Decimal::new(100, 0)).round_dp(2);
    let line1_total = (subtotal + line1_vat).round_dp(2);

    // Ensure line VAT sums identically to invoice VAT with zero penny drift.
    let disc_vat = (vat_amount - line1_vat).round_dp(2);
    let disc_total = (-discount + disc_vat).round_dp(2);

    InvoiceTotalsBreakdown {
        subtotal_amount: subtotal,
        discount_amount: discount,
        taxable_amount: taxable,
        vat_rate_applied: vat_rate,
        vat_amount,
        total_amount,
        consultation_line_vat: line1_vat,
        consultation_line_total: line1_total,
        discount_line_vat: disc_vat,
        discount_line_total: disc_total,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn citizen_exemption_applies_zero_vat_and_preserves_db_invariants() {
        let b = compute_invoice_breakdown(
            Decimal::new(25000, 2),
            Decimal::new(2500, 2),
            VatPolicy::for_patient(true),
        );
        assert_eq!(b.subtotal_amount, Decimal::new(25000, 2));
        assert_eq!(b.discount_amount, Decimal::new(2500, 2));
        assert_eq!(b.taxable_amount, Decimal::new(22500, 2));
        assert_eq!(b.vat_rate_applied, Decimal::new(0, 2));
        assert_eq!(b.vat_amount, Decimal::new(0, 2));
        assert_eq!(b.total_amount, Decimal::new(22500, 2));
        assert_eq!(
            b.consultation_line_total + b.discount_line_total,
            b.total_amount
        );
    }

    #[test]
    fn standard_15_vat_and_promo_strategies_have_zero_penny_drift() {
        let pct_discount =
            PromoDiscountStrategy::from_type_and_value("Percentage", Decimal::new(15, 0))
                .unwrap()
                .compute_discount(Decimal::new(33333, 2));
        assert_eq!(pct_discount, Decimal::new(5000, 2));

        let b = compute_invoice_breakdown(
            Decimal::new(33333, 2),
            pct_discount,
            VatPolicy::for_patient(false),
        );
        assert_eq!(b.taxable_amount, b.subtotal_amount - b.discount_amount);
        assert_eq!(b.total_amount, b.taxable_amount + b.vat_amount);
        assert_eq!(b.consultation_line_vat + b.discount_line_vat, b.vat_amount);
        assert_eq!(
            b.consultation_line_total + b.discount_line_total,
            b.total_amount
        );

        let capped =
            PromoDiscountStrategy::from_type_and_value("FixedAmount", Decimal::new(99900, 2))
                .unwrap()
                .compute_discount(Decimal::new(20000, 2));
        assert_eq!(capped, Decimal::new(20000, 2));
    }
}
