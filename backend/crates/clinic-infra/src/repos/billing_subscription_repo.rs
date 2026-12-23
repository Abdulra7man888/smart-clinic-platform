//! SQL Repository for Subscription Plans & Patient Subscription Enrollments (`SCR-025`, `054`).

use crate::db::map_sqlx_error;
use crate::repos::checkout_repo::get_invoice_by_id;
use crate::repos::payment_repo::f64_to_decimal_2dp;
use chrono::{Duration, Utc};
use clinic_domain::billing_insurance::catalog::{
    PatientSubscriptionView, SubscriptionPlanInput, SubscriptionPlanView,
};
use clinic_domain::scheduling::{
    models::InvoiceView,
    pricing::{compute_invoice_breakdown, VatPolicy},
};
use clinic_domain::shared::error::DomainError;
use rust_decimal::Decimal;
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

const PLAN_COLS: &str = r#"
    id, clinic_id, code, name, name_ar, description,
    plan_type::TEXT AS plan_type, price::FLOAT8 AS price, TRIM(currency)::TEXT AS currency,
    billing_interval_days, included_visits_count,
    ARRAY(SELECT vt::TEXT FROM unnest(included_visit_types) AS vt) AS included_visit_types,
    vat_rate::FLOAT8 AS vat_rate, is_active
"#;

const PATIENT_SUB_COLS: &str = r#"
    id, clinic_id, patient_id, subscription_plan_id,
    status::TEXT AS status, remaining_visits,
    current_period_start, current_period_end, auto_renew
"#;

