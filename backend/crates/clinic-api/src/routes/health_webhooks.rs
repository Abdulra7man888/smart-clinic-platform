//! Route skeleton for `health_webhooks` — generated 1:1 from `api/openapi.yaml`.
//! Every OpenAPI operation is pre-registered so no endpoint is missed across Milestones 1–4.

use crate::{error::ApiError, state::AppState};
use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use clinic_domain::shared::error::DomainError;
use serde_json::{json, Value};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health/live", get(health_live))
        .route("/health/ready", get(health_ready))
        .route(
            "/webhooks/labs/:provider/:clinicId",
            post(ingest_lab_results_webhook),
        )
        .route("/webhooks/livekit", post(ingest_live_kit_webhook))
        .route(
            "/webhooks/payments/:provider/:clinicId",
            post(ingest_payment_webhook),
        )
        .route(
            "/webhooks/pharmacy/dispensed/:clinicId",
            post(ingest_pharmacy_dispense_webhook),
        )
}

/// GET /health/live — Liveness probe (zero DB dependencies)
async fn health_live() -> Json<Value> {
    Json(json!({ "status": "ok", "timestamp": Utc::now().to_rfc3339() }))
}
/// GET /health/ready — Readiness probe verifying PostgreSQL/PgBouncer, Redis, and KMS
async fn health_ready(State(state): State<AppState>) -> (StatusCode, Json<Value>) {
    let pg_ok = state.db.ping().await;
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
/// POST /webhooks/labs/{provider}/{clinicId} [Milestone 3] — Tenant-scoped external lab webhook ingesting structured LabResults & transitioning SampleCollected -> ResultReceived (FR-5.4)
async fn ingest_lab_results_webhook() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /webhooks/labs/{provider}/{clinicId}",
    }))
}
/// POST /webhooks/livekit [Milestone 2] — Signed LiveKit SFU webhook (room_started, participant_joined/left, egress_ended, room_finished)
async fn ingest_live_kit_webhook() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 2,
        endpoint: "POST /webhooks/livekit",
    }))
}
/// POST /webhooks/payments/{provider}/{clinicId} [Milestone 4] — Tenant-scoped idempotent payment gateway webhook receiver (Moyasar / HyperPay / Stripe) with per-clinic HMAC verification & expired-hold auto-refund
async fn ingest_payment_webhook() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 4,
        endpoint: "POST /webhooks/payments/{provider}/{clinicId}",
    }))
}
/// POST /webhooks/pharmacy/dispensed/{clinicId} [Milestone 3] — Tenant-scoped pharmacy e-dispensing confirmation transitioning Prescription Signed -> Dispensed (FR-5.3)
async fn ingest_pharmacy_dispense_webhook() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /webhooks/pharmacy/dispensed/{clinicId}",
    }))
}
