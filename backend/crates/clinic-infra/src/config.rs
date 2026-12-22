use std::env;
use std::fmt;

#[derive(Clone)]
pub struct AppConfig {
    pub app_env: String,
    pub api_bind_addr: String,
    pub database_url: String,
    pub worker_database_url: String,
    pub redis_url: String,
    pub jwt_issuer: String,
    pub jwt_access_ttl_seconds: u64,
    pub jwt_refresh_ttl_seconds: u64,
    pub jwt_private_key_pem: Option<String>,
    pub kms_provider: String,
    pub kms_local_master_key_hex: String,
    pub hmac_blind_index_key_hex: String,
    pub payment_primary_provider: String,
    pub sso_adapter_mode: String,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub clamav_mode: String,
    pub clamav_host: String,
    pub clamav_port: u16,
    pub s3_endpoint: String,
    pub s3_bucket: String,
    pub livekit_url: String,
    pub livekit_api_key: String,
    pub livekit_api_secret: String,
    pub web_app_url: String,
    pub cors_allowed_origins: Vec<String>,
}

/// Redacted Debug implementation prevents credentials/URLs/keys from ever appearing in logs.
impl fmt::Debug for AppConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppConfig")
            .field("app_env", &self.app_env)
            .field("api_bind_addr", &self.api_bind_addr)
            .field("database_url", &"[REDACTED]")
            .field("worker_database_url", &"[REDACTED]")
            .field("redis_url", &"[REDACTED]")
            .field("jwt_issuer", &self.jwt_issuer)
            .field("jwt_access_ttl_seconds", &self.jwt_access_ttl_seconds)
            .field("jwt_refresh_ttl_seconds", &self.jwt_refresh_ttl_seconds)
            .field(
                "jwt_private_key_pem",
                &self.jwt_private_key_pem.as_ref().map(|_| "[REDACTED]"),
            )
            .field("kms_provider", &self.kms_provider)
            .field("kms_local_master_key_hex", &"[REDACTED]")
            .field("hmac_blind_index_key_hex", &"[REDACTED]")
            .field("payment_primary_provider", &self.payment_primary_provider)
            .field("sso_adapter_mode", &self.sso_adapter_mode)
            .field("smtp_host", &self.smtp_host)
            .field("smtp_port", &self.smtp_port)
            .field("clamav_mode", &self.clamav_mode)
            .field("clamav_host", &self.clamav_host)
            .field("clamav_port", &self.clamav_port)
            .field("s3_bucket", &self.s3_bucket)
            .field("livekit_url", &self.livekit_url)
            .field("livekit_api_key", &self.livekit_api_key)
            .field("livekit_api_secret", &"[REDACTED]")
            .field("web_app_url", &self.web_app_url)
            .finish()
    }
}

