//! Route skeleton for `billing_insurance` — generated 1:1 from `api/openapi.yaml`.
//! Every OpenAPI operation is pre-registered so no endpoint is missed across Milestones 1–4.

use crate::{
    error::ApiError, middleware::auth::AuthContext, services::checkout_payments, state::AppState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, patch, post},
    Json, Router,
};
use clinic_domain::scheduling::models::{
    CapturePaymentRequest, InvoiceView, PaymentView, ValidatePromoCodeRequest,
    ValidatePromoCodeResponse,
};
use clinic_domain::shared::error::DomainError;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/billing/reports/vat-export", get(export_vat_ledger))
        .route("/billing/reports/vat-ledger", get(get_vat_ledger_report))
        .route(
            "/discovery/subscription-plans",
            get(list_public_subscription_plans),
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
        .route("/invoices", get(list_invoices))
        .route("/invoices/:id", get(get_invoice))
        .route("/invoices/:id/credit-notes", post(issue_zatca_credit_note))
        .route(
            "/invoices/:id/fee-items",
            post(add_late_or_no_show_fee_invoice),
        )
        .route("/invoices/:id/payments", post(capture_invoice_payment))
        .route("/invoices/:id/payments/retry", post(retry_invoice_payment))
        .route("/invoices/:id/pdf-url", get(get_invoice_pdf_url))
        .route(
            "/invoices/:id/send-payment-link",
            post(send_invoice_payment_link),
        )
        .route("/invoices/:id/void", post(void_unpaid_invoice))
        .route(
            "/patient-subscriptions/:id/cancel",
            post(cancel_patient_subscription),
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
            get(list_patient_subscriptions).post(enroll_patient_subscription),
        )
        .route("/payments", get(list_payments_ledger))
        .route("/payments/:id/refund", post(issue_payment_refund))
        .route(
            "/promo-codes",
            get(list_promo_codes).post(create_promo_code),
        )
        .route(
            "/promo-codes/:id",
            patch(update_promo_code).delete(delete_promo_code),
        )
        .route("/promo-codes/validate", post(validate_promo_code))
        .route(
            "/saved-payment-methods",
            get(list_saved_payment_methods).post(add_saved_payment_method),
        )
        .route(
            "/saved-payment-methods/:id",
            delete(delete_saved_payment_method),
        )
        .route(
            "/service-pricings",
            get(list_service_pricings).post(create_service_pricing),
        )
        .route(
            "/service-pricings/:id",
            patch(update_service_pricing).delete(delete_service_pricing),
        )
        .route(
            "/subscription-plans",
            get(list_clinic_subscription_plans).post(create_subscription_plan),
        )
        .route("/subscription-plans/:id", patch(update_subscription_plan))
}

