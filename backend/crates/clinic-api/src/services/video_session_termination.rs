//! LiveKit Video Session Clean End & Technical-Failure Abort Service (`M2-S3`):
//! - `POST /video-sessions/{id}/end` (revokes LiveKit room & disconnects participants)
//! - `POST /video-sessions/{id}/abort` (canonical lock order `appointments -> video_sessions ->
//!   encounters`, idempotent `Idempotency-Key`, cancels appointment/encounter, enqueues outbox)

use crate::{
    middleware::guards::require_roles,
    services::{realtime_events, video_sessions::load_and_authorize_scope},
    state::AppState,
};
use clinic_domain::consultations_media::{
    video::{transition_video_session_status, AbortResolutionPolicy, AbortVideoSessionRequest},
    waiting_room::{VideoSessionStatus, VideoSessionView},
};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
    outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::{appointment_repo, video_session_repo},
};
use serde_json::json;
use uuid::Uuid;

/// `POST /video-sessions/{id}/end` — Doctor cleanly ends video session & revokes LiveKit tokens.
pub async fn end_session(
    state: &AppState,
    ctx: &RequestContext,
    session_id: Uuid,
) -> Result<VideoSessionView, DomainError> {
    let role = require_roles(ctx, &[ActorRole::Doctor, ActorRole::Admin])?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let scope = load_and_authorize_scope(&mut tx, ctx, role, session_id, true).await?;
    transition_video_session_status(scope.session.status, VideoSessionStatus::Ended)?;

    let ended = video_session_repo::end_video_session(&mut tx, session_id).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "VideoSession",
        Some(session_id),
        Some(scope.patient_id),
        "Success",
        json!({ "action": "end_video_session", "duration_seconds": ended.duration_seconds }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    let _ = state
        .adapters
        .livekit
        .end_room(&ended.livekit_room_name)
        .await;
    realtime_events::publish_video_session_state_changed(
        &state.realtime,
        ended.id,
        ended.status,
        Some("Session ended by clinician"),
        None,
        Some(ctx.request_id),
    )
    .await;

    Ok(ended)
}

/// `POST /video-sessions/{id}/abort` — Doctor aborts call due to unrecoverable tech failure.
pub async fn abort_session(
    state: &AppState,
    ctx: &RequestContext,
    session_id: Uuid,
    req: AbortVideoSessionRequest,
) -> Result<VideoSessionView, DomainError> {
    let role = require_roles(ctx, &[ActorRole::Doctor, ActorRole::Admin])?;
    let actor_user_id = ctx.require_user_id()?;
    let reason = req.validate()?;
    let idem_key = ctx
        .idempotency_key
        .as_deref()
        .map(str::trim)
        .filter(|s| s.len() >= 8)
        .ok_or_else(|| {
            DomainError::validation_field(
                "Idempotency-Key",
                "IDEMPOTENCY_KEY_REQUIRED",
                "Idempotency-Key header (min 8 chars) is required when aborting a video session",
            )
        })?
        .to_string();

    let mut tx = state.db.begin_tx(ctx).await?;
    // Canonical lock order: appointments -> video_sessions -> encounters
    let appt_id = video_session_repo::lookup_appointment_id_for_session(&mut tx, session_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Video session not found".to_string()))?;
    let _appt = appointment_repo::lock_appointment_for_update(&mut tx, appt_id).await?;
    let scope = load_and_authorize_scope(&mut tx, ctx, role, session_id, true).await?;

    if scope.session.status == VideoSessionStatus::AbortedTechFail {
        let same_key = scope
            .network_quality_summary
            .get("abort_idempotency_key")
            .and_then(|v| v.as_str())
            == Some(idem_key.as_str());
        let _ = tx.rollback().await;
        return if same_key {
            Ok(scope.session)
        } else {
            Err(DomainError::IdempotencyConflict(
                "Video session was already aborted under a different idempotency key".to_string(),
            ))
        };
    }

    transition_video_session_status(scope.session.status, VideoSessionStatus::AbortedTechFail)?;
    let mut summary = scope.network_quality_summary.clone();
    if !summary.is_object() {
        summary = json!({});
    }
    if let Some(obj) = summary.as_object_mut() {
        obj.insert("abort_idempotency_key".to_string(), json!(idem_key));
        obj.insert(
            "abort_resolution_policy".to_string(),
            json!(req.resolution_policy.as_str()),
        );
    }

    let aborted = video_session_repo::abort_video_session(
        &mut tx,
        session_id,
        appt_id,
        actor_user_id,
        &reason,
        &summary,
    )
    .await?;

    enqueue_outbox(
        &mut tx,
        &NewOutboxEvent {
            clinic_id: Some(aborted.clinic_id),
            topic: topics::NOTIFICATION_DISPATCH.to_string(),
            payload: serde_json::to_value(OutboxPayloadEnvelope::v1(
                Some(ctx.request_id),
                json!({
                    "kind": "video_session_aborted",
                    "video_session_id": aborted.id,
                    "appointment_id": appt_id,
                    "patient_id": scope.patient_id,
                    "resolution_policy": req.resolution_policy.as_str(),
                    "reason": reason,
                }),
            ))
            .unwrap_or_else(|_| json!({})),
            idempotency_key: Some(format!("vs-abort-notify:{session_id}")),
        },
    )
    .await?;

    if req.resolution_policy == AbortResolutionPolicy::AutoRefund {
        enqueue_outbox(
            &mut tx,
            &NewOutboxEvent {
                clinic_id: Some(aborted.clinic_id),
                topic: topics::BILLING_PAYMENT_AUTO_REFUND_EXPIRED_HOLD.to_string(),
                payload: serde_json::to_value(OutboxPayloadEnvelope::v1(
                    Some(ctx.request_id),
                    json!({
                        "reason": "video_session_aborted_tech_fail",
                        "video_session_id": aborted.id,
                        "appointment_id": appt_id,
                    }),
                ))
                .unwrap_or_else(|_| json!({})),
                idempotency_key: Some(format!("vs-abort-refund:{session_id}")),
            },
        )
        .await?;
    }

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Warning",
        "VideoSession",
        Some(session_id),
        Some(scope.patient_id),
        "Success",
        json!({
            "action": "abort_video_session_tech_fail",
            "abort_reason": reason,
            "resolution_policy": req.resolution_policy.as_str(),
        }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    let _ = state
        .adapters
        .livekit
        .end_room(&aborted.livekit_room_name)
        .await;
    realtime_events::publish_video_session_state_changed(
        &state.realtime,
        aborted.id,
        aborted.status,
        Some(&reason),
        None,
        Some(ctx.request_id),
    )
    .await;

    Ok(aborted)
}