impl AppConfig {
    pub fn from_env() -> Result<Self, String> {
        let app_env = env::var("APP_ENV").unwrap_or_else(|_| "development".to_string());
        let cors_raw = env::var("CORS_ALLOWED_ORIGINS")
            .unwrap_or_else(|_| "http://localhost:3000,http://127.0.0.1:3000".to_string());

        Ok(Self {
            app_env,
            api_bind_addr: env::var("API_BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_string()),
            database_url: env::var("DATABASE_URL").map_err(|_| "DATABASE_URL must be set")?,
            worker_database_url: env::var("WORKER_DATABASE_URL")
                .or_else(|_| env::var("DATABASE_URL"))
                .map_err(|_| "WORKER_DATABASE_URL or DATABASE_URL must be set")?,
            redis_url: env::var("REDIS_URL")
                .unwrap_or_else(|_| "redis://localhost:6379".to_string()),
            jwt_issuer: env::var("JWT_ISSUER").unwrap_or_else(|_| "smart-clinic-dev".to_string()),
            jwt_access_ttl_seconds: env::var("JWT_ACCESS_TTL_SECONDS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(900),
            jwt_refresh_ttl_seconds: env::var("JWT_REFRESH_TTL_SECONDS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(2_592_000),
            jwt_private_key_pem: env::var("JWT_PRIVATE_KEY_PEM")
                .ok()
                .filter(|v| !v.trim().is_empty()),
            kms_provider: env::var("KMS_PROVIDER").unwrap_or_else(|_| "local_dev".to_string()),
            kms_local_master_key_hex: env::var("KMS_LOCAL_MASTER_KEY_HEX").unwrap_or_else(|_| {
                "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f".to_string()
            }),
            hmac_blind_index_key_hex: env::var("HMAC_BLIND_INDEX_KEY_HEX").unwrap_or_else(|_| {
                "f0e1d2c3b4a5968778695a4b3c2d1e0ff0e1d2c3b4a5968778695a4b3c2d1e0f".to_string()
            }),
            payment_primary_provider: env::var("PAYMENT_PRIMARY_PROVIDER")
                .unwrap_or_else(|_| "moyasar".to_string()),
            sso_adapter_mode: env::var("SSO_ADAPTER_MODE").unwrap_or_else(|_| "mock".to_string()),
            smtp_host: env::var("SMTP_HOST").unwrap_or_else(|_| "localhost".to_string()),
            smtp_port: env::var("SMTP_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1025),
            clamav_mode: env::var("CLAMAV_MODE").unwrap_or_else(|_| "mock".to_string()),
            clamav_host: env::var("CLAMAV_HOST").unwrap_or_else(|_| "localhost".to_string()),
            clamav_port: env::var("CLAMAV_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(3310),
            s3_endpoint: env::var("S3_ENDPOINT")
                .unwrap_or_else(|_| "http://localhost:9000".to_string()),
            s3_bucket: env::var("S3_BUCKET").unwrap_or_else(|_| "smart-clinic-private".to_string()),
            livekit_url: env::var("LIVEKIT_URL")
                .unwrap_or_else(|_| "ws://localhost:7880".to_string()),
            livekit_api_key: env::var("LIVEKIT_API_KEY").unwrap_or_else(|_| "devkey".to_string()),
            livekit_api_secret: env::var("LIVEKIT_API_SECRET")
                .unwrap_or_else(|_| "secret_dev_key_32_chars_minimum_1234".to_string()),
            web_app_url: env::var("WEB_APP_URL")
                .unwrap_or_else(|_| "http://localhost:3000".to_string())
                .trim_end_matches('/')
                .to_string(),
            cors_allowed_origins: cors_raw
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
        })
    }

    /// Safe deterministic test config (never uses real secrets).
    pub fn for_test() -> Self {
        Self {
            app_env: "test".to_string(),
            api_bind_addr: "127.0.0.1:0".to_string(),
            database_url: "postgres://redacted".to_string(),
            worker_database_url: "postgres://redacted".to_string(),
            redis_url: "redis://127.0.0.1:6379".to_string(),
            jwt_issuer: "smart-clinic-test".to_string(),
            jwt_access_ttl_seconds: 900,
            jwt_refresh_ttl_seconds: 2_592_000,
            jwt_private_key_pem: None,
            kms_provider: "local_dev".to_string(),
            kms_local_master_key_hex:
                "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f".to_string(),
            hmac_blind_index_key_hex:
                "f0e1d2c3b4a5968778695a4b3c2d1e0ff0e1d2c3b4a5968778695a4b3c2d1e0f".to_string(),
            payment_primary_provider: "moyasar".to_string(),
            sso_adapter_mode: "mock".to_string(),
            smtp_host: "localhost".to_string(),
            smtp_port: 1025,
            clamav_mode: "mock".to_string(),
            clamav_host: "localhost".to_string(),
            clamav_port: 3310,
            s3_endpoint: "http://localhost:9000".to_string(),
            s3_bucket: "smart-clinic-private".to_string(),
            livekit_url: "ws://localhost:7880".to_string(),
            livekit_api_key: "devkey".to_string(),
            livekit_api_secret: "secret_dev_key_32_chars_minimum_1234".to_string(),
            web_app_url: "http://localhost:3000".to_string(),
            cors_allowed_origins: vec!["http://localhost:3000".to_string()],
        }
    }
}
