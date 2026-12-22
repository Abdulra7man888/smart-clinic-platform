//! Multi-Party Guest Invite & Public Guest Join Service (`SCR-031 -> SCR-006`, `M2-S3`):
//! - `POST /video-sessions/{id}/participants/invite`
//! - `GET /public/guest-invites/{token}`
//! - `POST /public/guest-invites/{token}/join`

use crate::{
    middleware::guards::require_roles,
    services::{
        realtime_events,
        video_sessions::{ensure_session_not_terminal, load_and_authorize_scope},
    },
    state::AppState,
};
use chrono::{Duration, Utc};
use clinic_domain::consultations_media::{
    video::{
        guest_privacy_notices, is_video_session_terminal, AcceptGuestInviteRequest,
        GuestInviteInfoView, InviteParticipantRequest, InviteParticipantResponse,
        MAX_LIVEKIT_TOKEN_TTL_SECONDS,
    },
    waiting_room::LiveKitJoinCredentialsView,
};
use clinic_domain::shared::{
    auth::{ActorRole, GuestSessionClaims, RequestContext},
    error::DomainError,
    outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::{video_chat_participants_repo, video_session_repo},
};
use data_encoding::BASE64URL_NOPAD;
use rand::RngCore;
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// `POST /video-sessions/{id}/participants/invite` — Doctor invites Specialist/Interpreter/Caregiver.
pub async fn invite_participant(
    state: &AppState,
    ctx: &RequestContext,
    session_id: Uuid,
    req: InviteParticipantRequest,
) -> Result<InviteParticipantResponse, DomainError> {
    let role = require_roles(ctx, &[ActorRole::Doctor, ActorRole::Admin])?;
    let inviter_user_id = ctx.require_user_id()?;
    let (display_name, ttl_minutes) = req.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let scope = load_and_authorize_scope(&mut tx, ctx, role, session_id, false).await?;
    ensure_session_not_terminal(&scope.session)?;

    let mut raw_bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut raw_bytes);
    let raw_token = BASE64URL_NOPAD.encode(&raw_bytes);
    let token_hash = hash_invite_token(&raw_token);
    let expires_at = Utc::now() + Duration::minutes(ttl_minutes);
    let participant_id = Uuid::now_v7();

    let participant = video_chat_participants_repo::insert_guest_invite_participant(
        &mut tx,
        participant_id,
        scope.session.clinic_id,
        session_id,
        req.participant_role,
        &display_name,
        &token_hash,
        expires_at,
        inviter_user_id,
    )
    .await?;

    let invite_url = format!("{}/guest-join/{raw_token}", state.config.web_app_url);

    if req.invitee_email.is_some() || req.invitee_phone.is_some() {
        let outbox = NewOutboxEvent {
            clinic_id: Some(scope.session.clinic_id),
            topic: topics::NOTIFICATION_DISPATCH.to_string(),
            payload: serde_json::to_value(OutboxPayloadEnvelope::v1(
                Some(ctx.request_id),
                json!({
                    "kind": "guest_video_invite",
                    "video_session_id": session_id,
                    "participant_id": participant.id,
                    "participant_role": participant.participant_role.as_pg_str(),
                    "display_name": display_name,
                    "invitee_email": req.invitee_email,
                    "invitee_phone": req.invitee_phone,
                    "invite_url": invite_url,
                    "expires_at": expires_at.to_rfc3339(),
                }),
            ))
            .unwrap_or_else(|_| json!({})),
            idempotency_key: Some(format!("guest-invite:{}", participant.id)),
        };
        enqueue_outbox(&mut tx, &outbox).await?;
    }

    emit_audit_log(
        &mut tx,
        ctx,
        "PHICreate",
        "Info",
        "SessionParticipant",
        Some(participant.id),
        Some(scope.patient_id),
        "Success",
        json!({
            "action": "invite_multi_party_participant",
            "video_session_id": session_id,
            "participant_role": participant.participant_role.as_pg_str(),
            "expires_at": expires_at.to_rfc3339(),
        }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    realtime_events::publish_session_participant_updated(
        &state.realtime,
        &participant,
        "Invited",
        Some(ctx.request_id),
    )
    .await;

    Ok(InviteParticipantResponse {
        participant,
        invite_url,
        expires_at,
    })
}

/// `GET /public/guest-invites/{token}` — Inspect scoped guest invite without exposing PHI (`SCR-006`).
pub async fn inspect_guest_invite(
    state: &AppState,
    raw_token: &str,
) -> Result<GuestInviteInfoView, DomainError> {
    let token_hash = hash_invite_token(raw_token.trim());
    let mut tx = state.db.begin_public_tx().await?;
    let resolved = video_chat_participants_repo::resolve_guest_invite_by_hash(&mut tx, &token_hash)
        .await?
        .ok_or_else(|| DomainError::NotFound("Guest invite token not found".to_string()))?;
    let _ = tx.rollback().await;

    let expires_at = ensure_invite_active(&resolved)?;
    let (notice_en, notice_ar) =
        guest_privacy_notices(&resolved.clinic_name, resolved.participant_role);

    Ok(GuestInviteInfoView {
        video_session_id: resolved.video_session_id,
        participant_role: resolved.participant_role,
        clinic_name: resolved.clinic_name,
        doctor_display_name: resolved.doctor_display_name,
        privacy_notice_markdown: notice_en,
        privacy_notice_markdown_ar: notice_ar,
        expires_at,
    })
}

/// `POST /public/guest-invites/{token}/join` — Accept privacy notice & mint scoped LiveKit + WS Guest JWTs.
pub async fn accept_guest_invite(
    state: &AppState,
    ctx: &RequestContext,
    raw_token: &str,
    req: AcceptGuestInviteRequest,
) -> Result<LiveKitJoinCredentialsView, DomainError> {
    let display_name = req.validate()?;
    let token_hash = hash_invite_token(raw_token.trim());

    let mut pub_tx = state.db.begin_public_tx().await?;
    let resolved =
        video_chat_participants_repo::resolve_guest_invite_by_hash(&mut pub_tx, &token_hash)
            .await?
            .ok_or_else(|| DomainError::NotFound("Guest invite token not found".to_string()))?;
    let _ = pub_tx.rollback().await;

    let expires_at = ensure_invite_active(&resolved)?;

    // Open strictly scoped Guest RLS transaction bound to this single video session
    let guest_ctx = RequestContext {
        request_id: ctx.request_id,
        clinic_id: Some(resolved.clinic_id),
        clinic_ids: vec![resolved.clinic_id],
        role: Some(ActorRole::Guest),
        video_session_id: Some(resolved.video_session_id),
        participant_id: Some(resolved.participant_id),
        ip_address: ctx.ip_address.clone(),
        user_agent: ctx.user_agent.clone(),
        ..Default::default()
    };

    let mut tx = state.db.begin_tx(&guest_ctx).await?;
    let session = video_session_repo::get_video_session_raw(&mut tx, resolved.video_session_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Video session not found".to_string()))?;
    if is_video_session_terminal(session.status) {
        let _ = tx.rollback().await;
        return Err(DomainError::Gone(
            "This telemedicine session has already ended".to_string(),
        ));
    }

    let participant = video_chat_participants_repo::mark_guest_joined(
        &mut tx,
        resolved.participant_id,
        &display_name,
        req.connection_mode,
    )
    .await?;

    let now = Utc::now();
    let livekit_token = state.adapters.livekit.mint_room_token(
        &session.livekit_room_name,
        &participant.livekit_identity,
        &participant.display_name,
        true,
        MAX_LIVEKIT_TOKEN_TTL_SECONDS,
    )?;

    let remaining_invite_secs = (expires_at - now).num_seconds().clamp(300, 3_600);
    let guest_claims = GuestSessionClaims {
        sub: participant.id,
        jti: Uuid::now_v7(),
        iss: state.tokens.issuer().to_string(),
        iat: now.timestamp(),
        exp: now.timestamp() + remaining_invite_secs,
        role: ActorRole::Guest,
        purpose: "guest_video_session".to_string(),
        clinic_id: resolved.clinic_id,
        video_session_id: resolved.video_session_id,
        participant_id: participant.id,
        participant_role: participant.participant_role.as_pg_str().to_string(),
        display_name: participant.display_name.clone(),
    };
    let guest_ws_token = state.tokens.mint_guest_session_token(&guest_claims)?;

    emit_audit_log(
        &mut tx,
        &guest_ctx,
        "AuthLogin",
        "Info",
        "SessionParticipant",
        Some(participant.id),
        None,
        "Success",
        json!({
            "action": "guest_joined_video_session",
            "video_session_id": resolved.video_session_id,
            "participant_role": participant.participant_role.as_pg_str(),
            "connection_mode": participant.connection_mode.as_pg_str(),
        }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    realtime_events::publish_session_participant_updated(
        &state.realtime,
        &participant,
        "Joined",
        Some(ctx.request_id),
    )
    .await;

    Ok(LiveKitJoinCredentialsView {
        video_session_id: session.id,
        livekit_url: state.config.livekit_url.clone(),
        livekit_room_name: session.livekit_room_name,
        livekit_token,
        guest_ws_token: Some(guest_ws_token),
        token_expires_at: now + Duration::seconds(MAX_LIVEKIT_TOKEN_TTL_SECONDS as i64),
        participant_id: participant.id,
    })
}

fn ensure_invite_active(
    resolved: &video_chat_participants_repo::ResolvedGuestInviteRow,
) -> Result<chrono::DateTime<Utc>, DomainError> {
    if is_video_session_terminal(resolved.session_status) {
        return Err(DomainError::Gone(
            "This consultation session has already ended".to_string(),
        ));
    }
    let expires_at = resolved.invite_expires_at.ok_or_else(|| {
        DomainError::Gone("This guest invite link is no longer valid".to_string())
    })?;
    if expires_at <= Utc::now() {
        return Err(DomainError::Gone(
            "This guest invite link has expired".to_string(),
        ));
    }
    Ok(expires_at)
}

pub(crate) fn hash_invite_token(raw_token: &str) -> String {
    hex::encode(Sha256::digest(raw_token.as_bytes()))
}
