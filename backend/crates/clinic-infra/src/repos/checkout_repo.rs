//! Checkout Pricing Lookup, Promo Validation & Atomic Appointment+Invoice Creation Repo.
//! Delegates VAT/promo business math to `clinic_domain::scheduling::pricing` (strict SRP/DIP).

use crate::db::map_sqlx_error;
use crate::repos::appointment_repo::{get_appointment_raw, row_to_appointment, APPOINTMENT_COLS};
use crate::repos::payment_repo::f64_to_decimal_2dp;
use chrono::{DateTime, Duration, Utc};
use clinic_domain::scheduling::{
    fsm::{BookingChannel, VisitType},
    models::{AppointmentView, InvoiceItemView, InvoiceView, ValidatePromoCodeResponse},
    pricing::{compute_invoice_breakdown, PromoDiscountStrategy, VatPolicy},
};
use clinic_domain::shared::error::DomainError;
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

pub const PAYMENT_HOLD_MINUTES: i64 = 15;
const DEFAULT_CONSULTATION_FEE_SAR: i64 = 250;

const INVOICE_COLS: &str = r#"
    id, clinic_id, branch_id, patient_id, appointment_id, credit_note_for_invoice_id,
    invoice_type::TEXT AS invoice_type, invoice_number, idempotency_key,
    status::TEXT AS status, currency::TEXT AS currency,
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

#[derive(Debug, Clone)]
pub struct ResolvedPricing {
    pub service_pricing_id: Option<Uuid>,
    pub unit_price: Decimal,
    pub currency: String,
    pub description: String,
    pub description_ar: Option<String>,
    pub cpt_code: Option<String>,
}

pub struct CreateBookingParams {
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    pub department_id: Option<Uuid>,
    pub patient_id: Uuid,
    pub doctor_id: Uuid,
    pub room_id: Option<Uuid>,
    pub parent_appointment_id: Option<Uuid>,
    pub booked_by_user_id: Uuid,
    pub visit_type: VisitType,
    pub booking_channel: BookingChannel,
    pub scheduled_start_at: DateTime<Utc>,
    pub scheduled_end_at: DateTime<Utc>,
    pub buffer_end_at: DateTime<Utc>,
    pub patient_notes: Option<String>,
    pub idempotency_key: String,
    pub pricing: ResolvedPricing,
    pub is_vat_exempt: bool,
    pub promo_code_id: Option<Uuid>,
    pub discount_amount: Decimal,
}

pub async fn resolve_consultation_pricing(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    branch_id: Uuid,
    department_id: Option<Uuid>,
    doctor_id: Uuid,
    visit_type: VisitType,
    fallback_currency: &str,
) -> Result<ResolvedPricing, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT id, unit_price, currency::TEXT AS currency,
               service_name, service_name_ar, service_code
        FROM service_pricings
        WHERE clinic_id = $1 AND is_active = TRUE AND deleted_at IS NULL
          AND effective_from <= CURRENT_DATE
          AND (effective_until IS NULL OR effective_until >= CURRENT_DATE)
          AND (branch_id IS NULL OR branch_id = $2)
          AND (department_id IS NULL OR department_id = $3)
          AND (doctor_id IS NULL OR doctor_id = $4)
          AND (visit_type IS NULL OR visit_type = $5::visit_type)
        ORDER BY (doctor_id IS NOT NULL) DESC, (department_id IS NOT NULL) DESC,
                 (branch_id IS NOT NULL) DESC, (visit_type IS NOT NULL) DESC, created_at DESC
        LIMIT 1
        "#,
    )
    .bind(clinic_id)
    .bind(branch_id)
    .bind(department_id)
    .bind(doctor_id)
    .bind(visit_type.as_pg_str())
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    if let Some(r) = row {
        return Ok(ResolvedPricing {
            service_pricing_id: Some(r.get("id")),
            unit_price: r.get::<Decimal, _>("unit_price").round_dp(2),
            currency: r.get("currency"),
            description: r.get("service_name"),
            description_ar: r.get("service_name_ar"),
            cpt_code: Some(r.get("service_code")),
        });
    }

    Ok(ResolvedPricing {
        service_pricing_id: None,
        unit_price: Decimal::new(DEFAULT_CONSULTATION_FEE_SAR * 100, 2),
        currency: fallback_currency.to_string(),
        description: format!("Medical Consultation ({})", visit_type.as_pg_str()),
        description_ar: Some("استشارة طبية".to_string()),
        cpt_code: Some("99213".to_string()),
    })
}

