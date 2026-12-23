//! SQL Repository for Clinic Service Pricings & Promo Codes (`SCR-054`).

use crate::db::map_sqlx_error;
use crate::repos::payment_repo::f64_to_decimal_2dp;
use clinic_domain::billing_insurance::catalog::{
    PromoCodeInput, PromoCodeView, ServicePricingInput, ServicePricingView,
};
use clinic_domain::shared::error::DomainError;
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

const PRICING_COLS: &str = r#"
    id, clinic_id, branch_id, department_id, doctor_id,
    service_code, service_name, service_name_ar, visit_type::TEXT AS visit_type,
    unit_price::FLOAT8 AS unit_price, TRIM(currency)::TEXT AS currency,
    vat_category::TEXT AS vat_category, default_vat_rate::FLOAT8 AS default_vat_rate, is_active
"#;

const PROMO_COLS: &str = r#"
    id, clinic_id, code::TEXT AS code, description,
    discount_type::TEXT AS discount_type, discount_value::FLOAT8 AS discount_value,
    max_uses, current_uses, valid_from, valid_until, is_active
"#;

pub async fn list_service_pricings(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
) -> Result<Vec<ServicePricingView>, DomainError> {
    let sql = format!(
        "SELECT {PRICING_COLS} FROM service_pricings WHERE clinic_id = $1 AND deleted_at IS NULL ORDER BY created_at DESC"
    );
    let rows = sqlx::query(&sql)
        .bind(clinic_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(rows.into_iter().map(row_to_pricing).collect())
}

pub async fn verify_pricing_scope_belongs_to_clinic(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    branch_id: Option<Uuid>,
    department_id: Option<Uuid>,
    doctor_id: Option<Uuid>,
) -> Result<(), DomainError> {
    if let Some(bid) = branch_id {
        let ok: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM branches WHERE id = $1 AND clinic_id = $2)",
        )
        .bind(bid)
        .bind(clinic_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
        if !ok {
            return Err(DomainError::validation_field(
                "branch_id",
                "BRANCH_CLINIC_MISMATCH",
                "branch_id does not belong to the active clinic",
            ));
        }
    }
    if let Some(did) = department_id {
        let ok: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM departments WHERE id = $1 AND clinic_id = $2)",
        )
        .bind(did)
        .bind(clinic_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
        if !ok {
            return Err(DomainError::validation_field(
                "department_id",
                "DEPARTMENT_CLINIC_MISMATCH",
                "department_id does not belong to the active clinic",
            ));
        }
    }
    if let Some(doc_id) = doctor_id {
        let ok: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM clinic_doctors WHERE doctor_id = $1 AND clinic_id = $2)",
        )
        .bind(doc_id)
        .bind(clinic_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
        if !ok {
            return Err(DomainError::validation_field(
                "doctor_id",
                "DOCTOR_CLINIC_MISMATCH",
                "doctor_id is not affiliated with the active clinic",
            ));
        }
    }
    Ok(())
}

