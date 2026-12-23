//! ZATCA Fatoora Wave 2 Clearance & Notification Dispatch Workers:
//! - `zatca_fatoora_clearance_worker` (`billing.invoice.issued`, `billing.credit_note.issued`)
//! - `handle_notification_dispatch` (`notification.dispatch` for payment links & operational alerts)

use chrono::{DateTime, Utc};
use clinic_domain::billing_insurance::ledger::encode_zatca_tlv_qr;
use clinic_infra::adapters::AdapterRegistry;
use serde_json::Value;
use sqlx::{PgPool, Row};
use tracing::{info, warn};
use uuid::Uuid;

/// Outbox handler for `billing.invoice.issued` and `billing.credit_note.issued`.
pub(super) async fn handle_zatca_invoice_clearance(
    pool: &PgPool,
    adapters: &AdapterRegistry,
    event_id: Uuid,
    data: &Value,
) -> Result<(), String> {
    let Some(invoice_id) = data
        .get("invoice_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
    else {
        return Ok(());
    };

    let row = sqlx::query(
        r#"
        SELECT i.id, i.clinic_id, i.invoice_number, i.invoice_type::TEXT AS invoice_type,
               i.zatca_clearance_status::TEXT AS zatca_status,
               i.total_amount::FLOAT8 AS total_amount, i.vat_amount::FLOAT8 AS vat_amount,
               COALESCE(i.issued_at, i.created_at) AS issued_at,
               i.pdf_storage_key, c.name AS clinic_name,
               COALESCE(c.tax_registration_number, '300000000000003') AS vat_number
        FROM invoices i
        JOIN clinics c ON c.id = i.clinic_id
        WHERE i.id = $1
        "#,
    )
    .bind(invoice_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("zatca invoice lookup failed: {e}"))?;

    let Some(r) = row else {
        return Ok(());
    };
    let zatca_status: String = r.get("zatca_status");
    if matches!(zatca_status.as_str(), "Cleared" | "Reported") {
        return Ok(());
    }

    let clinic_id: Uuid = r.get("clinic_id");
    let invoice_number: String = r.get("invoice_number");
    let invoice_type: String = r.get("invoice_type");
    let total_amount: f64 = r.get("total_amount");
    let vat_amount: f64 = r.get("vat_amount");
    let issued_at: DateTime<Utc> = r.get("issued_at");
    let clinic_name: String = r.get("clinic_name");
    let vat_number: String = r.get("vat_number");
    let existing_pdf: Option<String> = r.get("pdf_storage_key");

    let qr_tlv = encode_zatca_tlv_qr(
        &clinic_name,
        &vat_number,
        &issued_at.to_rfc3339(),
        &format!("{total_amount:.2}"),
        &format!("{vat_amount:.2}"),
    );
    let xml_canonical = format!(
        "<Invoice><ID>{invoice_number}</ID><Type>{invoice_type}</Type><VAT>{vat_number}</VAT><Total>{total_amount:.2}</Total><Tax>{vat_amount:.2}</Tax></Invoice>"
    );
    let xml_hash = adapters
        .cipher
        .blind_index_hmac(&xml_canonical)
        .map_err(|e| format!("zatca hash error: {e}"))?;

    let clearance_ref = adapters
        .zatca
        .report_or_clear(invoice_id, &invoice_type)
        .await
        .map_err(|e| format!("zatca adapter failed: {e}"))?;

    let target_status = if invoice_type == "SimplifiedTaxInvoice" {
        "Reported"
    } else {
        "Cleared"
    };
    let pdf_key = existing_pdf
        .unwrap_or_else(|| format!("clinics/{clinic_id}/invoices/{invoice_number}.pdf"));

    sqlx::query(
        r#"
        UPDATE invoices
        SET zatca_invoice_hash = $2,
            zatca_qr_tlv_base64 = $3,
            zatca_clearance_status = $4::zatca_status,
            zatca_reported_at = now(),
            pdf_storage_key = COALESCE(pdf_storage_key, $5)
        WHERE id = $1
        "#,
    )
    .bind(invoice_id)
    .bind(&xml_hash)
    .bind(&qr_tlv)
    .bind(target_status)
    .bind(&pdf_key)
    .execute(pool)
    .await
    .map_err(|e| format!("zatca invoice update failed: {e}"))?;

    info!(%event_id, %invoice_id, %target_status, %clearance_ref, "ZATCA Fatoora clearance completed");
    Ok(())
}

/// Outbox handler for `notification.dispatch` (payment links & operational notifications).
pub(super) async fn handle_notification_dispatch(
    pool: &PgPool,
    adapters: &AdapterRegistry,
    event_id: Uuid,
    data: &Value,
) -> Result<(), String> {
    let channel = extract_str(data, "channel").unwrap_or_else(|| "Email".to_string());
    let mut recipient = extract_str(data, "recipient").unwrap_or_default();
    if recipient.is_empty() {
        if let Some(pid) = extract_str(data, "patient_id").and_then(|s| Uuid::parse_str(&s).ok()) {
            let col = if channel.eq_ignore_ascii_case("Email") {
                "COALESCE(u.email::TEXT, p.contact_email::TEXT)"
            } else {
                "COALESCE(u.phone, p.contact_phone)"
            };
            let sql = format!(
                "SELECT {col} FROM patients p LEFT JOIN users u ON u.id = p.user_id WHERE p.id = $1"
            );
            if let Ok(Some(Some(addr))) = sqlx::query_scalar::<_, Option<String>>(&sql)
                .bind(pid)
                .fetch_optional(pool)
                .await
            {
                recipient = addr;
            }
        }
    }
    if recipient.is_empty() {
        info!(%event_id, %channel, "notification dispatch skipped (no direct recipient address)");
        return Ok(());
    }
    let event_name = extract_str(data, "event").unwrap_or_else(|| "notification".to_string());
    let (title, body) = if event_name == "invoice_payment_link" {
        let inv_no = extract_str(data, "invoice_number").unwrap_or_default();
        let url = extract_str(data, "checkout_url").unwrap_or_default();
        let amount = data.get("amount").and_then(Value::as_f64).unwrap_or(0.0);
        let currency = extract_str(data, "currency").unwrap_or_else(|| "SAR".to_string());
        (
            format!("Payment Link for Invoice {inv_no}"),
            format!("Please complete your payment of {amount:.2} {currency} at: {url}"),
        )
    } else {
        (
            "Smart Clinic Notification".to_string(),
            format!("You have a new update ({event_name})."),
        )
    };
    if let Err(err) = adapters
        .notifications
        .dispatch(&channel, &recipient, &title, &body)
        .await
    {
        warn!(%event_id, error = %err, "notification adapter dispatch error");
        return Err(err.to_string());
    }
    Ok(())
}

fn extract_str(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}
