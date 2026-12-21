use std::env;
use std::fmt;

#[derive(Clone)]
pub struct AppConfig {
    pub app_env: String,
    pub api_bind_addr: String,
    pub database_url: String,
    pub worker_database_url: String,
    pub redis_url: String,
    pub payment_primary_provider: String,
    pub kms_provider: String,
}

/// Redacted Debug implementation prevents credentials/URLs from ever appearing in logs.
impl fmt::Debug for AppConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppConfig")
            .field("app_env", &self.app_env)
            .field("api_bind_addr", &self.api_bind_addr)
            .field("database_url", &"[REDACTED]")
            .field("worker_database_url", &"[REDACTED]")
            .field("redis_url", &"[REDACTED]")
            .field("payment_primary_provider", &self.payment_primary_provider)
            .field("kms_provider", &self.kms_provider)
            .finish()
    }
}

impl AppConfig {
    pub fn from_env() -> Result<Self, String> {
        Ok(Self {
            app_env: env::var("APP_ENV").unwrap_or_else(|_| "development".to_string()),
            api_bind_addr: env::var("API_BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_string()),
            database_url: env::var("DATABASE_URL").map_err(|_| "DATABASE_URL must be set")?,
            worker_database_url: env::var("WORKER_DATABASE_URL")
                .or_else(|_| env::var("DATABASE_URL"))
                .map_err(|_| "WORKER_DATABASE_URL or DATABASE_URL must be set")?,
            redis_url: env::var("REDIS_URL")
                .unwrap_or_else(|_| "redis://localhost:6379".to_string()),
            payment_primary_provider: env::var("PAYMENT_PRIMARY_PROVIDER")
                .unwrap_or_else(|_| "moyasar".to_string()),
            kms_provider: env::var("KMS_PROVIDER").unwrap_or_else(|_| "local_dev".to_string()),
        })
    }
}
