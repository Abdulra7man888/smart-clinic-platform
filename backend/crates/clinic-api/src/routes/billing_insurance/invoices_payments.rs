//! Thin HTTP adapters for Invoices, PDF Receipts, ZATCA Credit/Debit Notes, Fee Items,
//! Payment Links, Voids, Payments Ledger, Payment Retry & Refunds (`SCR-024`, `045`, `049`, `050`).

use crate::{
    error::ApiError,
    middleware::auth::AuthContext,
    services::{billing_invoices, billing_payments, checkout_payments},
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use clinic_domain::{
    billing_insurance::ledger::{
        AddFeeItemRequest, InvoiceListResponse, IssueCreditNoteRequest, IssueRefundRequest,
        ListInvoicesQuery, ListPaymentsQuery, PaymentListResponse, SendPaymentLinkRequest,
        SendPaymentLinkResponse, VoidInvoiceRequest,
    },
    ehr_clinical::attachments::PresignedDownloadResponse,
    scheduling::models::{
        CapturePaymentRequest, InvoiceView, PaymentView, ValidatePromoCodeRequest,
        ValidatePromoCodeResponse,
    },
};
use uuid::Uuid;

pub async fn list_invoices(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(query): Query<ListInvoicesQuery>,
) -> Result<Json<InvoiceListResponse>, ApiError> {
    let resp = billing_invoices::list_invoices(&state, &ctx, query)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

pub async fn get_invoice(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<InvoiceView>, ApiError> {
    let inv = checkout_payments::get_invoice(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(inv))
}

pub async fn get_invoice_pdf_url(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<PresignedDownloadResponse>, ApiError> {
    let resp = billing_invoices::get_invoice_pdf_url(&state, &ctx, id)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

pub async fn issue_zatca_credit_note(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<IssueCreditNoteRequest>,
) -> Result<(StatusCode, Json<InvoiceView>), ApiError> {
    let note = billing_invoices::issue_zatca_credit_note(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(note)))
}

pub async fn add_late_or_no_show_fee_invoice(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<AddFeeItemRequest>,
) -> Result<(StatusCode, Json<InvoiceView>), ApiError> {
    let inv = billing_invoices::add_late_or_no_show_fee_invoice(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(inv)))
}

pub async fn capture_invoice_payment(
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

pub async fn retry_invoice_payment(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(invoice_id): Path<Uuid>,
    Json(req): Json<CapturePaymentRequest>,
) -> Result<(StatusCode, Json<PaymentView>), ApiError> {
    let payment = billing_payments::retry_invoice_payment(&state, &ctx, invoice_id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(payment)))
}

pub async fn send_invoice_payment_link(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<SendPaymentLinkRequest>,
) -> Result<(StatusCode, Json<SendPaymentLinkResponse>), ApiError> {
    let resp = billing_invoices::send_invoice_payment_link(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::ACCEPTED, Json(resp)))
}

pub async fn void_unpaid_invoice(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<VoidInvoiceRequest>,
) -> Result<Json<InvoiceView>, ApiError> {
    let inv = billing_invoices::void_unpaid_invoice(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(inv))
}

pub async fn list_payments_ledger(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(query): Query<ListPaymentsQuery>,
) -> Result<Json<PaymentListResponse>, ApiError> {
    let resp = billing_payments::list_payments_ledger(&state, &ctx, query)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

pub async fn issue_payment_refund(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<IssueRefundRequest>,
) -> Result<(StatusCode, Json<PaymentView>), ApiError> {
    let payment = billing_payments::issue_payment_refund(&state, &ctx, id, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(payment)))
}

pub async fn validate_promo_code(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<ValidatePromoCodeRequest>,
) -> Result<Json<ValidatePromoCodeResponse>, ApiError> {
    let resp = checkout_payments::validate_promo_code(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}
