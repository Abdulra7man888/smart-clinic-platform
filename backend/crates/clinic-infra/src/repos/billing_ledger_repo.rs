//! SQL Repository for Invoice Ledger Listing, PDF/Payment-Link Metadata, Voiding & Linked Notes.
//!
//! Complexity:
//! - Invoice listing hydrates child `invoice_items` in a single `ANY($1::uuid[])` query and
//!   buckets them in a `HashMap` -> `O(N + M)` time, `O(N + M)` space, zero N+1 queries.

use crate::db::map_sqlx_error;
use crate::repos::checkout_repo::get_invoice_by_id;
use clinic_domain::billing_insurance::ledger::{InvoiceStatus, ListInvoicesQuery};
use clinic_domain::scheduling::{
    models::{InvoiceItemView, InvoiceView},
    pricing::{compute_invoice_breakdown, VatPolicy},
};
use clinic_domain::shared::{
    error::DomainError,
    pagination::{clamp_cursor_limit, CursorPageMeta, HybridPageMeta},
};
use rust_decimal::Decimal;
use sqlx::{Postgres, Row, Transaction};
use std::collections::HashMap;
use std::str::FromStr;
use uuid::Uuid;

const INVOICE_COLS: &str = r#"
    id, clinic_id, branch_id, patient_id, appointment_id, credit_note_for_invoice_id,
    invoice_type::TEXT AS invoice_type, invoice_number, idempotency_key,
    status::TEXT AS status, TRIM(currency)::TEXT AS currency,
    subtotal_amount::FLOAT8 AS subtotal_amount, discount_amount::FLOAT8 AS discount_amount,
    taxable_amount::FLOAT8 AS taxable_amount, vat_rate_applied::FLOAT8 AS vat_rate_applied,
    vat_amount::FLOAT8 AS vat_amount, total_amount::FLOAT8 AS total_amount,
    insurance_covered_amount::FLOAT8 AS insurance_covered_amount,
    patient_responsibility_amount::FLOAT8 AS patient_responsibility_amount,
    amount_paid::FLOAT8 AS amount_paid, amount_refunded::FLOAT8 AS amount_refunded,
    zatca_invoice_uuid, zatca_qr_tlv_base64,
    zatca_clearance_status::TEXT AS zatca_clearance_status,
    issued_at, paid_at, voided_at, void_reason
"#;

pub struct InvoicePdfMeta {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub patient_id: Uuid,
    pub invoice_number: String,
    pub pdf_storage_key: String,
}

pub struct InvoicePaymentLinkMeta {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub patient_id: Uuid,
    pub invoice_number: String,
    pub status: InvoiceStatus,
    pub total_amount: f64,
    pub currency: String,
    pub contact_email: Option<String>,
    pub contact_phone: Option<String>,
}

