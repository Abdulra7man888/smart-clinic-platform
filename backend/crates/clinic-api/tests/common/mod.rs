#![allow(dead_code)]

//! Shared PG16 (`NOBYPASSRLS`) + Redis 7 integration test harness (HTTP client + auth/Redis helpers).
//!
//! Environment variables:
//! - `TEST_DATABASE_URL`: PostgreSQL URL for `clinic_api_user` (`NOBYPASSRLS`, `app_runtime`)
//! - `TEST_WORKER_DATABASE_URL`: PostgreSQL URL for `clinic_worker_user` (`NOBYPASSRLS`, `app_worker`)
//! - `TEST_OWNER_DATABASE_URL`: PostgreSQL URL for `app_owner` (fixture setup & assertions)
//! - `TEST_REDIS_URL`: Redis 7 URL (defaults to `redis://127.0.0.1:6379`)
//! - `TEST_INTEGRATION_REQUIRED=1`: Fail loudly instead of skipping when env is unset (used in CI)

pub mod fixtures;

#[allow(unused_imports)]
pub use fixtures::ClinicFixture;

use axum::{
    body::{to_bytes, Body},
    http::{HeaderMap, Method, Request, StatusCode},
    Router,
};
use chrono::Utc;
use clinic_api::{build_router, state::AppState};
use clinic_infra::{
    config::AppConfig,
    db::{create_pg_pool, RlsDb},
    security::totp::Rfc6238TotpService,
};
use data_encoding::BASE32_NOPAD;
use serde_json::{json, Value};
use sqlx::{PgPool, Row};
use std::env;
use tower::ServiceExt;
use uuid::Uuid;

pub const TEST_PASSWORD: &str = "ClinicTest!2026#Safe";

/// Returns the 48-bit random tail of a UUIDv7 (never the timestamp prefix) so sequential
/// and concurrent tests in the same millisecond never collide on unique constraints.
pub fn unique_suffix() -> String {
    Uuid::now_v7().simple().to_string()[20..].to_string()
}

pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Value,
}

pub struct TestHarness {
    pub router: Router,
    pub state: AppState,
    pub worker_pool: PgPool,
    pub owner_pool: PgPool,
    pub redis_url: String,
}

impl TestHarness {
    pub async fn connect_if_configured() -> Option<Self> {
        let required = env::var("TEST_INTEGRATION_REQUIRED")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);

        let api_url = match env::var("TEST_DATABASE_URL") {
            Ok(v) if !v.trim().is_empty() => v,
            _ => {
                assert!(
                    !required,
                    "TEST_INTEGRATION_REQUIRED=1 but TEST_DATABASE_URL is not set"
                );
                return None;
            }
        };
        let worker_url = env::var("TEST_WORKER_DATABASE_URL").unwrap_or_else(|_| api_url.clone());
        let owner_url = env::var("TEST_OWNER_DATABASE_URL").unwrap_or_else(|_| worker_url.clone());
        let redis_url =
            env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".to_string());

        let api_pool = create_pg_pool(&api_url, 10)
            .await
            .expect("connect api_pool (NOBYPASSRLS)");
        let worker_pool = create_pg_pool(&worker_url, 5)
            .await
            .expect("connect worker_pool");
        let owner_pool = create_pg_pool(&owner_url, 5)
            .await
            .expect("connect owner_pool");

        let mut cfg = AppConfig::for_test();
        cfg.database_url = api_url;
        cfg.worker_database_url = worker_url;
        cfg.redis_url = redis_url.clone();

        let state = AppState::from_config(RlsDb::new(api_pool), cfg)
            .await
            .expect("build AppState from live test config");
        let router = build_router(state.clone());