pub async fn create_service_pricing(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    currency: &str,
    input: &ServicePricingInput,
) -> Result<ServicePricingView, DomainError> {
    let unit_price = f64_to_decimal_2dp(input.unit_price)?;
    let vat_rate = f64_to_decimal_2dp(input.default_vat_rate)?;
    let sql = format!(
        r#"
        INSERT INTO service_pricings (
            clinic_id, branch_id, department_id, doctor_id,
            service_code, service_name, service_name_ar, visit_type,
            unit_price, currency, vat_category, default_vat_rate
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8::visit_type, $9, $10, $11::vat_category, $12)
        RETURNING {PRICING_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(input.branch_id)
        .bind(input.department_id)
        .bind(input.doctor_id)
        .bind(input.service_code.trim())
        .bind(input.service_name.trim())
        .bind(input.service_name_ar.as_deref().map(str::trim))
        .bind(input.visit_type.as_deref())
        .bind(unit_price)
        .bind(currency)
        .bind(&input.vat_category)
        .bind(vat_rate)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_pricing(row))
}

pub async fn update_service_pricing(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    id: Uuid,
    input: &ServicePricingInput,
) -> Result<Option<ServicePricingView>, DomainError> {
    let unit_price = f64_to_decimal_2dp(input.unit_price)?;
    let vat_rate = f64_to_decimal_2dp(input.default_vat_rate)?;
    let sql = format!(
        r#"
        UPDATE service_pricings
        SET branch_id = $3, department_id = $4, doctor_id = $5,
            service_code = $6, service_name = $7, service_name_ar = $8,
            visit_type = $9::visit_type, unit_price = $10,
            vat_category = $11::vat_category, default_vat_rate = $12
        WHERE id = $1 AND clinic_id = $2 AND deleted_at IS NULL
        RETURNING {PRICING_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(id)
        .bind(clinic_id)
        .bind(input.branch_id)
        .bind(input.department_id)
        .bind(input.doctor_id)
        .bind(input.service_code.trim())
        .bind(input.service_name.trim())
        .bind(input.service_name_ar.as_deref().map(str::trim))
        .bind(input.visit_type.as_deref())
        .bind(unit_price)
        .bind(&input.vat_category)
        .bind(vat_rate)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row.map(row_to_pricing))
}

pub async fn soft_delete_service_pricing(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    id: Uuid,
) -> Result<bool, DomainError> {
    let res = sqlx::query(
        "UPDATE service_pricings SET is_active = FALSE, deleted_at = now() WHERE id = $1 AND clinic_id = $2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(clinic_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(res.rows_affected() > 0)
}

pub async fn list_promo_codes(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
) -> Result<Vec<PromoCodeView>, DomainError> {
    let sql = format!(
        "SELECT {PROMO_COLS} FROM promo_codes WHERE clinic_id = $1 AND deleted_at IS NULL ORDER BY created_at DESC"
    );
    let rows = sqlx::query(&sql)
        .bind(clinic_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(rows.into_iter().map(row_to_promo).collect())
}

pub async fn create_promo_code(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    input: &PromoCodeInput,
) -> Result<PromoCodeView, DomainError> {
    let discount_val = f64_to_decimal_2dp(input.discount_value)?;
    let sql = format!(
        r#"
        INSERT INTO promo_codes (
            clinic_id, code, description, discount_type, discount_value,
            max_uses, valid_until, is_active
        )
        VALUES ($1, $2, $3, $4::discount_type, $5, $6, $7, $8)
        RETURNING {PROMO_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(input.code.trim().to_ascii_uppercase())
        .bind(input.description.as_deref().map(str::trim))
        .bind(&input.discount_type)
        .bind(discount_val)
        .bind(input.max_uses)
        .bind(input.valid_until)
        .bind(input.is_active)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_promo(row))
}

pub async fn update_promo_code(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    id: Uuid,
    input: &PromoCodeInput,
) -> Result<Option<PromoCodeView>, DomainError> {
    let discount_val = f64_to_decimal_2dp(input.discount_value)?;
    let sql = format!(
        r#"
        UPDATE promo_codes
        SET code = $3, description = $4, discount_type = $5::discount_type,
            discount_value = $6, max_uses = $7, valid_until = $8, is_active = $9
        WHERE id = $1 AND clinic_id = $2 AND deleted_at IS NULL
        RETURNING {PROMO_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(id)
        .bind(clinic_id)
        .bind(input.code.trim().to_ascii_uppercase())
        .bind(input.description.as_deref().map(str::trim))
        .bind(&input.discount_type)
        .bind(discount_val)
        .bind(input.max_uses)
        .bind(input.valid_until)
        .bind(input.is_active)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row.map(row_to_promo))
}

pub async fn soft_delete_promo_code(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    id: Uuid,
) -> Result<bool, DomainError> {
    let res = sqlx::query(
        "UPDATE promo_codes SET is_active = FALSE, deleted_at = now() WHERE id = $1 AND clinic_id = $2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(clinic_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(res.rows_affected() > 0)
}

fn row_to_pricing(r: sqlx::postgres::PgRow) -> ServicePricingView {
    ServicePricingView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        branch_id: r.get("branch_id"),
        department_id: r.get("department_id"),
        doctor_id: r.get("doctor_id"),
        service_code: r.get("service_code"),
        service_name: r.get("service_name"),
        service_name_ar: r.get("service_name_ar"),
        visit_type: r.get("visit_type"),
        unit_price: r.get("unit_price"),
        currency: r.get("currency"),
        vat_category: r.get("vat_category"),
        default_vat_rate: r.get("default_vat_rate"),
        is_active: r.get("is_active"),
    }
}

fn row_to_promo(r: sqlx::postgres::PgRow) -> PromoCodeView {
    PromoCodeView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        code: r.get("code"),
        description: r.get("description"),
        discount_type: r.get("discount_type"),
        discount_value: r.get("discount_value"),
        max_uses: r.get("max_uses"),
        current_uses: r.get("current_uses"),
        valid_from: r.get("valid_from"),
        valid_until: r.get("valid_until"),
        is_active: r.get("is_active"),
    }
}
