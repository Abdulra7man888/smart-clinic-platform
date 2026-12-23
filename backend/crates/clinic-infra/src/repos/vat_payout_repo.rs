//! SQL Repository for ZATCA VAT Ledger Reporting & Hybrid Consultant Doctor Payouts
//! (`SCR-039`, `SCR-053`, `FR-6.5`).

use crate::db::map_sqlx_error;
use chrono::NaiveDate;
use clinic_domain::billing_insurance::reports_payouts::{
    compute_payout_split, DoctorActivitySummary, DoctorPayoutView, GenerateDoctorPayoutRequest,
    ListDoctorPayoutsQuery, PayoutStatus, VatLedgerReport,
};
use clinic_domain::shared::{error::DomainError, pagination::HybridPageMeta};
use rust_decimal::Decimal;
use sqlx::{Postgres, Row, Transaction};
use std::str::FromStr;
use uuid::Uuid;

const PAYOUT_COLS: &str = r#"
    id, clinic_id, doctor_id, payout_batch_number, period_start_date, period_end_date,
    completed_encounters_count, gross_consultation_revenue::FLOAT8 AS gross_consultation_revenue,
    commission_rate_percent::FLOAT8 AS commission_rate_percent,
    clinic_share_amount::FLOAT8 AS clinic_share_amount,
    doctor_net_payout::FLOAT8 AS doctor_net_payout,
    TRIM(currency)::TEXT AS currency, status::TEXT AS status,
    approved_at, transferred_at, bank_transfer_reference
"#;

pub struct PayoutStatementMeta {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub doctor_id: Uuid,
    pub payout_batch_number: String,
    pub statement_storage_key: String,
}

/// Resolves clinic `(default_timezone, default_currency)` for accurate local-date VAT & payout windows.
pub async fn resolve_clinic_tz_and_currency(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
) -> Result<(String, String), DomainError> {
    let row = sqlx::query(
        "SELECT default_timezone, TRIM(default_currency)::TEXT AS currency FROM clinics WHERE id = $1",
    )
    .bind(clinic_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Clinic not found".to_string()))?;
    Ok((row.get("default_timezone"), row.get("currency")))
}

/// Single-pass SQL aggregation for clinic ZATCA VAT ledger (`O(N)` index scan over period invoices).
pub async fn compute_vat_ledger(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    timezone: &str,
    currency: &str,
    period_start: NaiveDate,
    period_end: NaiveDate,
) -> Result<VatLedgerReport, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT
            COALESCE(SUM(
                CASE
                    WHEN vat_rate_applied = 0.00 OR (vat_rate_applied IS NULL AND vat_amount = 0) THEN taxable_amount
                    WHEN vat_rate_applied IS NULL AND vat_amount > 0 THEN GREATEST(taxable_amount - ROUND(vat_amount / 0.15, 2), 0.00)
                    ELSE 0.00
                END
            ) FILTER (
                WHERE invoice_type IN ('TaxInvoice'::invoice_type, 'SimplifiedTaxInvoice'::invoice_type, 'DebitNote'::invoice_type)
            ), 0.00)::FLOAT8 AS exempt_healthcare_total,
            COALESCE(SUM(
                CASE
                    WHEN vat_rate_applied = 15.00 THEN taxable_amount
                    WHEN vat_rate_applied IS NULL AND vat_amount > 0 THEN LEAST(taxable_amount, ROUND(vat_amount / 0.15, 2))
                    ELSE 0.00
                END
            ) FILTER (
                WHERE invoice_type IN ('TaxInvoice'::invoice_type, 'SimplifiedTaxInvoice'::invoice_type, 'DebitNote'::invoice_type)
            ), 0.00)::FLOAT8 AS taxable_15_subtotal,
            COALESCE(SUM(vat_amount) FILTER (
                WHERE invoice_type IN ('TaxInvoice'::invoice_type, 'SimplifiedTaxInvoice'::invoice_type, 'DebitNote'::invoice_type)
            ), 0.00)::FLOAT8 AS vat_15_collected,
            COALESCE(SUM(total_amount) FILTER (
                WHERE invoice_type = 'CreditNote'::invoice_type
            ), 0.00)::FLOAT8 AS credit_notes_total,
            COALESCE(SUM(vat_amount) FILTER (
                WHERE invoice_type = 'CreditNote'::invoice_type
            ), 0.00)::FLOAT8 AS credit_notes_vat,
            COUNT(*) FILTER (WHERE zatca_clearance_status IN ('Cleared'::zatca_status, 'Reported'::zatca_status)) AS zatca_cleared_count,
            COUNT(*) FILTER (WHERE zatca_clearance_status = 'Pending'::zatca_status) AS zatca_pending_count,
            COUNT(*) FILTER (WHERE zatca_clearance_status = 'Rejected'::zatca_status) AS zatca_rejected_count
        FROM invoices
        WHERE clinic_id = $1
          AND status NOT IN ('Draft'::invoice_status, 'Voided'::invoice_status)
          AND (COALESCE(issued_at, created_at) AT TIME ZONE $4)::DATE BETWEEN $2 AND $3
        "#,
    )
    .bind(clinic_id)
    .bind(period_start)
    .bind(period_end)
    .bind(timezone)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let vat_collected: f64 = row.get("vat_15_collected");
    let credit_vat: f64 = row.get("credit_notes_vat");
    let net_vat = ((vat_collected - credit_vat) * 100.0).round() / 100.0;

    Ok(VatLedgerReport {
        period_start,
        period_end,
        currency: currency.to_string(),
        exempt_healthcare_total: row.get("exempt_healthcare_total"),
        taxable_15_subtotal: row.get("taxable_15_subtotal"),
        vat_15_collected: vat_collected,
        credit_notes_total: row.get("credit_notes_total"),
        net_vat_payable: net_vat,
        zatca_cleared_count: row.get("zatca_cleared_count"),
        zatca_pending_count: row.get("zatca_pending_count"),
        zatca_rejected_count: row.get("zatca_rejected_count"),
    })
}

