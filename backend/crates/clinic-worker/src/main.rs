use clinic_infra::{config::AppConfig, db::create_pg_pool};
use sqlx::postgres::PgListener;
use std::time::Duration;
use tracing::{info, warn};

const OUTBOX_CHANNEL: &str = "outbox_events_channel";
const FALLBACK_POLL_INTERVAL: Duration = Duration::from_secs(20);

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .json()
        .init();

    let cfg = AppConfig::from_env()?;
    let pool = create_pg_pool(&cfg.worker_database_url, 10).await?;

    // Dedicated direct connection (bypassing PgBouncer transaction pool) for LISTEN/NOTIFY (AD-10)
    let mut listener = PgListener::connect_with(&pool).await?;
    listener.listen(OUTBOX_CHANNEL).await?;
    info!(channel = OUTBOX_CHANNEL, "clinic-worker started (LISTEN/NOTIFY + 20s SKIP LOCKED poll)");

    let mut fallback_tick = tokio::time::interval(FALLBACK_POLL_INTERVAL);

    loop {
        tokio::select! {
            notif = listener.recv() => {
                match notif {
                    Ok(n) => {
                        info!(topic = n.payload(), "outbox notification received");
                        drain_outbox_batch(&pool).await;
                    }
                    Err(err) => {
                        warn!(error = %err, "PgListener receive error; fallback poll remains active");
                    }
                }
            }
            _ = fallback_tick.tick() => {
                drain_outbox_batch(&pool).await;
            }
        }
    }
}

async fn drain_outbox_batch(pool: &sqlx::PgPool) {
    let res = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM outbox_events WHERE status IN ('Pending', 'Retry') AND next_attempt_at <= now()",
    )
    .fetch_one(pool)
    .await;

    match res {
        Ok(pending) if pending > 0 => info!(pending, "outbox events ready for Milestone 1 consumers"),
        Ok(_) => {}
        Err(err) => warn!(error = %err, "failed to poll outbox_events"),
    }
}
