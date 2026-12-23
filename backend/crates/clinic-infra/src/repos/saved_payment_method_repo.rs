//! SQL Repository for Tokenized Saved Payment Methods (`SCR-013`, `SCR-025`).
//! Stores gateway tokens exclusively as Cloud KMS AEAD ciphertext (`gateway_token_encrypted`).

use crate::db::map_sqlx_error;
use clinic_domain::billing_insurance::catalog::{
    CreateSavedPaymentMethodRequest, SavedPaymentMethodView,
};
use clinic_domain::shared::error::DomainError;
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

const SAVED_METHOD_COLS: &str = r#"
    id, gateway_provider, method_type::TEXT AS method_type, card_brand,
    NULLIF(TRIM(last4), '')::TEXT AS last4, exp_month, exp_year,
    cardholder_name, is_default, is_active
"#;

pub async fn list_saved_payment_methods(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
) -> Result<Vec<SavedPaymentMethodView>, DomainError> {
    let sql = format!(
        r#"
        SELECT {SAVED_METHOD_COLS}
        FROM saved_payment_methods
        WHERE patient_id = $1 AND is_active = TRUE
        ORDER BY is_default DESC, created_at DESC
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(patient_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(rows.into_iter().map(row_to_saved_method).collect())
}

pub async fn create_saved_payment_method(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    encrypted_token: &[u8],
    key_version: i16,
    req: &CreateSavedPaymentMethodRequest,
) -> Result<SavedPaymentMethodView, DomainError> {
    if req.is_default {
        sqlx::query(
            "UPDATE saved_payment_methods SET is_default = FALSE WHERE patient_id = $1 AND is_default = TRUE",
        )
        .bind(patient_id)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    }

    let sql = format!(
        r#"
        INSERT INTO saved_payment_methods (
            patient_id, gateway_provider, gateway_token_encrypted, encryption_key_version,
            method_type, card_brand, last4, exp_month, exp_year, cardholder_name, is_default
        )
        VALUES ($1, $2, $3, $4, $5::payment_method_type, $6, $7, $8, $9, $10, $11)
        RETURNING {SAVED_METHOD_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(patient_id)
        .bind(req.gateway_provider.trim())
        .bind(encrypted_token)
        .bind(key_version)
        .bind(&req.method_type)
        .bind(req.card_brand.as_deref().map(str::trim))
        .bind(req.last4.as_deref())
        .bind(req.exp_month)
        .bind(req.exp_year)
        .bind(req.cardholder_name.as_deref().map(str::trim))
        .bind(req.is_default)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_saved_method(row))
}

pub async fn deactivate_saved_payment_method(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    method_id: Uuid,
) -> Result<bool, DomainError> {
    let res = sqlx::query(
        r#"
        UPDATE saved_payment_methods
        SET is_active = FALSE, is_default = FALSE
        WHERE id = $1 AND patient_id = $2 AND is_active = TRUE
        "#,
    )
    .bind(method_id)
    .bind(patient_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(res.rows_affected() > 0)
}

pub async fn get_encrypted_token(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    method_id: Uuid,
) -> Result<Option<(Vec<u8>, i16)>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT gateway_token_encrypted, encryption_key_version
        FROM saved_payment_methods
        WHERE id = $1 AND patient_id = $2 AND is_active = TRUE
        "#,
    )
    .bind(method_id)
    .bind(patient_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(row.map(|r| {
        (
            r.get::<Vec<u8>, _>("gateway_token_encrypted"),
            r.get::<i16, _>("encryption_key_version"),
        )
    }))
}

fn row_to_saved_method(r: sqlx::postgres::PgRow) -> SavedPaymentMethodView {
    SavedPaymentMethodView {
        id: r.get("id"),
        gateway_provider: r.get("gateway_provider"),
        method_type: r.get("method_type"),
        card_brand: r.get("card_brand"),
        last4: r.get("last4"),
        exp_month: r.get("exp_month"),
        exp_year: r.get("exp_year"),
        cardholder_name: r.get("cardholder_name"),
        is_default: r.get("is_default"),
        is_active: r.get("is_active"),
    }
}
