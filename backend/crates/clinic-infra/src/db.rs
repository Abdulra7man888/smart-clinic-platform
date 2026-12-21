use clinic_domain::shared::auth::RequestContext;
use clinic_domain::shared::error::DomainError;
use clinic_domain::shared::outbox::NewOutboxEvent;
use sqlx::{
    postgres::{PgConnectOptions, PgPoolOptions},
    PgPool, Postgres, Transaction,
};
use std::str::FromStr;
use std::time::Duration;
use uuid::Uuid;

/// Creates a PgBouncer transaction-pool-safe PostgreSQL connection pool.
/// Explicitly disables client-side prepared statement caching (`statement_cache_capacity(0)`)
/// so multiplexed transaction-mode pools never collide on prepared statement names.
pub async fn create_pg_pool(
    database_url: &str,
    max_connections: u32,
) -> Result<PgPool, sqlx::Error> {
    let opts = PgConnectOptions::from_str(database_url)?.statement_cache_capacity(0);

    PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect_with(opts)
        .await
}

/// Type-safe database handle exposed to `clinic-api` handlers.
/// Encapsulates the raw `PgPool` privately so it is impossible by construction for a route handler
/// to execute SQL without first binding transaction-local `SET LOCAL app.*` RLS context.
#[derive(Clone)]
pub struct RlsDb {
    pool: PgPool,
}

impl RlsDb {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Lightweight readiness probe (`GET /api/v1/health/ready`).
    pub async fn ping(&self) -> bool {
        sqlx::query_scalar::<_, i32>("SELECT 1")
            .fetch_one(&self.pool)
            .await
            .is_ok()
    }

    /// Opens a PgBouncer transaction-pool-safe PostgreSQL transaction with all 7 `SET LOCAL app.*`
    /// RLS session variables deterministically bound before any domain query executes.
    pub async fn begin_tx<'a>(
        &'a self,
        ctx: &RequestContext,
    ) -> Result<Transaction<'a, Postgres>, DomainError> {
        let mut tx = self
            .pool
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
        let is_platform_admin = if ctx.is_platform_admin {
            "true"
        } else {
            "false"
        };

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

    /// Narrow allowlisted public/pre-auth transaction (empty GUCs) strictly for `SECURITY DEFINER`
    /// resolvers (`auth_resolve_login_context`, `auth_resolve_refresh_session`, `resolve_guest_invite`,
    /// `verify_prescription_by_qr`) and public catalog discovery (`SCR-011`/`SCR-012`).
    pub async fn begin_public_tx<'a>(&'a self) -> Result<Transaction<'a, Postgres>, DomainError> {
        self.begin_tx(&RequestContext::default()).await
    }

    /// Strictly read-only (`SET TRANSACTION READ ONLY`) allowlisted transaction for non-PHI public
    /// availability & published catalog lookups that cross tenant/patient boundaries:
    /// - Doctor busy slot intervals `(scheduled_start_at, buffer_end_at)` for `SCR-012` / `SCR-045`
    /// - Published doctor reviews (`is_published = TRUE`) with privacy-masked names
    /// - Checkout promo-code rule previews (`POST /promo-codes/validate`, `POST /appointments/checkout`)
    pub async fn begin_public_read_only_tx<'a>(
        &'a self,
    ) -> Result<Transaction<'a, Postgres>, DomainError> {
        let mut tx = self
            .begin_tx(&RequestContext {
                is_platform_admin: true,
                ..Default::default()
            })
            .await?;
        sqlx::query("SET TRANSACTION READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_error)?;
        Ok(tx)
    }
}

/// Appends an event into `outbox_events` inside the caller's active ACID transaction.
/// Triggers `pg_notify('outbox_events_channel', topic)` automatically on COMMIT.
pub async fn enqueue_outbox(
    tx: &mut Transaction<'_, Postgres>,
    event: &NewOutboxEvent,
) -> Result<(), DomainError> {
    // Bare `ON CONFLICT DO NOTHING` (no named arbiter column) avoids PostgreSQL 16 evaluating
    // SELECT RLS policies on write-only `outbox_events` for `app_runtime` while preserving
    // idempotency on `UNIQUE (idempotency_key)`.
    sqlx::query(
        r#"
        INSERT INTO outbox_events (clinic_id, topic, payload, idempotency_key)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT DO NOTHING
        "#,
    )
    .bind(event.clinic_id)
    .bind(&event.topic)
    .bind(&event.payload)
    .bind(&event.idempotency_key)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(())
}

/// Emits an immutable `audit_logs` record via `SECURITY DEFINER` `emit_audit_log(...)` so
/// non-Admin roles (e.g., Doctor Break-Glass) receive `(audit_log_id, created_at)` cleanly
/// without ever gaining `SELECT` privileges on `audit_logs`.
#[allow(clippy::too_many_arguments)]
pub async fn emit_audit_log(
    tx: &mut Transaction<'_, Postgres>,
    ctx: &RequestContext,
    action: &str,
    severity: &str,
    target_entity_type: &str,
    target_entity_id: Option<Uuid>,
    patient_id: Option<Uuid>,
    outcome: &str,
    metadata: serde_json::Value,
) -> Result<(Uuid, chrono::DateTime<chrono::Utc>), DomainError> {
    let actor_role = ctx.role.map(|r| r.as_pg_str()).unwrap_or("System");

    let row: (Uuid, chrono::DateTime<chrono::Utc>) = sqlx::query_as(
        r#"
        SELECT audit_log_id, audit_log_created_at
        FROM emit_audit_log(
            $1, $2, $3,
            $4::audit_action,
            $5::audit_severity,
            $6, $7, $8,
            NULLIF($9, '')::inet, $10, $11, NULL, NULL,
            $12, $13
        )
        "#,
    )
    .bind(ctx.clinic_id)
    .bind(ctx.user_id)
    .bind(actor_role)
    .bind(action)
    .bind(severity)
    .bind(target_entity_type)
    .bind(target_entity_id)
    .bind(patient_id)
    .bind(ctx.ip_address.as_deref())
    .bind(ctx.user_agent.as_deref())
    .bind(ctx.request_id)
    .bind(outcome)
    .bind(metadata)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(row)
}

/// Maps `sqlx::Error` (including PostgreSQL SQLSTATE `23P01`, `23505`, `23514`, `42501`)
/// into standardized `DomainError` variants.
pub fn map_sqlx_error(err: sqlx::Error) -> DomainError {
    if let sqlx::Error::Database(db_err) = &err {
        if let Some(code) = db_err.code() {
            return DomainError::from_pg_code(code.as_ref(), db_err.constraint(), db_err.message());
        }
    }
    DomainError::Internal(err.to_string())
}
