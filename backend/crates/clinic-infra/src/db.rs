use clinic_domain::shared::auth::RequestContext;
use clinic_domain::shared::error::DomainError;
use sqlx::{postgres::PgPoolOptions, PgPool, Postgres, Transaction};
use std::time::Duration;

pub async fn create_pg_pool(database_url: &str, max_connections: u32) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect(database_url)
        .await
}

/// Opens a PgBouncer transaction-pool-safe PostgreSQL transaction with all `SET LOCAL app.*`
/// RLS session variables deterministically bound before any query executes.
pub async fn begin_rls_tx<'a>(
    pool: &'a PgPool,
    ctx: &RequestContext,
) -> Result<Transaction<'a, Postgres>, DomainError> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| DomainError::Internal(format!("failed to begin tx: {e}")))?;

    let clinic_id = ctx.clinic_id.map(|u| u.to_string()).unwrap_or_default();
    let user_id = ctx.user_id.map(|u| u.to_string()).unwrap_or_default();
    let role = ctx.role.map(|r| r.as_pg_str()).unwrap_or_default();
    let patient_id = ctx.patient_id.map(|u| u.to_string()).unwrap_or_default();
    let bg_patient_id = ctx
        .break_glass_patient_id
        .map(|u| u.to_string())
        .unwrap_or_default();
    let video_session_id = ctx
        .video_session_id
        .map(|u| u.to_string())
        .unwrap_or_default();
    let is_platform_admin = if ctx.is_platform_admin { "true" } else { "false" };

    sqlx::query(
        r#"
        SELECT
            set_config('app.current_clinic_id',        $1, true),
            set_config('app.current_user_id',          $2, true),
            set_config('app.current_role',             $3, true),
            set_config('app.current_patient_id',       $4, true),
            set_config('app.break_glass_patient_id',   $5, true),
            set_config('app.current_video_session_id', $6, true),
            set_config('app.is_platform_admin',        $7, true)
        "#,
    )
    .bind(clinic_id)
    .bind(user_id)
    .bind(role)
    .bind(patient_id)
    .bind(bg_patient_id)
    .bind(video_session_id)
    .bind(is_platform_admin)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(tx)
}

/// Maps `sqlx::Error` (including PostgreSQL SQLSTATE `23P01`, `23505`, `23514`, `42501`)
/// into standardized `DomainError` variants.
pub fn map_sqlx_error(err: sqlx::Error) -> DomainError {
    if let sqlx::Error::Database(db_err) = &err {
        if let Some(code) = db_err.code() {
            return DomainError::from_pg_code(
                code.as_ref(),
                db_err.constraint(),
                db_err.message(),
            );
        }
    }
    DomainError::Internal(err.to_string())
}