pub async fn list_clinic_payouts(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    query: &ListDoctorPayoutsQuery,
) -> Result<(Vec<DoctorPayoutView>, HybridPageMeta), DomainError> {
    let page = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(20).clamp(1, 100);
    let offset = (page - 1) * per_page;

    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM doctor_payouts WHERE clinic_id = $1 AND ($2::text IS NULL OR status = $2::payout_status)",
    )
    .bind(clinic_id)
    .bind(query.status.as_deref())
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let sql = format!(
        r#"
        SELECT {PAYOUT_COLS} FROM doctor_payouts
        WHERE clinic_id = $1 AND ($2::text IS NULL OR status = $2::payout_status)
        ORDER BY id DESC
        LIMIT $3 OFFSET $4
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(query.status.as_deref())
        .bind(per_page)
        .bind(offset)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok((
        rows.into_iter().map(row_to_payout).collect(),
        HybridPageMeta::offset(page, per_page, total),
    ))
}

/// Generates a consultant payout batch for `Commission`/`Hybrid` doctors; strictly blocks `Salaried`
/// doctors with `422 StateMachineViolation` (mirroring `trg_01_doctor_payouts_hybrid_guard`).
pub async fn generate_doctor_payout_batch(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    timezone: &str,
    currency: &str,
    req: &GenerateDoctorPayoutRequest,
) -> Result<DoctorPayoutView, DomainError> {
    // Idempotent check on unique (clinic_id, doctor_id, period_start_date, period_end_date)
    let existing_sql = format!(
        r#"
        SELECT {PAYOUT_COLS} FROM doctor_payouts
        WHERE clinic_id = $1 AND doctor_id = $2
          AND period_start_date = $3 AND period_end_date = $4
        "#
    );
    if let Some(ex) = sqlx::query(&existing_sql)
        .bind(clinic_id)
        .bind(req.doctor_id)
        .bind(req.period_start_date)
        .bind(req.period_end_date)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    {
        return Ok(row_to_payout(ex));
    }

    let doc = sqlx::query(
        r#"
        SELECT d.compensation_model::TEXT AS compensation_model, d.commission_rate_percent
        FROM doctors d
        WHERE d.id = $1
          AND (
              d.primary_clinic_id = $2
              OR EXISTS(SELECT 1 FROM clinic_doctors cd WHERE cd.doctor_id = d.id AND cd.clinic_id = $2)
          )
        "#,
    )
    .bind(req.doctor_id)
    .bind(clinic_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Doctor not found in active clinic".to_string()))?;

    let comp_model: String = doc.get("compensation_model");
    if comp_model == "Salaried" {
        return Err(DomainError::StateMachineViolation {
            public_detail:
                "Salaried staff doctors are excluded from commission payout batches (FR-6.5)"
                    .to_string(),
            internal_detail: format!("doctor {} has Salaried compensation_model", req.doctor_id),
        });
    }

    let commission_rate: Decimal = doc
        .get::<Option<Decimal>, _>("commission_rate_percent")
        .filter(|r| *r > Decimal::ZERO)
        .ok_or_else(|| DomainError::StateMachineViolation {
            public_detail: "Doctor commission_rate_percent is not configured".to_string(),
            internal_detail: format!("doctor {} missing positive commission rate", req.doctor_id),
        })?;

    let stats = sqlx::query(
        r#"
        SELECT
            COUNT(DISTINCT e.id)::INTEGER AS enc_cnt,
            COALESCE(SUM(
                CASE
                    WHEN i.total_amount > 0 THEN ROUND(i.taxable_amount * LEAST(i.amount_paid, i.total_amount) / i.total_amount, 2)
                    ELSE 0.00
                END
            ), 0.00) AS gross_rev
        FROM encounters e
        LEFT JOIN invoices i
          ON i.clinic_id = e.clinic_id
         AND (
             (e.appointment_id IS NOT NULL AND i.appointment_id = e.appointment_id)
             OR (e.async_consultation_id IS NOT NULL AND i.async_consultation_id = e.async_consultation_id)
         )
         AND i.invoice_type IN ('TaxInvoice'::invoice_type, 'SimplifiedTaxInvoice'::invoice_type)
         AND i.status IN ('Paid'::invoice_status, 'PartiallyPaid'::invoice_status)
        WHERE e.clinic_id = $1
          AND e.doctor_id = $2
          AND e.status = 'Finalized'::encounter_status
          AND (COALESCE(e.ended_at, e.started_at) AT TIME ZONE $5)::DATE BETWEEN $3 AND $4
        "#,
    )
    .bind(clinic_id)
    .bind(req.doctor_id)
    .bind(req.period_start_date)
    .bind(req.period_end_date)
    .bind(timezone)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let enc_count: i32 = stats.get("enc_cnt");
    let gross_rev: Decimal = stats.get("gross_rev");
    let (clinic_share, doctor_net) = compute_payout_split(gross_rev, commission_rate);

    let payout_id = Uuid::now_v7();
    let batch_number = format!(
        "PAY-{}",
        payout_id.simple().to_string()[20..].to_ascii_uppercase()
    );
    let stmt_key = format!("clinics/{clinic_id}/payouts/{batch_number}.pdf");

    let sql = format!(
        r#"
        INSERT INTO doctor_payouts (
            id, clinic_id, doctor_id, payout_batch_number,
            period_start_date, period_end_date, completed_encounters_count,
            gross_consultation_revenue, commission_rate_percent,
            clinic_share_amount, doctor_net_payout, currency, status, statement_pdf_storage_key
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, 'PendingApproval'::payout_status, $13)
        RETURNING {PAYOUT_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(payout_id)
        .bind(clinic_id)
        .bind(req.doctor_id)
        .bind(&batch_number)
        .bind(req.period_start_date)
        .bind(req.period_end_date)
        .bind(enc_count)
        .bind(gross_rev.round_dp(2))
        .bind(commission_rate.round_dp(2))
        .bind(clinic_share)
        .bind(doctor_net)
        .bind(currency)
        .bind(&stmt_key)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_payout(row))
}

pub async fn approve_payout(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    payout_id: Uuid,
    approved_by_staff_id: Option<Uuid>,
) -> Result<DoctorPayoutView, DomainError> {
    let cur: String = sqlx::query_scalar(
        "SELECT status::TEXT FROM doctor_payouts WHERE id = $1 AND clinic_id = $2 FOR UPDATE",
    )
    .bind(payout_id)
    .bind(clinic_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Doctor payout batch not found".to_string()))?;
    let status = PayoutStatus::from_str(&cur)?;
    if status == PayoutStatus::Approved {
        let sql = format!("SELECT {PAYOUT_COLS} FROM doctor_payouts WHERE id = $1");
        let row = sqlx::query(&sql)
            .bind(payout_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
        return Ok(row_to_payout(row));
    }
    if !status.can_approve() {
        return Err(DomainError::StateMachineViolation {
            public_detail: format!("Cannot approve payout batch in {cur} status"),
            internal_detail: format!("payout {payout_id} in {cur}"),
        });
    }

    let sql = format!(
        r#"
        UPDATE doctor_payouts
        SET status = 'Approved'::payout_status, approved_by_staff_id = $2, approved_at = now()
        WHERE id = $1
        RETURNING {PAYOUT_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(payout_id)
        .bind(approved_by_staff_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_payout(row))
}

pub async fn mark_payout_transferred(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    payout_id: Uuid,
    bank_transfer_reference: &str,
) -> Result<DoctorPayoutView, DomainError> {
    let cur: String = sqlx::query_scalar(
        "SELECT status::TEXT FROM doctor_payouts WHERE id = $1 AND clinic_id = $2 FOR UPDATE",
    )
    .bind(payout_id)
    .bind(clinic_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Doctor payout batch not found".to_string()))?;
    let status = PayoutStatus::from_str(&cur)?;
    if status == PayoutStatus::Transferred {
        let sql = format!("SELECT {PAYOUT_COLS} FROM doctor_payouts WHERE id = $1");
        let row = sqlx::query(&sql)
            .bind(payout_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
        return Ok(row_to_payout(row));
    }
    if !status.can_mark_transferred() {
        return Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Payout batch must be Approved before transfer (current: {cur})"
            ),
            internal_detail: format!("payout {payout_id} in {cur}"),
        });
    }

    let sql = format!(
        r#"
        UPDATE doctor_payouts
        SET status = 'Transferred'::payout_status, transferred_at = now(), bank_transfer_reference = $2
        WHERE id = $1
        RETURNING {PAYOUT_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(payout_id)
        .bind(bank_transfer_reference.trim())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_payout(row))
}

pub async fn get_payout_statement_meta(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    payout_id: Uuid,
) -> Result<Option<PayoutStatementMeta>, DomainError> {
    let row = sqlx::query(
        "SELECT id, clinic_id, doctor_id, payout_batch_number, statement_pdf_storage_key FROM doctor_payouts WHERE id = $1 AND clinic_id = $2",
    )
    .bind(payout_id)
    .bind(clinic_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(row.map(|r| {
        let clinic_id: Uuid = r.get("clinic_id");
        let batch_no: String = r.get("payout_batch_number");
        let key = r
            .get::<Option<String>, _>("statement_pdf_storage_key")
            .unwrap_or_else(|| format!("clinics/{clinic_id}/payouts/{batch_no}.pdf"));
        PayoutStatementMeta {
            id: r.get("id"),
            clinic_id,
            doctor_id: r.get("doctor_id"),
            payout_batch_number: batch_no,
            statement_storage_key: key,
        }
    }))
}

pub async fn get_doctor_comp_and_payouts(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    doctor_id: Uuid,
) -> Result<(String, Vec<DoctorPayoutView>), DomainError> {
    let comp_model: String =
        sqlx::query_scalar("SELECT compensation_model::TEXT FROM doctors WHERE id = $1")
            .bind(doctor_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(map_sqlx_error)?
            .ok_or_else(|| DomainError::NotFound("Doctor profile not found".to_string()))?;

    if comp_model == "Salaried" {
        return Ok((comp_model, Vec::new()));
    }

    let sql = format!(
        "SELECT {PAYOUT_COLS} FROM doctor_payouts WHERE clinic_id = $1 AND doctor_id = $2 ORDER BY period_start_date DESC"
    );
    let rows = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(doctor_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok((comp_model, rows.into_iter().map(row_to_payout).collect()))
}

pub async fn get_doctor_activity_summary(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    timezone: &str,
    doctor_id: Uuid,
    month_label: String,
    month_start: NaiveDate,
    next_month_start: NaiveDate,
) -> Result<DoctorActivitySummary, DomainError> {
    let doc = sqlx::query(
        "SELECT compensation_model::TEXT AS compensation_model, average_rating::FLOAT8 AS average_rating FROM doctors WHERE id = $1",
    )
    .bind(doctor_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Doctor profile not found".to_string()))?;

    let counts = sqlx::query(
        r#"
        SELECT
            COUNT(*) AS total_cnt,
            COUNT(*) FILTER (WHERE encounter_type IN ('LiveVideo'::encounter_type, 'AudioOnly'::encounter_type)) AS video_cnt,
            COUNT(*) FILTER (WHERE encounter_type = 'InPerson'::encounter_type) AS in_person_cnt,
            COUNT(*) FILTER (WHERE encounter_type = 'AsyncEVisit'::encounter_type) AS async_cnt
        FROM encounters
        WHERE clinic_id = $1
          AND doctor_id = $2
          AND status = 'Finalized'::encounter_status
          AND (COALESCE(ended_at, started_at) AT TIME ZONE $5)::DATE >= $3
          AND (COALESCE(ended_at, started_at) AT TIME ZONE $5)::DATE < $4
        "#,
    )
    .bind(clinic_id)
    .bind(doctor_id)
    .bind(month_start)
    .bind(next_month_start)
    .bind(timezone)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(DoctorActivitySummary {
        month: month_label,
        compensation_model: doc.get("compensation_model"),
        completed_encounters_count: counts.get("total_cnt"),
        video_count: counts.get("video_cnt"),
        in_person_count: counts.get("in_person_cnt"),
        async_count: counts.get("async_cnt"),
        average_rating: doc.get("average_rating"),
    })
}

fn row_to_payout(r: sqlx::postgres::PgRow) -> DoctorPayoutView {
    DoctorPayoutView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        doctor_id: r.get("doctor_id"),
        payout_batch_number: r.get("payout_batch_number"),
        period_start_date: r.get("period_start_date"),
        period_end_date: r.get("period_end_date"),
        completed_encounters_count: r.get("completed_encounters_count"),
        gross_consultation_revenue: r.get("gross_consultation_revenue"),
        commission_rate_percent: r.get("commission_rate_percent"),
        clinic_share_amount: r.get("clinic_share_amount"),
        doctor_net_payout: r.get("doctor_net_payout"),
        currency: r.get("currency"),
        status: r.get("status"),
        approved_at: r.get("approved_at"),
        transferred_at: r.get("transferred_at"),
        bank_transfer_reference: r.get("bank_transfer_reference"),
    }
}
