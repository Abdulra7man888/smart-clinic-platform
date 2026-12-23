//! Modular route handlers for `billing_insurance` — 1:1 with `api/openapi.yaml`.
//! Split into `catalog.rs` (pricing/promos/subscriptions/saved cards), `invoices_payments.rs`
//! (invoices/credit notes/fees/void/payments/refunds), and remaining M4-S2 stubs below.

mod catalog;
mod invoices_payments;

use crate::{error::ApiError, state::AppState};
use axum::{
    routing::{delete, get, patch, post},
    Router,
};
use clinic_domain::shared::error::DomainError;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/billing/reports/vat-export", get(export_vat_ledger))
        .route("/billing/reports/vat-ledger", get(get_vat_ledger_report))
        .route(
            "/discovery/subscription-plans",
            get(catalog::list_public_subscription_plans),
        )
        .route(
            "/doctor-payouts",
            get(list_clinic_doctor_payouts).post(generate_doctor_payout_batch),
        )
        .route("/doctor-payouts/:id/approve", post(approve_doctor_payout))
        .route(
            "/doctor-payouts/:id/mark-transferred",
            post(mark_doctor_payout_transferred),
        )
        .route(
            "/doctor-payouts/:id/statement-url",
            get(get_doctor_payout_statement_url),
        )
        .route(
            "/doctors/me/activity-summary",
            get(get_doctor_activity_summary),
        )
        .route("/doctors/me/payouts", get(list_doctor_own_payouts))
        .route(
            "/insurance-claims",
            get(list_insurance_claims).post(submit_insurance_claim),
        )
        .route(
            "/insurance-claims/:id/adjudicate",
            post(adjudicate_insurance_claim),
        )
        .route("/insurance-claims/:id/appeal", post(appeal_denied_claim))
        .route("/insurance-claims/:id/eob-url", get(get_claim_eob_url))
        .route(
            "/insurance-claims/:id/rebill-patient",
            post(rebill_denied_claim_to_patient),
        )
        .route(
            "/insurance-policies/:id/verify-eligibility",
            post(verify_insurance_eligibility),
        )
        .route(
            "/insurance-policies/queue",
            get(list_insurance_eligibility_queue),
        )
        .route("/invoices", get(invoices_payments::list_invoices))
        .route("/invoices/:id", get(invoices_payments::get_invoice))
        .route(
            "/invoices/:id/credit-notes",
            post(invoices_payments::issue_zatca_credit_note),
        )
        .route(
            "/invoices/:id/fee-items",
            post(invoices_payments::add_late_or_no_show_fee_invoice),
        )
        .route(
            "/invoices/:id/payments",
            post(invoices_payments::capture_invoice_payment),
        )
        .route(
            "/invoices/:id/payments/retry",
            post(invoices_payments::retry_invoice_payment),
        )
        .route(
            "/invoices/:id/pdf-url",
            get(invoices_payments::get_invoice_pdf_url),
        )
        .route(
            "/invoices/:id/send-payment-link",
            post(invoices_payments::send_invoice_payment_link),
        )
        .route(
            "/invoices/:id/void",
            post(invoices_payments::void_unpaid_invoice),
        )
        .route(
            "/patient-subscriptions/:id/cancel",
            post(catalog::cancel_patient_subscription),
        )
        .route(
            "/patients/:patientId/insurance-policies",
            get(list_patient_insurance_policies).post(create_insurance_policy),
        )
        .route(
            "/patients/:patientId/insurance-policies/:policyId",
            patch(update_insurance_policy),
        )
        .route(
            "/patients/:patientId/subscriptions",
            get(catalog::list_patient_subscriptions).post(catalog::enroll_patient_subscription),
        )
        .route("/payments", get(invoices_payments::list_payments_ledger))
        .route(
            "/payments/:id/refund",
            post(invoices_payments::issue_payment_refund),
        )
        .route(
            "/promo-codes",
            get(catalog::list_promo_codes).post(catalog::create_promo_code),
        )
        .route(
            "/promo-codes/:id",
            patch(catalog::update_promo_code).delete(catalog::delete_promo_code),
        )
        .route(
            "/promo-codes/validate",
            post(invoices_payments::validate_promo_code),
        )
        .route(
            "/saved-payment-methods",
            get(catalog::list_saved_payment_methods).post(catalog::add_saved_payment_method),
        )
        .route(
            "/saved-payment-methods/:id",
            delete(catalog::delete_saved_payment_method),
        )
        .route(
            "/service-pricings",
            get(catalog::list_service_pricings).post(catalog::create_service_pricing),
        )
        .route(
            "/service-pricings/:id",
            patch(catalog::update_service_pricing).delete(catalog::delete_service_pricing),
        )
        .route(
            "/subscription-plans",
            get(catalog::list_clinic_subscription_plans).post(catalog::create_subscription_plan),
        )
        .route(
            "/subscription-plans/:id",
            patch(catalog::update_subscription_plan),
        )
}

async fn export_vat_ledger() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /billing/reports/vat-export",
    }))
}
async fn get_vat_ledger_report() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /billing/reports/vat-ledger",
    }))
}
async fn list_clinic_doctor_payouts() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /doctor-payouts",
    }))
}
async fn generate_doctor_payout_batch() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /doctor-payouts",
    }))
}
async fn approve_doctor_payout() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /doctor-payouts/{id}/approve",
    }))
}
async fn mark_doctor_payout_transferred() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /doctor-payouts/{id}/mark-transferred",
    }))
}
async fn get_doctor_payout_statement_url() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /doctor-payouts/{id}/statement-url",
    }))
}
async fn get_doctor_activity_summary() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /doctors/me/activity-summary",
    }))
}
async fn list_doctor_own_payouts() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /doctors/me/payouts",
    }))
}
async fn list_insurance_claims() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /insurance-claims",
    }))
}
async fn submit_insurance_claim() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /insurance-claims",
    }))
}
async fn adjudicate_insurance_claim() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /insurance-claims/{id}/adjudicate",
    }))
}
async fn appeal_denied_claim() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /insurance-claims/{id}/appeal",
    }))
}
async fn get_claim_eob_url() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /insurance-claims/{id}/eob-url",
    }))
}
async fn rebill_denied_claim_to_patient() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /insurance-claims/{id}/rebill-patient",
    }))
}
async fn verify_insurance_eligibility() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /insurance-policies/{id}/verify-eligibility",
    }))
}
async fn list_insurance_eligibility_queue() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /insurance-policies/queue",
    }))
}
async fn list_patient_insurance_policies() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /patients/{patientId}/insurance-policies",
    }))
}
async fn create_insurance_policy() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /patients/{patientId}/insurance-policies",
    }))
}
async fn update_insurance_policy() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "PATCH /patients/{patientId}/insurance-policies/{policyId}",
    }))
}
