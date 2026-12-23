//! Application Services for Invoice Ledger, PDF Presigning, ZATCA Credit/Debit Notes,
//! Late-Cancel / No-Show Fees, Payment Links & Unpaid Invoice Voiding (`SCR-024`, `045`, `049`, `050`).

use crate::{
    middleware::guards::require_roles, services::checkout_payments::require_idempotency_key,
    state::AppState,
};
use chrono::{Duration, Utc};
use clinic_domain::{
    billing_insurance::ledger::{
        AddFeeItemRequest, InvoiceListResponse, InvoiceStatus, IssueCreditNoteRequest,
        ListInvoicesQuery, SendPaymentLinkRequest, SendPaymentLinkResponse, VoidInvoiceRequest,
    },
    ehr_clinical::attachments::PresignedDownloadResponse,
    scheduling::models::InvoiceView,
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
        outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
    },
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::{billing_adjustments_repo, billing_ledger_repo},
};
use serde_json::json;
use uuid::Uuid;

const PDF_PRESIGN_TTL_SECS: u64 = 300;

pub async fn list_invoices(
    state: &AppState,
    ctx: &RequestContext,
    query: ListInvoicesQuery,
) -> Result<InvoiceListResponse, DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Receptionist,
            ActorRole::BillingSpecialist,
            ActorRole::Admin,
        ],
    )?;
    query.validate()?;

    let (clinic_filter, patient_filter) = if role == ActorRole::Patient {
        let pid = ctx.patient_id.ok_or_else(|| {
            DomainError::Validation("Active patient profile required".to_string())
        })?;
        (None, Some(pid))
    } else {
        (Some(ctx.require_clinic_id()?), None)
    };

    let mut tx = state.db.begin_tx(ctx).await?;
    let (data, meta) =
        billing_ledger_repo::list_invoices(&mut tx, clinic_filter, patient_filter, &query).await?;
    let _ = tx.rollback().await;
    Ok(InvoiceListResponse { data, meta })
}

