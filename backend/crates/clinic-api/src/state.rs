use clinic_infra::{config::AppConfig, db::RlsDb};

/// Shared stateless Axum application state.
/// Intentionally exposes `RlsDb` (never raw `PgPool`) so every handler must bind RLS GUCs.
#[derive(Clone)]
pub struct AppState {
    pub db: RlsDb,
    pub config: AppConfig,
}