pub async fn get_patient_vat_exempt(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
) -> Result<bool, DomainError> {
    sqlx::query_scalar::<_, bool>("SELECT is_vat_exempt_citizen FROM patients WHERE id = $1")
        .bind(patient_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
        .ok_or_else(|| DomainError::NotFound("Patient profile not found".to_string()))
}

pub async fn get_appointment_paid_amount(
    tx: &mut Transaction<'_, Postgres>,
    appointment_id: Uuid,
) -> Result<f64, DomainError> {
    let amt = sqlx::query_scalar::<_, Option<f64>>(
        r#"
        SELECT amount_paid::FLOAT8 FROM invoices
        WHERE appointment_id = $1
          AND invoice_type IN ('TaxInvoice'::invoice_type, 'SimplifiedTaxInvoice'::invoice_type)
          AND status <> 'Voided'::invoice_status
        ORDER BY created_at DESC LIMIT 1
        "#,
    )
    .bind(appointment_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .flatten()
    .unwrap_or(0.0);
    Ok(amt)
}

/// Validates promo code and delegates discount calculation to `PromoDiscountStrategy`.
pub async fn lookup_promo_code(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    code: &str,
    subtotal_amount: f64,
) -> Result<ValidatePromoCodeResponse, DomainError> {
    let invalid = |reason: &str| ValidatePromoCodeResponse {
        valid: false,
        promo_code_id: None,
        discount_type: None,
        discount_amount: 0.0,
        reason: Some(reason.to_string()),
    };

    let trimmed = code.trim();
    if trimmed.is_empty() || subtotal_amount < 0.0 {
        return Ok(invalid("Promo code is empty or subtotal is invalid"));
    }

    let Some(r) = sqlx::query(
        r#"
        SELECT id, discount_type::TEXT AS discount_type, discount_value,
               max_uses, current_uses, valid_from, valid_until, is_active
        FROM promo_codes
        WHERE clinic_id = $1 AND code = $2 AND deleted_at IS NULL
        "#,
    )
    .bind(clinic_id)
    .bind(trimmed)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    else {
        return Ok(invalid("Promo code not found"));
    };

    let now = Utc::now();
    let is_active: bool = r.get("is_active");
    let valid_from: DateTime<Utc> = r.get("valid_from");
    let valid_until: Option<DateTime<Utc>> = r.get("valid_until");
    if !is_active || now < valid_from || valid_until.is_some_and(|u| now > u) {
        return Ok(invalid("Promo code is inactive or expired"));
    }
    if let Some(max_u) = r.get::<Option<i32>, _>("max_uses") {
        if r.get::<i32, _>("current_uses") >= max_u {
            return Ok(invalid("Promo code redemption limit reached"));
        }
    }

    let discount_type: String = r.get("discount_type");
    let discount_value: Decimal = r.get("discount_value");
    let subtotal_dec = f64_to_decimal_2dp(subtotal_amount)?;
    let Some(strategy) = PromoDiscountStrategy::from_type_and_value(&discount_type, discount_value)
    else {
        return Ok(invalid("Unsupported promo discount type"));
    };
    let discount_dec = strategy.compute_discount(subtotal_dec);

    Ok(ValidatePromoCodeResponse {
        valid: true,
        promo_code_id: Some(r.get("id")),
        discount_type: Some(discount_type),
        discount_amount: discount_dec.to_f64().unwrap_or(0.0),
        reason: None,
    })
}

pub async fn find_checkout_by_idempotency_key(
    tx: &mut Transaction<'_, Postgres>,
    idempotency_key: &str,
) -> Result<Option<(AppointmentView, InvoiceView)>, DomainError> {
    let inv_sql = format!("SELECT {INVOICE_COLS} FROM invoices WHERE idempotency_key = $1");
    let Some(inv_row) = sqlx::query(&inv_sql)
        .bind(idempotency_key)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    else {
        return Ok(None);
    };
    let invoice_id: Uuid = inv_row.get("id");
    let appointment_id: Option<Uuid> = inv_row.get("appointment_id");
    let items = list_invoice_items(tx, invoice_id).await?;
    let invoice = row_to_invoice(inv_row, items);

    let Some(appt_id) = appointment_id else {
        return Err(DomainError::IdempotencyConflict(
            "Idempotency-Key was already used for a non-appointment invoice".to_string(),
        ));
    };
    let appt = get_appointment_raw(tx, appt_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Linked appointment not found".to_string()))?;
    Ok(Some((appt, invoice)))
}

/// Atomically locks a GiST slot (`PendingPayment`) and creates a `Draft -> Issued` invoice
/// using `clinic_domain::scheduling::pricing::compute_invoice_breakdown`.
pub async fn create_appointment_and_invoice(
    tx: &mut Transaction<'_, Postgres>,
    params: &CreateBookingParams,
) -> Result<(AppointmentView, InvoiceView), DomainError> {
    let appt_id = Uuid::now_v7();
    let appt_number = format!(
        "APT-{}",
        appt_id.simple().to_string()[..10].to_ascii_uppercase()
    );
    let hold_expires_at = Utc::now() + Duration::minutes(PAYMENT_HOLD_MINUTES);

    let appt_sql = format!(
        r#"
        INSERT INTO appointments (
            id, clinic_id, branch_id, department_id, patient_id, doctor_id,
            room_id, parent_appointment_id, booked_by_user_id, appointment_number,
            visit_type, status, scheduled_start_at, scheduled_end_at, buffer_end_at,
            occupied_range, payment_hold_expires_at, booking_channel, patient_notes
        )
        VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10,
            $11::visit_type, 'PendingPayment'::appointment_status,
            $12, $13, $14, tstzrange($12, $14, '[)'), $15, $16::booking_channel, $17
        )
        RETURNING {APPOINTMENT_COLS}
        "#
    );

    let appt_row = sqlx::query(&appt_sql)
        .bind(appt_id)
        .bind(params.clinic_id)
        .bind(params.branch_id)
        .bind(params.department_id)
        .bind(params.patient_id)
        .bind(params.doctor_id)
        .bind(params.room_id)
        .bind(params.parent_appointment_id)
        .bind(params.booked_by_user_id)
        .bind(&appt_number)
        .bind(params.visit_type.as_pg_str())
        .bind(params.scheduled_start_at)
        .bind(params.scheduled_end_at)
        .bind(params.buffer_end_at)
        .bind(hold_expires_at)
        .bind(params.booking_channel.as_pg_str())
        .bind(params.patient_notes.as_deref())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    let appointment = row_to_appointment(appt_row)?;

    let breakdown = compute_invoice_breakdown(
        params.pricing.unit_price,
        params.discount_amount,
        VatPolicy::for_patient(params.is_vat_exempt),
    );
    let inv_id = Uuid::now_v7();
    let inv_number = format!(
        "INV-{}",
        inv_id.simple().to_string()[..10].to_ascii_uppercase()
    );

    // Draft -> insert items -> Issued (satisfies rls_insert_invoice_items & trg_01_invoice_items_lock)
    sqlx::query(
        r#"
        INSERT INTO invoices (
            id, clinic_id, branch_id, patient_id, appointment_id, promo_code_id,
            invoice_type, invoice_number, idempotency_key, status, currency,
            subtotal_amount, discount_amount, taxable_amount, vat_rate_applied,
            vat_amount, total_amount, insurance_covered_amount, patient_responsibility_amount
        )
        VALUES (
            $1, $2, $3, $4, $5, $6,
            'SimplifiedTaxInvoice'::invoice_type, $7, $8, 'Draft'::invoice_status, $9,
            $10, $11, $12, $13, $14, $15, 0.00, $15
        )
        "#,
    )
    .bind(inv_id)
    .bind(params.clinic_id)
    .bind(params.branch_id)
    .bind(params.patient_id)
    .bind(appt_id)
    .bind(params.promo_code_id)
    .bind(&inv_number)
    .bind(&params.idempotency_key)
    .bind(&params.pricing.currency)
    .bind(breakdown.subtotal_amount)
    .bind(breakdown.discount_amount)
    .bind(breakdown.taxable_amount)
    .bind(breakdown.vat_rate_applied)
    .bind(breakdown.vat_amount)
    .bind(breakdown.total_amount)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    sqlx::query(
        r#"
        INSERT INTO invoice_items (
            clinic_id, invoice_id, service_pricing_id, item_type, cpt_code,
            description, description_ar, quantity, unit_price, vat_rate, vat_amount, line_total
        )
        VALUES ($1, $2, $3, 'ConsultationFee'::invoice_item_type, $4, $5, $6, 1.00, $7, $8, $9, $10)
        "#,
    )
    .bind(params.clinic_id)
    .bind(inv_id)
    .bind(params.pricing.service_pricing_id)
    .bind(params.pricing.cpt_code.as_deref())
    .bind(&params.pricing.description)
    .bind(params.pricing.description_ar.as_deref())
    .bind(breakdown.subtotal_amount)
    .bind(breakdown.vat_rate_applied)
    .bind(breakdown.consultation_line_vat)
    .bind(breakdown.consultation_line_total)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    if breakdown.discount_amount > Decimal::ZERO {
        sqlx::query(
            r#"
            INSERT INTO invoice_items (
                clinic_id, invoice_id, item_type, description, description_ar,
                quantity, unit_price, vat_rate, vat_amount, line_total
            )
            VALUES ($1, $2, 'Discount'::invoice_item_type, 'Promotional Discount', 'خصم ترويجي',
                    1.00, $3, $4, $5, $6)
            "#,
        )
        .bind(params.clinic_id)
        .bind(inv_id)
        .bind(-breakdown.discount_amount)
        .bind(breakdown.vat_rate_applied)
        .bind(breakdown.discount_line_vat)
        .bind(breakdown.discount_line_total)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    }

    let inv_update_sql = format!(
        "UPDATE invoices SET status = 'Issued'::invoice_status, issued_at = now() WHERE id = $1 RETURNING {INVOICE_COLS}"
    );
    let inv_row = sqlx::query(&inv_update_sql)
        .bind(inv_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    let items = list_invoice_items(tx, inv_id).await?;
    Ok((appointment, row_to_invoice(inv_row, items)))
}

pub async fn get_invoice_by_id(
    tx: &mut Transaction<'_, Postgres>,
    invoice_id: Uuid,
) -> Result<Option<InvoiceView>, DomainError> {
    let sql = format!("SELECT {INVOICE_COLS} FROM invoices WHERE id = $1");
    let Some(row) = sqlx::query(&sql)
        .bind(invoice_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    else {
        return Ok(None);
    };
    let items = list_invoice_items(tx, invoice_id).await?;
    Ok(Some(row_to_invoice(row, items)))
}

async fn list_invoice_items(
    tx: &mut Transaction<'_, Postgres>,
    invoice_id: Uuid,
) -> Result<Vec<InvoiceItemView>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT id, service_pricing_id, item_type::TEXT AS item_type, cpt_code,
               description, description_ar, quantity::FLOAT8 AS quantity,
               unit_price::FLOAT8 AS unit_price, vat_rate::FLOAT8 AS vat_rate,
               vat_amount::FLOAT8 AS vat_amount, line_total::FLOAT8 AS line_total
        FROM invoice_items WHERE invoice_id = $1 ORDER BY created_at ASC
        "#,
    )
    .bind(invoice_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(rows
        .into_iter()
        .map(|r| InvoiceItemView {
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
        })
        .collect())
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
