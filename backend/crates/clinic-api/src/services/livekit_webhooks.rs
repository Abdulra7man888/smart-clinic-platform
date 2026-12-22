//! Signed LiveKit SFU Webhook Ingestion Service (`POST /webhooks/livekit`, `M2-S3`).
//! Verifies LiveKit HS256 `Authorization` JWT + SHA-256 request body hash, deduplicates
//! `event.id` in O(1) via Redis/CacheStore, synchronizes `video_sessions` & `session_participants`
//! under strict per-clinic RLS, and broadcasts post-commit `/ws/v1` events.

use crate::{services::realtime_events, state::AppState};
use clinic_domain::consultations_media::{
    video::{
        is_video_session_terminal, parse_clinic_id_from_room_name, LiveKitWebhookAck,
        LiveKitWebhookPayload,
    },
    waiting_room::VideoSessionStatus,
};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
};
use clinic_infra::repos::{video_chat_participants_repo, video_session_repo};
use serde_json::Value;
use tracing::{debug, warn};
use uuid::Uuid;

const WEBHOOK_DEDUP_TTL_SECONDS: u64 = 86_400;

/// `POST /webhooks/livekit` — Idempotent, signature-verified LiveKit SFU webhook handler.
pub async fn ingest_livekit_webhook(
    state: &AppState,
    ctx: &RequestContext,
    authorization_header: Option<&str>,
    raw_body: &[u8],
) -> Result<LiveKitWebhookAck, DomainError> {
    let auth_hdr = authorization_header.ok_or_else(|| {
        DomainError::Unauthorized("Missing Authorization header on LiveKit webhook".to_string())
    })?;
    state
        .adapters
        .livekit
        .verify_webhook_token(auth_hdr, raw_body)?;

    let payload: LiveKitWebhookPayload = serde_json::from_slice(raw_body).map_err(|_| {
        DomainError::Validation("Malformed LiveKit webhook JSON payload".to_string())
    })?;

    if payload.id.trim().is_empty() {
        return Err(DomainError::validation_field(
            "id",
            "WEBHOOK_ID_REQUIRED",
            "LiveKit webhook event id is required",
        ));
    }

    if !matches!(
        payload.event.as_str(),
        "room_started"
            | "room_finished"
            | "participant_joined"
            | "participant_left"
            | "egress_started"
            | "egress_ended"
    ) {
        return Err(DomainError::validation_field(
            "event",
            "UNSUPPORTED_LIVEKIT_EVENT",
            "Unsupported LiveKit webhook event type",
        ));
    }

    // O(1) idempotency guard for duplicate webhook deliveries
    let dedup_key = format!("lk_wh:{}", payload.id.trim());
    if state.cache.get_string(&dedup_key).await.is_some() {
        debug!(event_id = %payload.id, event = %payload.event, "duplicate livekit webhook ignored");
        return Ok(LiveKitWebhookAck { received: true });
    }

    let room_name = extract_room_name(&payload);
    let clinic_id = room_name
        .as_deref()
        .and_then(parse_clinic_id_from_room_name)
        .or_else(|| extract_clinic_id_from_metadata(&payload));

    let (Some(room_name), Some(clinic_id)) = (room_name, clinic_id) else {
        warn!(event_id = %payload.id, event = %payload.event, "livekit webhook missing recognizable clinic room name");
        state
            .cache
            .set_string(&dedup_key, "1".to_string(), WEBHOOK_DEDUP_TTL_SECONDS)
            .await;
        return Ok(LiveKitWebhookAck { received: true });
    };

    let tenant_ctx = RequestContext {
        request_id: ctx.request_id,
        clinic_id: Some(clinic_id),
        clinic_ids: vec![clinic_id],
        role: Some(ActorRole::Admin),
        ..Default::default()
    };

    let mut tx = state.db.begin_tx(&tenant_ctx).await?;
    let Some(session) =
        video_session_repo::find_session_by_room_name_for_update(&mut tx, &room_name).await?
    else {
        let _ = tx.rollback().await;
        state
            .cache
            .set_string(&dedup_key, "1".to_string(), WEBHOOK_DEDUP_TTL_SECONDS)
            .await;
        return Ok(LiveKitWebhookAck { received: true });
    };

    let mut state_broadcast: Option<(Uuid, VideoSessionStatus, Option<&'static str>)> = None;
    let mut participant_broadcast: Option<(
        clinic_domain::consultations_media::video::SessionParticipantView,
        &'static str,
    )> = None;

    match payload.event.as_str() {
        "room_started" => {
            if !is_video_session_terminal(session.status) {
                let sid = payload
                    .room
                    .as_ref()
                    .and_then(|r| r.get("sid"))
                    .and_then(Value::as_str);
                let updated =
                    video_session_repo::apply_webhook_room_started(&mut tx, session.id, sid)
                        .await?;
                if updated.status != session.status {
                    state_broadcast = Some((updated.id, updated.status, None));
                }
            }
        }
        "room_finished" => {
            if !is_video_session_terminal(session.status) {
                let ended = video_session_repo::end_video_session(&mut tx, session.id).await?;
                state_broadcast = Some((ended.id, ended.status, Some("LiveKit room finished")));
            }
        }
        "participant_joined" | "participant_left" => {
            let joined = payload.event == "participant_joined";
            if let Some(identity) = payload
                .participant
                .as_ref()
                .and_then(|p| p.get("identity"))
                .and_then(Value::as_str)
            {
                if let Some(part) =
                    video_chat_participants_repo::apply_webhook_participant_presence(
                        &mut tx, session.id, identity, joined,
                    )
                    .await?
                {
                    participant_broadcast = Some((part, if joined { "Joined" } else { "Left" }));
                }
            }
        }
        "egress_ended" => {
            if let Some(key) = extract_egress_storage_key(&payload) {
                video_session_repo::apply_webhook_egress_storage_key(&mut tx, session.id, &key)
                    .await?;
            }
        }
        "egress_started" => {
            debug!(session_id = %session.id, "livekit recording egress started");
        }
        _ => {}
    }

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    state
        .cache
        .set_string(&dedup_key, "1".to_string(), WEBHOOK_DEDUP_TTL_SECONDS)
        .await;

    let corr = Some(ctx.request_id);
    if let Some((sid, st, reason)) = state_broadcast {
        realtime_events::publish_video_session_state_changed(
            &state.realtime,
            sid,
            st,
            reason,
            None,
            corr,
        )
        .await;
    }
    if let Some((part, kind)) = participant_broadcast {
        realtime_events::publish_session_participant_updated(&state.realtime, &part, kind, corr)
            .await;
    }

    Ok(LiveKitWebhookAck { received: true })
}

fn extract_room_name(payload: &LiveKitWebhookPayload) -> Option<String> {
    payload
        .room
        .as_ref()
        .and_then(|r| r.get("name"))
        .and_then(Value::as_str)
        .or_else(|| {
            payload
                .egress_info
                .as_ref()
                .and_then(|e| e.get("roomName").or_else(|| e.get("room_name")))
                .and_then(Value::as_str)
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn extract_clinic_id_from_metadata(payload: &LiveKitWebhookPayload) -> Option<Uuid> {
    let meta = payload
        .room
        .as_ref()
        .and_then(|r| r.get("metadata"))
        .and_then(Value::as_str)?;
    let parsed: Value = serde_json::from_str(meta).ok()?;
    parsed
        .get("clinic_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
}

fn extract_egress_storage_key(payload: &LiveKitWebhookPayload) -> Option<String> {
    let eg = payload.egress_info.as_ref()?;
    eg.get("file")
        .and_then(|f| f.get("location").or_else(|| f.get("filename")))
        .and_then(Value::as_str)
        .or_else(|| {
            eg.get("fileResults")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(|f| f.get("location").or_else(|| f.get("filename")))
                .and_then(Value::as_str)
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
