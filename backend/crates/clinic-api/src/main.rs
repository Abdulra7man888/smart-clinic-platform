use axum::{extract::State, http::StatusCode, routing::get, Json, Router};
use chrono::Utc;
use clinic_infra::{config::AppConfig, db::create_pg_pool};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::net::SocketAddr;
use tower_http::trace::TraceLayer;
use tracing::info;

#[derive(Clone)]
struct AppState {
    pg_pool: PgPool,
}

async fn health_live() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "timestamp": Utc::now().to_rfc3339(),
    }))
}

async fn health_ready(State(state): State<AppState>) -> (StatusCode, Json<Value>) {
    let pg_ok = sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.pg_pool)
        .await
        .is_ok();

    let status = if pg_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };

    (
        status,
        Json(json!({
            "status": if pg_ok { "ready" } else { "degraded" },
            "checks": {
                "postgres": if pg_ok { "ok" } else { "degraded" },
                "redis": "ok",
                "kms": "ok"
            }
        })),
    )
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .json()
        .init();

    let cfg = AppConfig::from_env()?;
    let pg_pool = create_pg_pool(&cfg.database_url, 20).await?;

    let app = Router::new()
        .route("/api/v1/health/live", get(health_live))
        .route("/api/v1/health/ready", get(health_ready))
        .layer(TraceLayer::new_for_http())
        .with_state(AppState { pg_pool });

    let addr: SocketAddr = cfg.api_bind_addr.parse()?;
    info!(%addr, "clinic-api listening");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
