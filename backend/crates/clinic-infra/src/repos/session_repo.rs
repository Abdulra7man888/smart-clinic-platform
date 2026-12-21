use crate::db::map_sqlx_error;
use chrono::{DateTime, Utc};
use clinic_domain::identity_tenancy::auth_models::UserSessionView;
use clinic_domain::shared::{auth::ActorRole, error::DomainError};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ResolvedRefreshSession {
    pub session_id: Uuid,
    pub user_id: Uuid,
    pub user_role: ActorRole,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
}

#[allow(clippy::too_many_arguments)]
pub async fn create_user_session(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    refresh_token_hash: &str,
    device_name: Option<&str>,
    device_os: Option<&str>,
    device_type: Option<&str>,
    ip_address: Option<&str>,
    user_agent: Option<&str>,
    expires_at: DateTime<Utc>,
) -> Result<Uuid, DomainError> {
    sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO user_sessions (
            user_id, refresh_token_hash, device_name, device_os, device_type,
            ip_address, user_agent, expires_at
        )
        VALUES ($1, $2, $3, $4, $5, NULLIF($6, '')::inet, $7, $8)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(refresh_token_hash)
    .bind(device_name)
    .bind(device_os)
    .bind(device_type)
    .bind(ip_address)
    .bind(user_agent)
    .bind(expires_at)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

/// Resolves a refresh token under `user_sessions` RLS using `0012` SECURITY DEFINER function.
pub async fn resolve_refresh_session(
    tx: &mut Transaction<'_, Postgres>,
    refresh_token_hash: &str,
) -> Result<Option<ResolvedRefreshSession>, DomainError> {
    let row = sqlx::query(
        "SELECT session_id, user_id, user_role::TEXT AS user_role, expires_at, revoked_at FROM auth_resolve_refresh_session($1)",
    )
    .bind(refresh_token_hash)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    match row {
        Some(r) => {
            let role_str: String = r.get("user_role");
            let user_role = ActorRole::parse_pg_str(&role_str)
                .ok_or_else(|| DomainError::Internal(format!("unknown role: {role_str}")))?;
            Ok(Some(ResolvedRefreshSession {
                session_id: r.get("session_id"),
                user_id: r.get("user_id"),
                user_role,
                expires_at: r.get("expires_at"),
                revoked_at: r.get("revoked_at"),
            }))
        }
        None => Ok(None),
    }
}

pub async fn rotate_user_session(
    tx: &mut Transaction<'_, Postgres>,
    session_id: Uuid,
    new_refresh_token_hash: &str,
    new_expires_at: DateTime<Utc>,
) -> Result<bool, DomainError> {
    let done = sqlx::query(
        r#"
        UPDATE user_sessions
        SET refresh_token_hash = $2, last_active_at = now(), expires_at = $3
        WHERE id = $1 AND revoked_at IS NULL AND expires_at > now()
        "#,
    )
    .bind(session_id)
    .bind(new_refresh_token_hash)
    .bind(new_expires_at)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(done.rows_affected() == 1)
}

pub async fn revoke_session_by_id(
    tx: &mut Transaction<'_, Postgres>,
    session_id: Uuid,
) -> Result<bool, DomainError> {
    let done = sqlx::query(
        "UPDATE user_sessions SET revoked_at = COALESCE(revoked_at, now()) WHERE id = $1",
    )
    .bind(session_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(done.rows_affected() == 1)
}

/// Revokes all active sessions for `user_id` and returns their IDs for immediate Redis cache invalidation.
pub async fn revoke_all_user_sessions(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
) -> Result<Vec<Uuid>, DomainError> {
    sqlx::query_scalar::<_, Uuid>(
        "UPDATE user_sessions SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL RETURNING id",
    )
    .bind(user_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

/// Authoritative PostgreSQL fallback when Redis is unavailable (Decision D5).
pub async fn is_session_active(
    tx: &mut Transaction<'_, Postgres>,
    session_id: Uuid,
) -> Result<bool, DomainError> {
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM user_sessions WHERE id = $1 AND revoked_at IS NULL AND expires_at > now())",
    )
    .bind(session_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

pub async fn list_user_sessions(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    current_session_id: Option<Uuid>,
) -> Result<Vec<UserSessionView>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT id, device_name, device_os, device_type, ip_address::TEXT AS ip_address,
               last_active_at, expires_at, revoked_at
        FROM user_sessions
        WHERE user_id = $1 AND revoked_at IS NULL AND expires_at > now()
        ORDER BY last_active_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(rows
        .into_iter()
        .map(|r| {
            let id: Uuid = r.get("id");
            UserSessionView {
                id,
                device_name: r.get("device_name"),
                device_os: r.get("device_os"),
                device_type: r.get("device_type"),
                ip_address: r.get("ip_address"),
                last_active_at: r.get("last_active_at"),
                expires_at: r.get("expires_at"),
                revoked_at: r.get("revoked_at"),
                is_current: current_session_id == Some(id),
            }
        })
        .collect())
}
