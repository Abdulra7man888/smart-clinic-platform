pub mod error;
pub mod routes;
pub mod state;
pub mod ws;

use crate::state::AppState;
use axum::Router;
use tower_http::trace::TraceLayer;

/// Builds the complete HTTP (`/api/v1/*`, 253 operations) + WebSocket (`/ws/v1`, 9 channels) router.
pub fn build_router(state: AppState) -> Router {
    Router::new()
        .nest("/api/v1", routes::api_v1_router())
        .merge(ws::router())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clinic_infra::{config::AppConfig, db::RlsDb};
    use sqlx::postgres::PgPoolOptions;

    #[tokio::test]
    async fn all_253_openapi_routes_and_9_ws_channels_register_without_conflict() {
        assert_eq!(routes::REGISTERED_OPENAPI_OPERATIONS, 253);
        assert_eq!(ws::channels::ALL_CHANNELS.len(), 9);

        let lazy_pool = PgPoolOptions::new()
            .connect_lazy("postgres://clinic_api_user:dev@localhost:5432/smart_clinic")
            .expect("valid lazy pool URL");

        let state = AppState {
            db: RlsDb::new(lazy_pool),
            config: AppConfig {
                app_env: "test".to_string(),
                api_bind_addr: "127.0.0.1:0".to_string(),
                database_url: "postgres://redacted".to_string(),
                worker_database_url: "postgres://redacted".to_string(),
                redis_url: "redis://localhost:6379".to_string(),
                payment_primary_provider: "moyasar".to_string(),
                kms_provider: "local_dev".to_string(),
            },
        };

        // Panics immediately if any two of the 253 routes collide in matchit!
        let _router = build_router(state);
    }
}
