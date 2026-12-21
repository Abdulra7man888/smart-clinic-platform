use clinic_api::{build_router, state::AppState};
use clinic_infra::{
    config::AppConfig,
    db::{create_pg_pool, RlsDb},
};
use std::net::SocketAddr;
use tracing::info;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .json()
        .init();

    let config = AppConfig::from_env()?;
    let pg_pool = create_pg_pool(&config.database_url, 20).await?;
    let addr: SocketAddr = config.api_bind_addr.parse()?;
    let state = AppState::from_config(RlsDb::new(pg_pool), config).await?;
    let app = build_router(state);

    info!(
        %addr,
        registered_routes = clinic_api::routes::REGISTERED_OPENAPI_OPERATIONS,
        "clinic-api listening"
    );
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