pub async fn list_clinic_subscription_plans(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
) -> Result<Vec<SubscriptionPlanView>, DomainError> {
    let sql = format!(
        "SELECT {PLAN_COLS} FROM subscription_plans WHERE clinic_id = $1 ORDER BY created_at DESC"
    );
    let rows = sqlx::query(&sql)
        .bind(clinic_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(rows.into_iter().map(row_to_plan).collect())
}

pub async fn list_public_subscription_plans(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Option<Uuid>,
) -> Result<Vec<SubscriptionPlanView>, DomainError> {
    let sql = format!(
        r#"
        SELECT {PLAN_COLS} FROM subscription_plans
        WHERE is_active = TRUE AND ($1::uuid IS NULL OR clinic_id = $1)
        ORDER BY price ASC, created_at DESC
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(clinic_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(rows.into_iter().map(row_to_plan).collect())
}

pub async fn create_subscription_plan(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    currency: &str,
    input: &SubscriptionPlanInput,
) -> Result<SubscriptionPlanView, DomainError> {
    let price = f64_to_decimal_2dp(input.price)?;
    let vat_rate = f64_to_decimal_2dp(input.vat_rate)?;
    let visit_types = input
        .included_visit_types
        .clone()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| vec!["Video".to_string(), "AudioOnly".to_string()]);
    let sql = format!(
        r#"
        INSERT INTO subscription_plans (
            clinic_id, code, name, name_ar, description, plan_type, price,
            currency, billing_interval_days, included_visits_count,
            included_visit_types, vat_rate
        )
        VALUES ($1, $2, $3, $4, $5, $6::subscription_plan_type, $7, $8, $9, $10, $11::TEXT[]::visit_type[], $12)
        RETURNING {PLAN_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(input.code.trim())
        .bind(input.name.trim())
        .bind(input.name_ar.as_deref().map(str::trim))
        .bind(input.description.as_deref().map(str::trim))
        .bind(&input.plan_type)
        .bind(price)
        .bind(currency)
        .bind(input.billing_interval_days)
        .bind(input.included_visits_count)
        .bind(&visit_types)
        .bind(vat_rate)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_plan(row))
}

pub async fn update_subscription_plan(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    id: Uuid,
    input: &SubscriptionPlanInput,
) -> Result<Option<SubscriptionPlanView>, DomainError> {
    let price = f64_to_decimal_2dp(input.price)?;
    let vat_rate = f64_to_decimal_2dp(input.vat_rate)?;
    let visit_types = input
        .included_visit_types
        .clone()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| vec!["Video".to_string(), "AudioOnly".to_string()]);
    let sql = format!(
        r#"
        UPDATE subscription_plans
        SET code = $3, name = $4, name_ar = $5, description = $6,
            plan_type = $7::subscription_plan_type, price = $8,
            billing_interval_days = $9, included_visits_count = $10,
            included_visit_types = $11::TEXT[]::visit_type[], vat_rate = $12
        WHERE id = $1 AND clinic_id = $2
        RETURNING {PLAN_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(id)
        .bind(clinic_id)
        .bind(input.code.trim())
        .bind(input.name.trim())
        .bind(input.name_ar.as_deref().map(str::trim))
        .bind(input.description.as_deref().map(str::trim))
        .bind(&input.plan_type)
        .bind(price)
        .bind(input.billing_interval_days)
        .bind(input.included_visits_count)
        .bind(&visit_types)
        .bind(vat_rate)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row.map(row_to_plan))
}

pub async fn list_patient_subscriptions(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
) -> Result<Vec<PatientSubscriptionView>, DomainError> {
    let sql = format!(
        "SELECT {PATIENT_SUB_COLS} FROM patient_subscriptions WHERE patient_id = $1 ORDER BY created_at DESC"
    );
    let rows = sqlx::query(&sql)
        .bind(patient_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(rows.into_iter().map(row_to_patient_sub).collect())
}

pub async fn find_subscription_enrollment_by_idempotency(
    tx: &mut Transaction<'_, Postgres>,
    idempotency_key: &str,
) -> Result<Option<(PatientSubscriptionView, InvoiceView)>, DomainError> {
    let inv_row =
        sqlx::query("SELECT id, patient_subscription_id FROM invoices WHERE idempotency_key = $1")
            .bind(idempotency_key)
            .fetch_optional(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
    let Some(r) = inv_row else {
        return Ok(None);
    };
    let invoice_id: Uuid = r.get("id");
    let Some(sub_id) = r.get::<Option<Uuid>, _>("patient_subscription_id") else {
        return Err(DomainError::IdempotencyConflict(
            "Idempotency-Key was already used for a non-subscription invoice".to_string(),
        ));
    };
    let sub_sql = format!("SELECT {PATIENT_SUB_COLS} FROM patient_subscriptions WHERE id = $1");
    let sub_row = sqlx::query(&sub_sql)
        .bind(sub_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    let invoice = get_invoice_by_id(tx, invoice_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Subscription invoice not found".to_string()))?;
    Ok(Some((row_to_patient_sub(sub_row), invoice)))
}

pub async fn enroll_patient_subscription_with_invoice(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    subscription_plan_id: Uuid,
    expected_clinic_id: Option<Uuid>,
    auto_renew: bool,
    is_vat_exempt: bool,
    idempotency_key: &str,
) -> Result<(PatientSubscriptionView, InvoiceView), DomainError> {
    let plan_row = sqlx::query(
        r#"
        SELECT id, clinic_id, name, name_ar, price, TRIM(currency)::TEXT AS currency,
               billing_interval_days, included_visits_count, vat_rate, is_active
        FROM subscription_plans WHERE id = $1
        "#,
    )
    .bind(subscription_plan_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Subscription plan not found".to_string()))?;

    let clinic_id: Uuid = plan_row.get("clinic_id");
    if expected_clinic_id.is_some_and(|cid| cid != clinic_id) {
        return Err(DomainError::RebacForbidden {
            detail: "Subscription plan does not belong to your active clinic".to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }

    if !plan_row.get::<bool, _>("is_active") {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Selected subscription plan is no longer active".to_string(),
            internal_detail: format!("subscription_plan {subscription_plan_id} inactive"),
        });
    }

    let plan_name: String = plan_row.get("name");
    let plan_name_ar: Option<String> = plan_row.get("name_ar");
    let price: Decimal = plan_row.get("price");
    let currency: String = plan_row.get("currency");
    let interval_days: i32 = plan_row
        .get::<Option<i32>, _>("billing_interval_days")
        .unwrap_or(30);
    let included_visits: Option<i32> = plan_row.get("included_visits_count");
    let plan_vat_rate: Decimal = plan_row.get("vat_rate");

    let period_start = Utc::now();
    let period_end = period_start + Duration::days(i64::from(interval_days.max(1)));
    let sub_sql = format!(
        r#"
        INSERT INTO patient_subscriptions (
            clinic_id, patient_id, subscription_plan_id, status,
            remaining_visits, current_period_start, current_period_end, auto_renew
        )
        VALUES ($1, $2, $3, 'Active'::patient_subscription_status, $4, $5, $6, $7)
        RETURNING {PATIENT_SUB_COLS}
        "#
    );
    let sub_row = sqlx::query(&sub_sql)
        .bind(clinic_id)
        .bind(patient_id)
        .bind(subscription_plan_id)
        .bind(included_visits)
        .bind(period_start)
        .bind(period_end)
        .bind(auto_renew)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    let subscription = row_to_patient_sub(sub_row);

    let vat_policy = if is_vat_exempt || plan_vat_rate == Decimal::ZERO {
        VatPolicy::ExemptHealthcareCitizen
    } else {
        VatPolicy::Standard15
    };
    let breakdown = compute_invoice_breakdown(price, Decimal::ZERO, vat_policy);
    let inv_id = Uuid::now_v7();
    let inv_number = format!(
        "SUB-{}",
        inv_id.simple().to_string()[20..].to_ascii_uppercase()
    );

    sqlx::query(
        r#"
        INSERT INTO invoices (
            id, clinic_id, patient_id, subscription_plan_id, patient_subscription_id,
            invoice_type, invoice_number, idempotency_key, status, currency,
            subtotal_amount, discount_amount, taxable_amount, vat_rate_applied,
            vat_amount, total_amount, insurance_covered_amount, patient_responsibility_amount
        )
        VALUES (
            $1, $2, $3, $4, $5,
            'SimplifiedTaxInvoice'::invoice_type, $6, $7, 'Draft'::invoice_status, $8,
            $9, 0.00, $10, $11, $12, $13, 0.00, $13
        )
        "#,
    )
    .bind(inv_id)
    .bind(clinic_id)
    .bind(patient_id)
    .bind(subscription_plan_id)
    .bind(subscription.id)
    .bind(&inv_number)
    .bind(idempotency_key)
    .bind(&currency)
    .bind(breakdown.subtotal_amount)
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
            clinic_id, invoice_id, item_type, description, description_ar,
            quantity, unit_price, vat_rate, vat_amount, line_total
        )
        VALUES ($1, $2, 'SubscriptionFee'::invoice_item_type, $3, $4, 1.00, $5, $6, $7, $8)
        "#,
    )
    .bind(clinic_id)
    .bind(inv_id)
    .bind(&plan_name)
    .bind(plan_name_ar.as_deref())
    .bind(breakdown.subtotal_amount)
    .bind(breakdown.vat_rate_applied)
    .bind(breakdown.consultation_line_vat)
    .bind(breakdown.consultation_line_total)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    sqlx::query(
        "UPDATE invoices SET status = 'Issued'::invoice_status, issued_at = now() WHERE id = $1",
    )
    .bind(inv_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let invoice = get_invoice_by_id(tx, inv_id)
        .await?
        .ok_or_else(|| DomainError::Internal("Failed to reload subscription invoice".into()))?;
    Ok((subscription, invoice))
}

pub async fn cancel_patient_subscription(
    tx: &mut Transaction<'_, Postgres>,
    subscription_id: Uuid,
) -> Result<Option<PatientSubscriptionView>, DomainError> {
    let existing_sql =
        format!("SELECT {PATIENT_SUB_COLS} FROM patient_subscriptions WHERE id = $1 FOR UPDATE");
    let Some(existing_row) = sqlx::query(&existing_sql)
        .bind(subscription_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    else {
        return Ok(None);
    };
    let existing = row_to_patient_sub(existing_row);
    if existing.status == "Cancelled" {
        return Ok(Some(existing));
    }
    if matches!(existing.status.as_str(), "Expired" | "Exhausted") {
        return Err(DomainError::StateMachineViolation {
            public_detail: format!("Cannot cancel subscription in {} status", existing.status),
            internal_detail: format!(
                "subscription {subscription_id} already terminal ({})",
                existing.status
            ),
        });
    }

    let sql = format!(
        r#"
        UPDATE patient_subscriptions
        SET status = 'Cancelled'::patient_subscription_status,
            auto_renew = FALSE, cancelled_at = COALESCE(cancelled_at, now())
        WHERE id = $1
        RETURNING {PATIENT_SUB_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(subscription_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row.map(row_to_patient_sub))
}

fn row_to_plan(r: sqlx::postgres::PgRow) -> SubscriptionPlanView {
    SubscriptionPlanView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        code: r.get("code"),
        name: r.get("name"),
        name_ar: r.get("name_ar"),
        description: r.get("description"),
        plan_type: r.get("plan_type"),
        price: r.get("price"),
        currency: r.get("currency"),
        billing_interval_days: r.get("billing_interval_days"),
        included_visits_count: r.get("included_visits_count"),
        included_visit_types: r.get("included_visit_types"),
        vat_rate: r.get("vat_rate"),
        is_active: r.get("is_active"),
    }
}

fn row_to_patient_sub(r: sqlx::postgres::PgRow) -> PatientSubscriptionView {
    PatientSubscriptionView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        patient_id: r.get("patient_id"),
        subscription_plan_id: r.get("subscription_plan_id"),
        status: r.get("status"),
        remaining_visits: r.get("remaining_visits"),
        current_period_start: r.get("current_period_start"),
        current_period_end: r.get("current_period_end"),
        auto_renew: r.get("auto_renew"),
    }
}