/// Hybrid pagination (cursor feed or bounded offset table) + single `ANY($1::uuid[])` item batch.
pub async fn list_invoices(
    tx: &mut Transaction<'_, Postgres>,
    clinic_filter: Option<Uuid>,
    patient_filter: Option<Uuid>,
    query: &ListInvoicesQuery,
) -> Result<(Vec<InvoiceView>, HybridPageMeta), DomainError> {
    let use_offset = query.page.is_some() || query.per_page.is_some();

    let (rows, meta) = if use_offset {
        let page = query.page.unwrap_or(1).max(1);
        let per_page = query.per_page.unwrap_or(20).clamp(1, 100);
        let offset = (page - 1) * per_page;

        let total: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*) FROM invoices
            WHERE ($1::uuid IS NULL OR clinic_id = $1)
              AND ($2::uuid IS NULL OR patient_id = $2)
              AND ($3::text IS NULL OR status = $3::invoice_status)
              AND ($4::text IS NULL OR zatca_clearance_status = $4::zatca_status)
            "#,
        )
        .bind(clinic_filter)
        .bind(patient_filter)
        .bind(query.status.as_deref())
        .bind(query.zatca_status.as_deref())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

        let sql = format!(
            r#"
            SELECT {INVOICE_COLS} FROM invoices
            WHERE ($1::uuid IS NULL OR clinic_id = $1)
              AND ($2::uuid IS NULL OR patient_id = $2)
              AND ($3::text IS NULL OR status = $3::invoice_status)
              AND ($4::text IS NULL OR zatca_clearance_status = $4::zatca_status)
            ORDER BY id DESC
            LIMIT $5 OFFSET $6
            "#
        );
        let rows = sqlx::query(&sql)
            .bind(clinic_filter)
            .bind(patient_filter)
            .bind(query.status.as_deref())
            .bind(query.zatca_status.as_deref())
            .bind(per_page)
            .bind(offset)
            .fetch_all(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;

        (rows, HybridPageMeta::offset(page, per_page, total))
    } else {
        let limit = clamp_cursor_limit(query.limit.unwrap_or(20));
        let sql = format!(
            r#"
            SELECT {INVOICE_COLS} FROM invoices
            WHERE ($1::uuid IS NULL OR clinic_id = $1)
              AND ($2::uuid IS NULL OR patient_id = $2)
              AND ($3::text IS NULL OR status = $3::invoice_status)
              AND ($4::text IS NULL OR zatca_clearance_status = $4::zatca_status)
              AND ($5::uuid IS NULL OR id < $5)
            ORDER BY id DESC
            LIMIT $6
            "#
        );
        let rows = sqlx::query(&sql)
            .bind(clinic_filter)
            .bind(patient_filter)
            .bind(query.status.as_deref())
            .bind(query.zatca_status.as_deref())
            .bind(query.cursor)
            .bind(limit + 1)
            .fetch_all(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;

        let mut ids_and_rows: Vec<(Uuid, sqlx::postgres::PgRow)> = rows
            .into_iter()
            .map(|r| (r.get::<Uuid, _>("id"), r))
            .collect();
        let cmeta = CursorPageMeta::from_items(&mut ids_and_rows, limit, |(id, _)| *id);
        let rows = ids_and_rows.into_iter().map(|(_, r)| r).collect();
        let hmeta = HybridPageMeta {
            limit: Some(cmeta.limit),
            has_more: cmeta.has_more,
            next_cursor: cmeta.next_cursor,
            page: None,
            per_page: None,
            total_items: None,
            total_pages: None,
        };
        (rows, hmeta)
    };

    let invoice_ids: Vec<Uuid> = rows.iter().map(|r| r.get("id")).collect();
    let mut items_map = batch_load_invoice_items(tx, &invoice_ids).await?;
    let invoices = rows
        .into_iter()
        .map(|r| {
            let id: Uuid = r.get("id");
            let items = items_map.remove(&id).unwrap_or_default();
            row_to_invoice(r, items)
        })
        .collect();

    Ok((invoices, meta))
}

async fn batch_load_invoice_items(
    tx: &mut Transaction<'_, Postgres>,
    invoice_ids: &[Uuid],
) -> Result<HashMap<Uuid, Vec<InvoiceItemView>>, DomainError> {
    if invoice_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = sqlx::query(
        r#"
        SELECT invoice_id, id, service_pricing_id, item_type::TEXT AS item_type, cpt_code,
               description, description_ar, quantity::FLOAT8 AS quantity,
               unit_price::FLOAT8 AS unit_price, vat_rate::FLOAT8 AS vat_rate,
               vat_amount::FLOAT8 AS vat_amount, line_total::FLOAT8 AS line_total
        FROM invoice_items
        WHERE invoice_id = ANY($1::uuid[])
        ORDER BY created_at ASC
        "#,
    )
    .bind(invoice_ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let mut map: HashMap<Uuid, Vec<InvoiceItemView>> = HashMap::with_capacity(invoice_ids.len());
    for r in rows {
        let inv_id: Uuid = r.get("invoice_id");
        map.entry(inv_id).or_default().push(InvoiceItemView {
            id: r.get("id"),
            service_pricing_id: r.get("service_pricing_id"),
            item_type: r.get("item_type"),
            cpt_code: r.get("cpt_code"),
            description: r.get("description"),
            description_ar: r.get("description_ar"),
            quantity: r.get("quantity"),
            unit_price: r.get("unit_price"),
            vat_rate: r.get("vat_rate"),
            vat_amount: r.get("vat_amount"),
            line_total: r.get("line_total"),
        });
    }
    Ok(map)
}

pub async fn get_invoice_pdf_meta(
    tx: &mut Transaction<'_, Postgres>,
    invoice_id: Uuid,
) -> Result<Option<InvoicePdfMeta>, DomainError> {
    let row = sqlx::query(
        "SELECT id, clinic_id, patient_id, invoice_number, pdf_storage_key FROM invoices WHERE id = $1",
    )
    .bind(invoice_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(row.map(|r| {
        let clinic_id: Uuid = r.get("clinic_id");
        let invoice_number: String = r.get("invoice_number");
        let pdf_storage_key: String = r
            .get::<Option<String>, _>("pdf_storage_key")
            .unwrap_or_else(|| format!("clinics/{clinic_id}/invoices/{invoice_number}.pdf"));
        InvoicePdfMeta {
            id: r.get("id"),
            clinic_id,
            patient_id: r.get("patient_id"),
            invoice_number,
            pdf_storage_key,
        }
    }))
}

pub async fn get_invoice_payment_link_meta(
    tx: &mut Transaction<'_, Postgres>,
    invoice_id: Uuid,
) -> Result<Option<InvoicePaymentLinkMeta>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT i.id, i.clinic_id, i.patient_id, i.invoice_number, i.status::TEXT AS status,
               i.total_amount::FLOAT8 AS total_amount, TRIM(i.currency)::TEXT AS currency,
               COALESCE(u.email::TEXT, p.contact_email::TEXT) AS contact_email,
               COALESCE(u.phone, p.contact_phone) AS contact_phone
        FROM invoices i
        LEFT JOIN patients p ON p.id = i.patient_id
        LEFT JOIN users u ON u.id = p.user_id
        WHERE i.id = $1
        "#,
    )
    .bind(invoice_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    let Some(r) = row else {
        return Ok(None);
    };
    let st: String = r.get("status");
    Ok(Some(InvoicePaymentLinkMeta {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        patient_id: r.get("patient_id"),
        invoice_number: r.get("invoice_number"),
        status: InvoiceStatus::from_str(&st)?,
        total_amount: r.get("total_amount"),
        currency: r.get("currency"),
        contact_email: r.get("contact_email"),
        contact_phone: r.get("contact_phone"),
    }))
}

pub async fn enqueue_outbox_with_id(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Option<Uuid>,
    topic: &str,
    payload: serde_json::Value,
    idempotency_key: Option<String>,
) -> Result<Uuid, DomainError> {
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO outbox_events (id, clinic_id, topic, payload, idempotency_key)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT DO NOTHING
        "#,
    )
    .bind(id)
    .bind(clinic_id)
    .bind(topic)
    .bind(payload)
    .bind(idempotency_key)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(id)
}

