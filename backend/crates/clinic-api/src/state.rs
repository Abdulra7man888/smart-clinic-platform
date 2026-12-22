use clinic_domain::shared::{
    error::DomainError,
    ports::{
        CacheStore, PasswordHasher, RateLimiter, SsoExchangeAdapter, TokenSigner, TotpService,
    },
};
use clinic_infra::{
    adapters::{mocks::MockSsoExchangeAdapter, AdapterRegistry},
    config::AppConfig,
    db::RlsDb,
    realtime_broker::RealtimeBroker,
    redis_store::ResilientRedisStore,
    security::{jwt::Ed25519TokenSigner, password::Argon2PasswordHasher, totp::Rfc6238TotpService},
};
use std::sync::Arc;

/// Shared stateless Axum application state.
/// Intentionally exposes `RlsDb` (never raw `PgPool`) so every handler must bind RLS GUCs.
#[derive(Clone)]
pub struct AppState {
    pub db: RlsDb,
    pub config: AppConfig,
    pub adapters: AdapterRegistry,
    pub passwords: Arc<dyn PasswordHasher>,
    pub tokens: Arc<dyn TokenSigner>,
    pub totp: Arc<dyn TotpService>,
    pub rate_limiter: Arc<dyn RateLimiter>,
    pub cache: Arc<dyn CacheStore>,
    pub realtime: RealtimeBroker,
    pub sso: Arc<dyn SsoExchangeAdapter>,
}

impl AppState {
    pub async fn from_config(db: RlsDb, config: AppConfig) -> Result<Self, DomainError> {
        let adapters = AdapterRegistry::from_config(&config)?;
        let tokens = Arc::new(Ed25519TokenSigner::from_pem_or_ephemeral(
            config.jwt_private_key_pem.as_deref(),
            &config.app_env,
            config.jwt_issuer.clone(),
            config.jwt_access_ttl_seconds,
            config.jwt_refresh_ttl_seconds,
        )?);
        let passwords: Arc<dyn PasswordHasher> = if config.app_env == "test" {
            Arc::new(Argon2PasswordHasher::for_test())
        } else {
            Arc::new(Argon2PasswordHasher::production())
        };
        let totp = Arc::new(Rfc6238TotpService::new("Al-Shifa Smart Clinic"));
        let redis = Arc::new(ResilientRedisStore::connect(&config.redis_url).await);
        let realtime = RealtimeBroker::connect(&config.redis_url).await;
        let sso = Arc::new(MockSsoExchangeAdapter::new(config.sso_adapter_mode.clone()));

        Ok(Self {
            db,
            config,
            adapters,
            passwords,
            tokens,
            totp,
            rate_limiter: redis.clone(),
            cache: redis,
            realtime,
            sso,
        })
    }

    pub fn for_test(db: RlsDb) -> Self {
        let config = AppConfig::for_test();
        let adapters = AdapterRegistry::from_config(&config).expect("valid test adapters");
        let tokens = Arc::new(
            Ed25519TokenSigner::from_pem_or_ephemeral(
                None,
                "test",
                config.jwt_issuer.clone(),
                config.jwt_access_ttl_seconds,
                config.jwt_refresh_ttl_seconds,
            )
            .expect("valid test signer"),
        );
        let redis = Arc::new(ResilientRedisStore::in_memory_for_test());
        let realtime = RealtimeBroker::in_memory_for_test();
        let sso = Arc::new(MockSsoExchangeAdapter::new("mock".to_string()));
        Self {
            db,
            config,
            adapters,
            passwords: Arc::new(Argon2PasswordHasher::for_test()),
            tokens,
            totp: Arc::new(Rfc6238TotpService::new("Al-Shifa Test")),
            rate_limiter: redis.clone(),
            cache: redis,
            realtime,
            sso,
        }
    }
}
