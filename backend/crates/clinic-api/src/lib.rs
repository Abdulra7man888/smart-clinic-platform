pub mod error;
pub mod middleware;
pub mod routes;
pub mod services;
pub mod state;
pub mod ws;

use crate::middleware::security_headers::{build_cors_layer, security_headers_middleware};
use crate::state::AppState;
use axum::{middleware as axum_mw, Router};
use tower_http::{limit::RequestBodyLimitLayer, trace::TraceLayer};

const MAX_REQUEST_BODY_BYTES: usize = 4 * 1024 * 1024; // 4 MiB JSON API limit (binaries use S3 presigned PUT)

/// Builds the complete HTTP (`/api/v1/*`, 253 operations) + WebSocket (`/ws/v1`, 9 channels) router.
pub fn build_router(state: AppState) -> Router {
    let cors = build_cors_layer(&state.config.cors_allowed_origins);

    Router::new()
        .nest("/api/v1", routes::api_v1_router())
        .merge(ws::router())
        .layer(axum_mw::from_fn(security_headers_middleware))
        .layer(RequestBodyLimitLayer::new(MAX_REQUEST_BODY_BYTES))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clinic_infra::db::RlsDb;
    use sqlx::postgres::PgPoolOptions;

    #[tokio::test]
    async fn all_253_openapi_routes_and_9_ws_channels_register_without_conflict() {
        assert_eq!(routes::REGISTERED_OPENAPI_OPERATIONS, 253);
        assert_eq!(ws::channels::ALL_CHANNELS.len(), 9);

        let lazy_pool = PgPoolOptions::new()
            .connect_lazy("postgres://clinic_api_user:dev@localhost:5432/smart_clinic")
            .expect("valid lazy pool URL");

        let state = AppState::for_test(RlsDb::new(lazy_pool));

        // Panics immediately if any two of the 253 routes collide in matchit!
        let _router = build_router(state);
    }
}