/// Voids an unpaid `Draft`/`Issued` invoice using canonical lock order (`appointments -> invoices`).
pub async fn void_unpaid_invoice(
    tx: &mut Transaction<'_, Postgres>,
    invoice_id: Uuid,
    void_reason: &str,
) -> Result<InvoiceView, DomainError> {
    let appt_id: Option<Uuid> =
        sqlx::query_scalar("SELECT appointment_id FROM invoices WHERE id = $1")
            .bind(invoice_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(map_sqlx_error)?
            .ok_or_else(|| DomainError::NotFound("Invoice not found".to_string()))?;

    if let Some(aid) = appt_id {
        let _ = sqlx::query("SELECT id FROM appointments WHERE id = $1 FOR UPDATE")
            .bind(aid)
            .fetch_optional(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
    }

    let row = sqlx::query(
        "SELECT status::TEXT AS status, amount_paid FROM invoices WHERE id = $1 FOR UPDATE",
    )
    .bind(invoice_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Invoice not found".to_string()))?;

    let status = InvoiceStatus::from_str(&row.get::<String, _>("status"))?;
    let amount_paid: Decimal = row.get("amount_paid");
    if !status.can_void() || amount_paid > Decimal::ZERO {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Only unpaid Draft or Issued invoices can be voided; issue a refund/CreditNote for paid invoices".to_string(),
            internal_detail: format!("cannot void invoice {invoice_id} in {status:?} with amount_paid={amount_paid}"),
        });
    }

    sqlx::query(
        "UPDATE invoices SET status = 'Voided'::invoice_status, voided_at = now(), void_reason = $2 WHERE id = $1",
    )
    .bind(invoice_id)
    .bind(void_reason.trim())
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    get_invoice_by_id(tx, invoice_id)
        .await?
        .ok_or_else(|| DomainError::Internal("Failed to reload voided invoice".into()))
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn create_linked_note_invoice(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    branch_id: Option<Uuid>,
    patient_id: Uuid,
    appointment_id: Option<Uuid>,
    parent_invoice_id: Uuid,
    invoice_type: &str,
    item_type: &str,
    description: &str,
    unit_price: Decimal,
    vat_rate: Decimal,
    explicit_vat_amount: Option<Decimal>,
    currency: &str,
    idempotency_key: &str,
) -> Result<InvoiceView, DomainError> {
    let vat_policy = if vat_rate == Decimal::ZERO {
        VatPolicy::ExemptHealthcareCitizen
    } else {
        VatPolicy::Standard15
    };
    let (subtotal, vat_rate_applied, vat_amount, total_amount) = match explicit_vat_amount {
        Some(exact_vat) => {
            let sub = unit_price.max(Decimal::ZERO).round_dp(2);
            let v = exact_vat.max(Decimal::ZERO).round_dp(2);
            (sub, vat_policy.rate_percent(), v, (sub + v).round_dp(2))
        }
        None => {
            let b = compute_invoice_breakdown(unit_price, Decimal::ZERO, vat_policy);
            (
                b.subtotal_amount,
                b.vat_rate_applied,
                b.vat_amount,
                b.total_amount,
            )
        }
    };
    let note_id = Uuid::now_v7();
    let prefix = if invoice_type == "CreditNote" {
        "CN"
    } else {
        "DN"
    };
    let note_number = format!(
        "{prefix}-{}",
        note_id.simple().to_string()[20..].to_ascii_uppercase()
    );

    sqlx::query(
        r#"
        INSERT INTO invoices (
            id, clinic_id, branch_id, patient_id, appointment_id,
            credit_note_for_invoice_id, invoice_type, invoice_number, idempotency_key,
            status, currency, subtotal_amount, discount_amount, taxable_amount,
            vat_rate_applied, vat_amount, total_amount,
            insurance_covered_amount, patient_responsibility_amount
        )
        VALUES (
            $1, $2, $3, $4, $5, $6, $7::invoice_type, $8, $9,
            'Draft'::invoice_status, $10, $11, 0.00, $11, $12, $13, $14, 0.00, $14
        )
        "#,
    )
    .bind(note_id)
    .bind(clinic_id)
    .bind(branch_id)
    .bind(patient_id)
    .bind(appointment_id)
    .bind(parent_invoice_id)
    .bind(invoice_type)
    .bind(&note_number)
    .bind(idempotency_key)
    .bind(currency)
    .bind(subtotal)
    .bind(vat_rate_applied)
    .bind(vat_amount)
    .bind(total_amount)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    sqlx::query(
        r#"
        INSERT INTO invoice_items (
            clinic_id, invoice_id, item_type, description,
            quantity, unit_price, vat_rate, vat_amount, line_total
        )
        VALUES ($1, $2, $3::invoice_item_type, $4, 1.00, $5, $6, $7, $8)
        "#,
    )
    .bind(clinic_id)
    .bind(note_id)
    .bind(item_type)
    .bind(description)
    .bind(subtotal)
    .bind(vat_rate_applied)
    .bind(vat_amount)
    .bind(total_amount)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    sqlx::query(
        "UPDATE invoices SET status = 'Issued'::invoice_status, issued_at = now() WHERE id = $1",
    )
    .bind(note_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    get_invoice_by_id(tx, note_id)
        .await?
        .ok_or_else(|| DomainError::Internal("Failed to reload credit/debit note".into()))
}

fn row_to_invoice(r: sqlx::postgres::PgRow, items: Vec<InvoiceItemView>) -> InvoiceView {
    InvoiceView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        branch_id: r.get("branch_id"),
        patient_id: r.get("patient_id"),
        appointment_id: r.get("appointment_id"),
        credit_note_for_invoice_id: r.get("credit_note_for_invoice_id"),
        invoice_type: r.get("invoice_type"),
        invoice_number: r.get("invoice_number"),
        idempotency_key: r.get("idempotency_key"),
        status: r.get("status"),
        currency: r.get("currency"),
        subtotal_amount: r.get("subtotal_amount"),
        discount_amount: r.get("discount_amount"),
        taxable_amount: r.get("taxable_amount"),
        vat_rate_applied: r.get("vat_rate_applied"),
        vat_amount: r.get("vat_amount"),
        total_amount: r.get("total_amount"),
        insurance_covered_amount: r.get("insurance_covered_amount"),
        patient_responsibility_amount: r.get("patient_responsibility_amount"),
        amount_paid: r.get("amount_paid"),
        amount_refunded: r.get("amount_refunded"),
        zatca_invoice_uuid: r.get("zatca_invoice_uuid"),
        zatca_qr_tlv_base64: r.get("zatca_qr_tlv_base64"),
        zatca_clearance_status: r.get("zatca_clearance_status"),
        issued_at: r.get("issued_at"),
        paid_at: r.get("paid_at"),
        voided_at: r.get("voided_at"),
        void_reason: r.get("void_reason"),
        items,
    }
}
