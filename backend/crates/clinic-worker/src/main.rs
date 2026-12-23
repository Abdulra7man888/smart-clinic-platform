use clinic_infra::{
    adapters::AdapterRegistry, config::AppConfig, db::create_pg_pool,
    realtime_broker::RealtimeBroker, redis_store::ResilientRedisStore,
};
use clinic_worker::jobs;
use sqlx::postgres::PgListener;
use std::time::Duration;
use tracing::{info, warn};

const OUTBOX_CHANNEL: &str = "outbox_events_channel";
const FALLBACK_POLL_INTERVAL: Duration = Duration::from_secs(20);
const REAPER_INTERVAL: Duration = Duration::from_secs(60);
const LICENSE_SWEEP_INTERVAL: Duration = Duration::from_secs(3600);

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .json()
        .init();

    let cfg = AppConfig::from_env()?;
    let adapters = AdapterRegistry::from_config(&cfg)?;
    let cache = ResilientRedisStore::connect(&cfg.redis_url).await;
    let realtime = RealtimeBroker::connect(&cfg.redis_url).await;
    let pool = create_pg_pool(&cfg.worker_database_url, 10).await?;

    // Dedicated direct PostgreSQL connection for instant LISTEN/NOTIFY wake-up (AD-10)
    let mut listener = PgListener::connect_with(&pool).await?;
    listener.listen(OUTBOX_CHANNEL).await?;
    info!(
        channel = OUTBOX_CHANNEL,
        registered_jobs = jobs::REGISTERED_WORKER_JOBS.len(),
        "clinic-worker started (LISTEN/NOTIFY + 20s SKIP LOCKED + stale-lock reaper)"
    );

    let mut fallback_tick = tokio::time::interval(FALLBACK_POLL_INTERVAL);
    let mut reaper_tick = tokio::time::interval(REAPER_INTERVAL);
    let mut license_sweep_tick = tokio::time::interval(LICENSE_SWEEP_INTERVAL);

    loop {
        tokio::select! {
            notif = listener.recv() => {
                match notif {
                    Ok(n) => {
                        info!(topic = n.payload(), "outbox notification received");
                        jobs::drain_outbox_batch(&pool, &adapters, &cfg).await;
                    }
                    Err(err) => {
                        warn!(error = %err, "PgListener receive error; fallback poll remains active");
                    }
                }
            }
            _ = fallback_tick.tick() => {
                jobs::drain_outbox_batch(&pool, &adapters, &cfg).await;
            }
            _ = reaper_tick.tick() => {
                jobs::reap_stale_locks(&pool).await;
                jobs::prune_processed_outbox(&pool).await;
                jobs::sweep_expired_payment_holds(&pool, &cache).await;
                jobs::sweep_expired_waitlist_offers(&pool).await;
                jobs::sweep_care_plan_adherence_reminders(&pool, &adapters).await;
            }
            _ = license_sweep_tick.tick() => {
                jobs::sweep_expired_doctor_licenses(&pool, &adapters, &realtime).await;
                jobs::maintain_audit_log_partitions(&pool).await;
            }
        }
    }
}