pub async fn get_invoice_pdf_url(
    state: &AppState,
    ctx: &RequestContext,
    invoice_id: Uuid,
) -> Result<PresignedDownloadResponse, DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Receptionist,
            ActorRole::BillingSpecialist,
            ActorRole::Admin,
        ],
    )?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let meta = billing_ledger_repo::get_invoice_pdf_meta(&mut tx, invoice_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Invoice not found".to_string()))?;

    if role == ActorRole::Patient && ctx.patient_id != Some(meta.patient_id) {
        let _ = tx.rollback().await;
        return Err(DomainError::RebacForbidden {
            detail: "Cannot download receipt PDF for another patient's invoice".to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }

    let download_url = state
        .adapters
        .storage
        .presign_get(&meta.pdf_storage_key, PDF_PRESIGN_TTL_SECS)
        .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIExport",
        "Info",
        "Invoice",
        Some(meta.id),
        Some(meta.patient_id),
        "Success",
        json!({ "invoice_number": meta.invoice_number, "format": "pdf" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(PresignedDownloadResponse {
        download_url,
        expires_at: Utc::now() + Duration::seconds(PDF_PRESIGN_TTL_SECS as i64),
        content_type: Some("application/pdf".to_string()),
    })
}

pub async fn issue_zatca_credit_note(
    state: &AppState,
    ctx: &RequestContext,
    parent_invoice_id: Uuid,
    req: IssueCreditNoteRequest,
) -> Result<InvoiceView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    req.validate()?;
    let idempotency_key = require_idempotency_key(ctx)?;

    let mut tx = state.db.begin_tx(ctx).await?;
    if let Some(existing) =
        billing_adjustments_repo::find_invoice_by_idempotency_key(&mut tx, &idempotency_key).await?
    {
        let _ = tx.rollback().await;
        if existing.credit_note_for_invoice_id != Some(parent_invoice_id) {
            return Err(DomainError::IdempotencyConflict(
                "Idempotency-Key was already used for a different invoice adjustment".to_string(),
            ));
        }
        return Ok(existing);
    }

    let note = billing_adjustments_repo::issue_linked_adjustment_note(
        &mut tx,
        parent_invoice_id,
        &idempotency_key,
        &req,
    )
    .await?;

    let topic = if note.invoice_type == "CreditNote" {
        topics::BILLING_CREDIT_NOTE_ISSUED
    } else {
        topics::BILLING_INVOICE_ISSUED
    };
    let payload = OutboxPayloadEnvelope::v1(
        Some(ctx.request_id),
        json!({ "invoice_id": note.id, "parent_invoice_id": parent_invoice_id, "clinic_id": note.clinic_id }),
    );
    enqueue_outbox(
        &mut tx,
        &NewOutboxEvent {
            clinic_id: Some(note.clinic_id),
            topic: topic.to_string(),
            payload: serde_json::to_value(payload)
                .map_err(|e| DomainError::Internal(e.to_string()))?,
            idempotency_key: Some(format!("zatca:note:{}", note.id)),
        },
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "InvoiceIssued",
        "High",
        "Invoice",
        Some(note.id),
        Some(note.patient_id),
        "Success",
        json!({
            "invoice_type": note.invoice_type,
            "credit_note_for_invoice_id": parent_invoice_id,
            "total_amount": note.total_amount,
            "reason": req.reason.trim(),
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(note)
}

pub async fn add_late_or_no_show_fee_invoice(
    state: &AppState,
    ctx: &RequestContext,
    invoice_id: Uuid,
    req: AddFeeItemRequest,
) -> Result<InvoiceView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    req.validate()?;
    let idempotency_key = require_idempotency_key(ctx)?;

    let mut tx = state.db.begin_tx(ctx).await?;
    if let Some(existing) =
        billing_adjustments_repo::find_invoice_by_idempotency_key(&mut tx, &idempotency_key).await?
    {
        let _ = tx.rollback().await;
        if existing.credit_note_for_invoice_id != Some(invoice_id) && existing.id != invoice_id {
            return Err(DomainError::IdempotencyConflict(
                "Idempotency-Key was already used for a different invoice".to_string(),
            ));
        }
        return Ok(existing);
    }

    let result_inv = billing_adjustments_repo::add_fee_item_or_debit_note(
        &mut tx,
        invoice_id,
        &idempotency_key,
        &req,
    )
    .await?;

    if result_inv.id != invoice_id {
        let payload = OutboxPayloadEnvelope::v1(
            Some(ctx.request_id),
            json!({ "invoice_id": result_inv.id, "parent_invoice_id": invoice_id, "clinic_id": result_inv.clinic_id }),
        );
        enqueue_outbox(
            &mut tx,
            &NewOutboxEvent {
                clinic_id: Some(result_inv.clinic_id),
                topic: topics::BILLING_INVOICE_ISSUED.to_string(),
                payload: serde_json::to_value(payload)
                    .map_err(|e| DomainError::Internal(e.to_string()))?,
                idempotency_key: Some(format!("zatca:fee:{}", result_inv.id)),
            },
        )
        .await?;
    }

    emit_audit_log(
        &mut tx,
        ctx,
        "InvoiceIssued",
        "Info",
        "Invoice",
        Some(result_inv.id),
        Some(result_inv.patient_id),
        "Success",
        json!({ "item_type": req.item_type, "unit_price": req.unit_price }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(result_inv)
}

pub async fn send_invoice_payment_link(
    state: &AppState,
    ctx: &RequestContext,
    invoice_id: Uuid,
    req: SendPaymentLinkRequest,
) -> Result<SendPaymentLinkResponse, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Receptionist,
            ActorRole::BillingSpecialist,
            ActorRole::Admin,
        ],
    )?;
    req.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let meta = billing_ledger_repo::get_invoice_payment_link_meta(&mut tx, invoice_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Invoice not found".to_string()))?;

    if !matches!(
        meta.status,
        InvoiceStatus::Issued | InvoiceStatus::PartiallyPaid
    ) {
        let _ = tx.rollback().await;
        return Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Cannot send payment link for invoice in {} status",
                meta.status.as_pg_str()
            ),
            internal_detail: format!("invoice {invoice_id} status {:?}", meta.status),
        });
    }

    let recipient = match req.channel.as_str() {
        "Email" => meta.contact_email.clone().unwrap_or_default(),
        _ => meta.contact_phone.clone().unwrap_or_default(),
    };
    let checkout_url = format!(
        "{}/patient/billing/invoices?invoice={}",
        state.config.web_app_url, meta.id
    );
    let payload = OutboxPayloadEnvelope::v1(
        Some(ctx.request_id),
        json!({
            "event": "invoice_payment_link",
            "invoice_id": meta.id,
            "invoice_number": meta.invoice_number,
            "patient_id": meta.patient_id,
            "channel": req.channel,
            "recipient": recipient,
            "amount": meta.total_amount,
            "currency": meta.currency,
            "checkout_url": checkout_url,
            "category": "InvoiceReceipt",
        }),
    );
    let outbox_event_id = billing_ledger_repo::enqueue_outbox_with_id(
        &mut tx,
        Some(meta.clinic_id),
        topics::NOTIFICATION_DISPATCH,
        serde_json::to_value(payload).map_err(|e| DomainError::Internal(e.to_string()))?,
        Some(format!("paylink:{invoice_id}:{}", Uuid::now_v7())),
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "InvoiceIssued",
        "Info",
        "Invoice",
        Some(meta.id),
        Some(meta.patient_id),
        "Success",
        json!({ "action": "payment_link_queued", "channel": req.channel, "outbox_event_id": outbox_event_id }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(SendPaymentLinkResponse {
        queued: true,
        channel: req.channel,
        invoice_id,
        outbox_event_id,
    })
}

pub async fn void_unpaid_invoice(
    state: &AppState,
    ctx: &RequestContext,
    invoice_id: Uuid,
    req: VoidInvoiceRequest,
) -> Result<InvoiceView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    req.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let voided =
        billing_ledger_repo::void_unpaid_invoice(&mut tx, invoice_id, &req.void_reason).await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "InvoiceIssued",
        "Warning",
        "Invoice",
        Some(voided.id),
        Some(voided.patient_id),
        "Success",
        json!({ "action": "voided", "void_reason": req.void_reason.trim() }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(voided)
}