/// GET /billing/reports/vat-export [Milestone 4] — Download accounting CSV/PDF VAT ledger export (SCR-053)
async fn export_vat_ledger() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /billing/reports/vat-export",
    }))
}
/// GET /billing/reports/vat-ledger [Milestone 4] — ZATCA VAT summary (0% ExemptHealthcareCitizen vs 15% Standard15 + CreditNotes) for clinic period (SCR-053)
async fn get_vat_ledger_report() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /billing/reports/vat-ledger",
    }))
}
/// GET /discovery/subscription-plans [Milestone 4] — List active care memberships & multi-visit packages (SCR-025)
async fn list_public_subscription_plans() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /discovery/subscription-plans",
    }))
}
/// GET /doctor-payouts [Milestone 4] — Billing Specialist list of Commission/Hybrid consultant payout batches (SCR-053)
async fn list_clinic_doctor_payouts() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /doctor-payouts",
    }))
}
/// POST /doctor-payouts [Milestone 4] — Generate DoctorPayout statement for Commission/Hybrid doctor (returns 422 StateMachineViolation for Salaried doctors per trg_01_doctor_payouts_hybrid_guard) (SCR-053)
async fn generate_doctor_payout_batch() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /doctor-payouts",
    }))
}
/// POST /doctor-payouts/{id}/approve [Milestone 4] — Billing Specialist approves consultant payout batch (SCR-053)
async fn approve_doctor_payout() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /doctor-payouts/{id}/approve",
    }))
}
/// POST /doctor-payouts/{id}/mark-transferred [Milestone 4] — Record bank transfer reference for approved consultant payout (SCR-053)
async fn mark_doctor_payout_transferred() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /doctor-payouts/{id}/mark-transferred",
    }))
}
/// GET /doctor-payouts/{id}/statement-url [Milestone 4] — Presigned GET URL for consultant payout statement PDF (SCR-039, SCR-053)
async fn get_doctor_payout_statement_url() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /doctor-payouts/{id}/statement-url",
    }))
}
/// GET /doctors/me/activity-summary [Milestone 4] — Monthly consultation volume & clinical activity summary for all doctors (Salaried, Commission, Hybrid) (SCR-039)
async fn get_doctor_activity_summary() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /doctors/me/activity-summary",
    }))
}
/// GET /doctors/me/payouts [Milestone 4] — List consultant revenue-share payout statements (returns empty list + salaried_excluded=true for Salaried doctors per FR-6.5) (SCR-039)
async fn list_doctor_own_payouts() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /doctors/me/payouts",
    }))
}
/// GET /insurance-claims [Milestone 4] — Billing Specialist CPT/ICD-10 InsuranceClaim queue (SCR-052)
async fn list_insurance_claims() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /insurance-claims",
    }))
}
/// POST /insurance-claims [Milestone 4] — Submit CPT/ICD-10 InsuranceClaim for an invoice against an active InsurancePolicy (SCR-052)
async fn submit_insurance_claim() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /insurance-claims",
    }))
}
/// POST /insurance-claims/{id}/adjudicate [Milestone 4] — Record insurer adjudication (Approved/Denied) + EOB remittance payment settling invoice PartiallyPaid -> Paid (SCR-052)
async fn adjudicate_insurance_claim() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /insurance-claims/{id}/adjudicate",
    }))
}
/// POST /insurance-claims/{id}/appeal [Milestone 4] — Appeal Denied InsuranceClaim with updated CPT/ICD-10 coding and notes (SCR-052)
async fn appeal_denied_claim() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /insurance-claims/{id}/appeal",
    }))
}
/// GET /insurance-claims/{id}/eob-url [Milestone 4] — Presigned GET URL for insurer Explanation of Benefits (EOB) PDF (SCR-024, SCR-052)
async fn get_claim_eob_url() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /insurance-claims/{id}/eob-url",
    }))
}
/// POST /insurance-claims/{id}/rebill-patient [Milestone 4] — Transfer uncovered balance from Denied/Partially Adjusted claim to patient responsibility (SCR-052)
async fn rebill_denied_claim_to_patient() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /insurance-claims/{id}/rebill-patient",
    }))
}
/// POST /insurance-policies/{id}/verify-eligibility [Milestone 4] — Run NPHIES/insurer eligibility check or manual staff override updating copay & deductible (SCR-051)
async fn verify_insurance_eligibility() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /insurance-policies/{id}/verify-eligibility",
    }))
}
/// GET /insurance-policies/queue [Milestone 4] — Billing Specialist queue of policies needing NPHIES/insurer eligibility verification (SCR-051)
async fn list_insurance_eligibility_queue() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /insurance-policies/queue",
    }))
}
/// GET /invoices [Milestone 4] — List invoices for Patient Portal (cursor) or Billing Ledger (hybrid offset/cursor) (SCR-010, SCR-024, SCR-049)
async fn list_invoices() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /invoices",
    }))
}
/// GET /invoices/{id} — Get itemized Invoice with ZATCA TLV QR, VAT rate breakdown, and Payment history (SCR-013, SCR-024, SCR-049)
async fn get_invoice(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<InvoiceView>, ApiError> {
    let inv = checkout_payments::get_invoice(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(inv))
}
/// POST /invoices/{id}/credit-notes [Milestone 4] — Issue linked ZATCA Fatoora (Wave 2) CreditNote/DebitNote instead of mutating cleared invoice (FR-6.5, SCR-050)
async fn issue_zatca_credit_note() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /invoices/{id}/credit-notes",
    }))
}
/// POST /invoices/{id}/fee-items [Milestone 4] — Apply LateCancelFee or NoShowFee item to Draft invoice or create linked DebitNote/fee invoice (SCR-050)
async fn add_late_or_no_show_fee_invoice() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /invoices/{id}/fee-items",
    }))
}
/// POST /invoices/{invoiceId}/payments — Idempotent payment capture/hold with canonical `appointments -> invoices` FOR UPDATE lock & 422 HOLD_EXPIRED guard (SCR-013, SCR-024)
async fn capture_invoice_payment(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(invoice_id): Path<Uuid>,
    Json(req): Json<CapturePaymentRequest>,
) -> Result<(StatusCode, Json<PaymentView>), ApiError> {
    let payment = checkout_payments::capture_invoice_payment(&state, &ctx, invoice_id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(payment)))
}
/// POST /invoices/{id}/payments/retry [Milestone 4] — Billing Specialist retries failed payment capture with fresh Idempotency-Key (SCR-050)
async fn retry_invoice_payment() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /invoices/{id}/payments/retry",
    }))
}
/// GET /invoices/{id}/pdf-url [Milestone 4] — Mint short-lived presigned GET URL for ZATCA VAT tax invoice/receipt PDF (SCR-024, SCR-049)
async fn get_invoice_pdf_url() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /invoices/{id}/pdf-url",
    }))
}
/// POST /invoices/{id}/send-payment-link [Milestone 4] — Receptionist dispatches SMS/WhatsApp/Email checkout link for walk-in/phone booking (SCR-045)
async fn send_invoice_payment_link() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /invoices/{id}/send-payment-link",
    }))
}
/// POST /invoices/{id}/void [Milestone 4] — Void an unpaid Draft/Issued invoice (Issued -> Voided) (SCR-050)
async fn void_unpaid_invoice() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /invoices/{id}/void",
    }))
}
/// POST /patient-subscriptions/{id}/cancel [Milestone 4] — Cancel auto-renewal or active subscription (SCR-025)
async fn cancel_patient_subscription() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /patient-subscriptions/{id}/cancel",
    }))
}
/// GET /patients/{patientId}/insurance-policies [Milestone 4] — List patient InsurancePolicies (policy/member IDs decrypted & masked for authorized roles) (SCR-025)
async fn list_patient_insurance_policies() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /patients/{patientId}/insurance-policies",
    }))
}
/// POST /patients/{patientId}/insurance-policies [Milestone 4] — Add InsurancePolicy (encrypts policy_number & member_id via Cloud KMS AEAD + HMAC blind index) (SCR-025)
async fn create_insurance_policy() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /patients/{patientId}/insurance-policies",
    }))
}
/// PATCH /patients/{patientId}/insurance-policies/{policyId} [Milestone 4] — Update patient InsurancePolicy (SCR-025)
async fn update_insurance_policy() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "PATCH /patients/{patientId}/insurance-policies/{policyId}",
    }))
}
/// GET /patients/{patientId}/subscriptions [Milestone 4] — List patient subscriptions (SCR-025)
async fn list_patient_subscriptions() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /patients/{patientId}/subscriptions",
    }))
}
/// POST /patients/{patientId}/subscriptions [Milestone 4] — Enroll patient in SubscriptionPlan & generate idempotent Invoice (SCR-025)
async fn enroll_patient_subscription() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /patients/{patientId}/subscriptions",
    }))
}
/// GET /payments [Milestone 4] — Billing Specialist payment & idempotency audit ledger (SCR-049)
async fn list_payments_ledger() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /payments",
    }))
}
/// POST /payments/{id}/refund [Milestone 4] — Idempotent full or partial gateway refund + automatic ZATCA CreditNote trigger (SCR-050)
async fn issue_payment_refund() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /payments/{id}/refund",
    }))
}
/// GET /promo-codes [Milestone 4] — List clinic promo codes (SCR-054)
async fn list_promo_codes() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /promo-codes",
    }))
}
/// POST /promo-codes [Milestone 4] — Create clinic promo code (SCR-054)
async fn create_promo_code() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /promo-codes",
    }))
}
/// PATCH /promo-codes/{id} [Milestone 4] — Update promo code (SCR-054)
async fn update_promo_code() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "PATCH /promo-codes/{id}",
    }))
}
/// DELETE /promo-codes/{id} [Milestone 4] — Soft-delete promo code (SCR-054)
async fn delete_promo_code() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "DELETE /promo-codes/{id}",
    }))
}
/// POST /promo-codes/validate — Validate promo code and preview discount amount during checkout (SCR-013)
async fn validate_promo_code(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<ValidatePromoCodeRequest>,
) -> Result<Json<ValidatePromoCodeResponse>, ApiError> {
    let resp = checkout_payments::validate_promo_code(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}
/// GET /saved-payment-methods [Milestone 4] — List tokenized saved cards/wallets for active patient (SCR-013, SCR-025)
async fn list_saved_payment_methods() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /saved-payment-methods",
    }))
}
/// POST /saved-payment-methods [Milestone 4] — Store gateway-tokenized payment method encrypted via Cloud KMS AEAD (SCR-025)
async fn add_saved_payment_method() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /saved-payment-methods",
    }))
}
/// DELETE /saved-payment-methods/{id} [Milestone 4] — Remove a saved payment method (SCR-025)
async fn delete_saved_payment_method() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "DELETE /saved-payment-methods/{id}",
    }))
}
/// GET /service-pricings [Milestone 4] — List clinic fee schedule rules (SCR-054)
async fn list_service_pricings() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /service-pricings",
    }))
}
/// POST /service-pricings [Milestone 4] — Create fee schedule entry by doctor/department/visit type (SCR-054)
async fn create_service_pricing() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /service-pricings",
    }))
}
/// PATCH /service-pricings/{id} [Milestone 4] — Update fee schedule entry (SCR-054)
async fn update_service_pricing() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "PATCH /service-pricings/{id}",
    }))
}
/// DELETE /service-pricings/{id} [Milestone 4] — Soft-delete fee schedule entry (SCR-054)
async fn delete_service_pricing() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "DELETE /service-pricings/{id}",
    }))
}
/// GET /subscription-plans [Milestone 4] — List clinic subscription plans & multi-visit packages (SCR-054)
async fn list_clinic_subscription_plans() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "GET /subscription-plans",
    }))
}
/// POST /subscription-plans [Milestone 4] — Create clinic membership or multi-visit package (SCR-054)
async fn create_subscription_plan() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /subscription-plans",
    }))
}
/// PATCH /subscription-plans/{id} [Milestone 4] — Update subscription plan (SCR-054)
async fn update_subscription_plan() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "PATCH /subscription-plans/{id}",
    }))
}
