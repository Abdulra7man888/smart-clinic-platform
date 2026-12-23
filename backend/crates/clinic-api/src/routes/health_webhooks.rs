//! Route handlers for `health_webhooks` — aligned 1:1 with `api/openapi.yaml`.

use crate::{
    error::ApiError,
    middleware::auth::PublicContext,
    services::{billing_payments, labs_results, livekit_webhooks, prescriptions_fulfillment},
    state::AppState,
};
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use clinic_domain::{
    billing_insurance::ledger::PaymentWebhookAck,
    consultations_media::video::LiveKitWebhookAck,
    ehr_clinical::chart::{LabOrderView, PrescriptionView},
};
use serde_json::{json, Value};
use uuid::Uuid;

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

/// GET /health/ready — Readiness probe verifying PostgreSQL/PgBouncer, Redis, and KMS AEAD
async fn health_ready(State(state): State<AppState>) -> (StatusCode, Json<Value>) {
    let pg_ok = state.db.ping().await;
    let redis_ok = state.cache.is_healthy().await;
    let kms_ok = state
        .adapters
        .cipher
        .encrypt(b"health_probe", 1)
        .and_then(|ct| state.adapters.cipher.decrypt(&ct, 1))
        .map(|pt| pt == b"health_probe")
        .unwrap_or(false);

    // Per Decision D5: PG + KMS are mandatory for readiness; Redis degradation is reported cleanly.
    let status = if pg_ok && kms_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        status,
        Json(json!({
            "status": if pg_ok && kms_ok && redis_ok { "ready" } else if pg_ok && kms_ok { "degraded_cache" } else { "degraded" },
            "checks": {
                "postgres": if pg_ok { "ok" } else { "degraded" },
                "redis": if redis_ok { "ok" } else { "degraded" },
                "kms": if kms_ok { "ok" } else { "degraded" }
            }
        })),
    )
}

/// POST /webhooks/labs/{provider}/{clinicId} — Signed external lab results webhook (FR-5.4)
async fn ingest_lab_results_webhook(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Path((provider, clinic_id)): Path<(String, Uuid)>,
    headers: HeaderMap,
    raw_body: Bytes,
) -> Result<Json<LabOrderView>, ApiError> {
    let signature = headers
        .get("X-Webhook-Signature")
        .or_else(|| headers.get("X-Lab-Signature"))
        .and_then(|v| v.to_str().ok());
    let order = labs_results::ingest_lab_results_webhook(
        &state, &ctx, &provider, clinic_id, signature, &raw_body,
    )
    .await
    .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(order))
}

/// POST /webhooks/livekit — Signed LiveKit SFU webhook (room_started, participant_joined/left, egress_ended, room_finished)
async fn ingest_live_kit_webhook(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    headers: HeaderMap,
    raw_body: Bytes,
) -> Result<Json<LiveKitWebhookAck>, ApiError> {
    let auth_header = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    let ack = livekit_webhooks::ingest_livekit_webhook(&state, &ctx, auth_header, &raw_body)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ack))
}

/// POST /webhooks/payments/{provider}/{clinicId} — Tenant-scoped idempotent payment webhook receiver
async fn ingest_payment_webhook(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Path((provider, clinic_id)): Path<(String, Uuid)>,
    headers: HeaderMap,
    raw_body: Bytes,
) -> Result<Json<PaymentWebhookAck>, ApiError> {
    let signature = headers
        .get("X-Webhook-Signature")
        .or_else(|| headers.get("X-Moyasar-Signature"))
        .or_else(|| headers.get("X-Signature"))
        .and_then(|v| v.to_str().ok());
    let ack = billing_payments::ingest_payment_webhook(
        &state, &ctx, &provider, clinic_id, signature, &raw_body,
    )
    .await
    .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ack))
}

/// POST /webhooks/pharmacy/dispensed/{clinicId} — Signed external pharmacy dispense webhook (FR-5.3)
async fn ingest_pharmacy_dispense_webhook(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Path(clinic_id): Path<Uuid>,
    headers: HeaderMap,
    raw_body: Bytes,
) -> Result<Json<PrescriptionView>, ApiError> {
    let signature = headers
        .get("X-Pharmacy-Signature")
        .and_then(|v| v.to_str().ok());
    let rx = prescriptions_fulfillment::ingest_pharmacy_dispense_webhook(
        &state, &ctx, clinic_id, signature, &raw_body,
    )
    .await
    .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(rx))
}