        Some(Self {
            router,
            state,
            worker_pool,
            owner_pool,
            redis_url,
        })
    }

    pub async fn request(
        &self,
        method: Method,
        uri: &str,
        bearer: Option<&str>,
        extra_headers: &[(&str, &str)],
        body: Option<Value>,
    ) -> TestResponse {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(tok) = bearer {
            builder = builder.header("Authorization", format!("Bearer {tok}"));
        }
        for (k, v) in extra_headers {
            builder = builder.header(*k, *v);
        }
        let req = if let Some(json_body) = body {
            builder = builder.header("Content-Type", "application/json");
            builder
                .body(Body::from(json_body.to_string()))
                .expect("build JSON request")
        } else {
            builder.body(Body::empty()).expect("build empty request")
        };

        let resp = self
            .router
            .clone()
            .oneshot(req)
            .await
            .expect("oneshot router response");
        let status = resp.status();
        let headers = resp.headers().clone();
        let bytes = to_bytes(resp.into_body(), 4 * 1024 * 1024)
            .await
            .expect("read response body");
        let parsed = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
        };

        TestResponse {
            status,
            headers,
            body: parsed,
        }
    }

    pub async fn login(&self, identifier: &str, password: &str) -> Value {
        let resp = self
            .request(
                Method::POST,
                "/api/v1/auth/login",
                None,
                &[],
                Some(json!({ "identifier": identifier, "password": password })),
            )
            .await;
        assert_eq!(
            resp.status,
            StatusCode::OK,
            "login failed for {identifier}: {}",
            resp.body
        );
        resp.body
    }

    pub async fn read_outbox_otp(&self, verification_id: Uuid) -> String {
        let key = format!("otp:{verification_id}");
        let row = sqlx::query("SELECT payload FROM outbox_events WHERE idempotency_key = $1")
            .bind(&key)
            .fetch_one(&self.worker_pool)
            .await
            .expect("fetch OTP outbox event");
        let payload: Value = row.get("payload");
        payload["data"]["otp_code"]
            .as_str()
            .expect("otp_code in outbox payload")
            .to_string()
    }

    pub async fn register_and_verify_patient(
        &self,
        email: Option<&str>,
        phone: Option<&str>,
        full_name: &str,
    ) -> Value {
        let reg = self
            .request(
                Method::POST,
                "/api/v1/auth/register",
                None,
                &[],
                Some(json!({
                    "email": email,
                    "phone": phone,
                    "password": TEST_PASSWORD,
                    "full_name": full_name,
                    "preferred_locale": "en",
                    "preferred_timezone": "Asia/Riyadh"
                })),
            )
            .await;
        assert_eq!(
            reg.status,
            StatusCode::CREATED,
            "register failed: {}",
            reg.body
        );
        let verification_id = Uuid::parse_str(
            reg.body["verification_id"]
                .as_str()
                .expect("verification_id"),
        )
        .expect("uuid");
        let otp_code = self.read_outbox_otp(verification_id).await;
        let verify = self
            .request(
                Method::POST,
                "/api/v1/auth/otp/verify",
                None,
                &[],
                Some(json!({
                    "verification_id": verification_id,
                    "code": otp_code,
                    "purpose": "SignupOTP"
                })),
            )
            .await;
        assert_eq!(
            verify.status,
            StatusCode::OK,
            "verify_otp failed: {}",
            verify.body
        );
        verify.body
    }

    pub async fn sign_all_pending_consents(&self, token: &str, patient_id: Uuid) {
        let pending = self
            .request(
                Method::GET,
                "/api/v1/consents/pending",
                Some(token),
                &[],
                None,
            )
            .await;
        assert_eq!(pending.status, StatusCode::OK);
        if let Some(templates) = pending.body["pending_templates"].as_array() {
            for tpl in templates {
                let tpl_id = tpl["id"].as_str().expect("template id");
                let signed = self
                    .request(
                        Method::POST,
                        "/api/v1/consents/records",
                        Some(token),
                        &[],
                        Some(json!({
                            "patient_id": patient_id,
                            "consent_template_id": tpl_id,
                            "accepted": true
                        })),
                    )
                    .await;
                assert_eq!(
                    signed.status,
                    StatusCode::CREATED,
                    "sign consent failed: {}",
                    signed.body
                );
            }
        }
    }

    pub fn totp_code_from_uri(otpauth_uri: &str) -> String {
        let secret_b32 = otpauth_uri
            .split("secret=")
            .nth(1)
            .and_then(|rest| rest.split('&').next())
            .expect("secret query param in otpauth_uri");
        let secret_bytes = BASE32_NOPAD
            .decode(secret_b32.as_bytes())
            .expect("decode base32 totp secret");
        let counter = (Utc::now().timestamp().max(0) as u64) / 30;
        Rfc6238TotpService::compute_code(&secret_bytes, counter)
    }

    pub async fn redis_get(&self, key: &str) -> Option<String> {
        let client = redis::Client::open(self.redis_url.as_str()).expect("open redis client");
        let mut conn = client
            .get_multiplexed_async_connection()
            .await
            .expect("connect redis");
        redis::cmd("GET")
            .arg(key)
            .query_async(&mut conn)
            .await
            .expect("redis GET")
    }

    pub async fn drain_outbox_until_settled(&self) {
        for _ in 0..5 {
            clinic_worker::jobs::drain_outbox_batch(
                &self.worker_pool,
                &self.state.adapters,
                &self.state.config,
            )
            .await;
            let pending: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM outbox_events WHERE status IN ('Pending', 'Processing')",
            )
            .fetch_one(&self.worker_pool)
            .await
            .unwrap_or(0);
            if pending == 0 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
    }
}
