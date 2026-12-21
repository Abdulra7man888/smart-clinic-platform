use crate::db::map_sqlx_error;
use chrono::{DateTime, Utc};
use clinic_domain::shared::error::DomainError;
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct VerificationTokenRow {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub target_contact_hash: String,
    pub channel: String,
    pub purpose: String,
    pub code_hash: String,
    pub attempts: i16,
    pub max_attempts: i16,
    pub expires_at: DateTime<Utc>,
    pub consumed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[allow(clippy::too_many_arguments)]
pub async fn create_verification_token(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Option<Uuid>,
    target_contact_hash: &str,
    channel: &str,
    purpose: &str,
    code_hash: &str,
    max_attempts: i16,
    expires_at: DateTime<Utc>,
) -> Result<Uuid, DomainError> {
    sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO auth_verification_tokens (
            user_id, target_contact_hash, channel, purpose, code_hash, max_attempts, expires_at
        )
        VALUES ($1, $2, $3::notification_channel, $4::verification_purpose, $5, $6, $7)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(target_contact_hash)
    .bind(channel)
    .bind(purpose)
    .bind(code_hash)
    .bind(max_attempts)
    .bind(expires_at)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

pub async fn get_verification_token_for_update(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> Result<Option<VerificationTokenRow>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT id, user_id, target_contact_hash, channel::TEXT AS channel,
               purpose::TEXT AS purpose, code_hash, attempts, max_attempts,
               expires_at, consumed_at, created_at
        FROM auth_verification_tokens
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(row.map(row_to_verification))
}

pub async fn find_password_reset_token_for_update(
    tx: &mut Transaction<'_, Postgres>,
    code_hash: &str,
) -> Result<Option<VerificationTokenRow>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT id, user_id, target_contact_hash, channel::TEXT AS channel,
               purpose::TEXT AS purpose, code_hash, attempts, max_attempts,
               expires_at, consumed_at, created_at
        FROM auth_verification_tokens
        WHERE purpose = 'PasswordReset'::verification_purpose
          AND code_hash = $1
          AND consumed_at IS NULL
        ORDER BY created_at DESC
        LIMIT 1
        FOR UPDATE
        "#,
    )
    .bind(code_hash)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(row.map(row_to_verification))
}

pub async fn increment_verification_attempts(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> Result<i16, DomainError> {
    sqlx::query_scalar::<_, i16>(
        "UPDATE auth_verification_tokens SET attempts = attempts + 1 WHERE id = $1 RETURNING attempts",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

pub async fn consume_verification_token(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> Result<(), DomainError> {
    sqlx::query("UPDATE auth_verification_tokens SET consumed_at = now() WHERE id = $1")
        .bind(id)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(())
}

fn row_to_verification(r: sqlx::postgres::PgRow) -> VerificationTokenRow {
    VerificationTokenRow {
        id: r.get("id"),
        user_id: r.get("user_id"),
        target_contact_hash: r.get("target_contact_hash"),
        channel: r.get("channel"),
        purpose: r.get("purpose"),
        code_hash: r.get("code_hash"),
        attempts: r.get("attempts"),
        max_attempts: r.get("max_attempts"),
        expires_at: r.get("expires_at"),
        consumed_at: r.get("consumed_at"),
        created_at: r.get("created_at"),
    }
}
