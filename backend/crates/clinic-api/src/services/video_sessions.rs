//! LiveKit Video/Audio Session Service (`M2-S3`):
//! - Short-lived (`<= 15m`) DTLS-SRTP LiveKit token minting & refresh
//! - Video <-> AudioOnlyFallback mode switching
//! - Explicit two-party Recording / AI Scribe consent handshake (`FR-3.5`, `FR-7.3`)
//! - Clean session end & idempotent tech-failure abort (`InProgress -> Cancelled`)

use crate::{middleware::guards::require_roles, services::realtime_events, state::AppState};
use chrono::{Duration, Utc};
use clinic_domain::consultations_media::{
    video::{
        evaluate_two_party_recording_enabled, is_video_session_terminal,
        transition_video_session_status, ConnectionMode, ParticipantRole, RecordingConsentType,
        SessionParticipantView, SubmitRecordingConsentRequest, SwitchSessionModeRequest,
        MAX_LIVEKIT_TOKEN_TTL_SECONDS,
    },
    waiting_room::{LiveKitJoinCredentialsView, VideoSessionStatus, VideoSessionView},
};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
};
use clinic_infra::{
    db::emit_audit_log,
    repos::{
        admission_repo, rebac_repo, video_chat_participants_repo,
        video_session_repo::{self, VideoSessionScopeRow},
    },
};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

/// `POST /video-sessions/{id}/token` — Mint short-lived (`<= 15m`) LiveKit SFU room token.
pub async fn mint_token(
    state: &AppState,
    ctx: &RequestContext,
    session_id: Uuid,
) -> Result<LiveKitJoinCredentialsView, DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Doctor,
            ActorRole::Admin,
            ActorRole::Guest,
        ],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let (session, participant, transitioned_active) = if role == ActorRole::Guest {
        ensure_guest_session_match(ctx, session_id)?;
        let session = video_session_repo::get_video_session_raw(&mut tx, session_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Video session not found".to_string()))?;
        ensure_session_not_terminal(&session)?;
        let pid = ctx.participant_id.ok_or_else(|| {
            DomainError::Unauthorized("Guest token missing participant identity".to_string())
        })?;
        let part = video_chat_participants_repo::find_participant_by_id(&mut tx, session_id, pid)
            .await?
            .ok_or_else(|| DomainError::NotFound("Guest participant not found".to_string()))?;
        let part = video_chat_participants_repo::mark_participant_joined(&mut tx, part.id).await?;
        (session, part, false)
    } else {
        let scope = load_and_authorize_scope(&mut tx, ctx, role, session_id, true).await?;
        ensure_session_not_terminal(&scope.session)?;
        let user_id = ctx.require_user_id()?;
        let part = resolve_or_ensure_user_participant(&mut tx, &scope, role, user_id).await?;
        let (session, transitioned) = if scope.session.status == VideoSessionStatus::Initializing {
            (
                video_session_repo::update_video_session_status(
                    &mut tx,
                    session_id,
                    VideoSessionStatus::Active,
                )
                .await?,
                true,
            )
        } else {
            (scope.session, false)
        };
        (session, part, transitioned)
    };

    let livekit_token = state.adapters.livekit.mint_room_token(
        &session.livekit_room_name,
        &participant.livekit_identity,
        &participant.display_name,
        true,
        MAX_LIVEKIT_TOKEN_TTL_SECONDS,
    )?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    let corr = Some(ctx.request_id);
    if transitioned_active {
        realtime_events::publish_video_session_state_changed(
            &state.realtime,
            session.id,
            session.status,
            None,
            None,
            corr,
        )
        .await;
    }
    realtime_events::publish_session_participant_updated(
        &state.realtime,
        &participant,
        "Joined",
        corr,
    )
    .await;

    Ok(LiveKitJoinCredentialsView {
        video_session_id: session.id,
        livekit_url: state.config.livekit_url.clone(),
        livekit_room_name: session.livekit_room_name,
        livekit_token,
        guest_ws_token: None,
        token_expires_at: Utc::now() + Duration::seconds(MAX_LIVEKIT_TOKEN_TTL_SECONDS as i64),
        participant_id: participant.id,
    })
}

/// `POST /video-sessions/{id}/mode` — Switch participant & session between Video and AudioOnlyFallback.
pub async fn switch_mode(
    state: &AppState,
    ctx: &RequestContext,
    session_id: Uuid,
    req: SwitchSessionModeRequest,
) -> Result<VideoSessionView, DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Doctor,
            ActorRole::Admin,
            ActorRole::Guest,
        ],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let (session, participant) = if role == ActorRole::Guest {
        ensure_guest_session_match(ctx, session_id)?;
        let session = video_session_repo::get_video_session_raw(&mut tx, session_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Video session not found".to_string()))?;
        ensure_session_not_terminal(&session)?;
        let pid = ctx.participant_id.ok_or_else(|| {
            DomainError::Unauthorized("Guest token missing participant identity".to_string())
        })?;
        let part = video_chat_participants_repo::find_participant_by_id(&mut tx, session_id, pid)
            .await?
            .ok_or_else(|| DomainError::NotFound("Guest participant not found".to_string()))?;
        (session, part)
    } else {
        let scope = load_and_authorize_scope(&mut tx, ctx, role, session_id, true).await?;
        ensure_session_not_terminal(&scope.session)?;
        let user_id = ctx.require_user_id()?;
        let part = resolve_or_ensure_user_participant(&mut tx, &scope, role, user_id).await?;
        (scope.session, part)
    };

    let updated_part = video_chat_participants_repo::update_participant_mode(
        &mut tx,
        participant.id,
        req.connection_mode,
    )
    .await?;

    let target_status = match req.connection_mode {
        ConnectionMode::AudioOnly => VideoSessionStatus::AudioOnlyFallback,
        ConnectionMode::Video => VideoSessionStatus::Active,
    };
    let next_status = transition_video_session_status(session.status, target_status)?;
    let status_changed = next_status != session.status;
    let updated_session = if status_changed {
        video_session_repo::update_video_session_status(&mut tx, session.id, next_status).await?
    } else {
        session
    };

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    let corr = Some(ctx.request_id);
    realtime_events::publish_session_participant_updated(
        &state.realtime,
        &updated_part,
        "ModeSwitched",
        corr,
    )
    .await;
    if status_changed {
        realtime_events::publish_video_session_state_changed(
            &state.realtime,
            updated_session.id,
            updated_session.status,
            req.reason.as_deref(),
            None,
            corr,
        )
        .await;
    }

    Ok(updated_session)
}

/// `POST /video-sessions/{id}/recording-consent` — Two-party recording / AI Scribe consent (`FR-3.5`).
pub async fn submit_recording_consent(
    state: &AppState,
    ctx: &RequestContext,
    session_id: Uuid,
    req: SubmitRecordingConsentRequest,
) -> Result<VideoSessionView, DomainError> {
    let role = require_roles(ctx, &[ActorRole::Patient, ActorRole::Doctor])?;
    let user_id = ctx.require_user_id()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let scope = load_and_authorize_scope(&mut tx, ctx, role, session_id, true).await?;
    ensure_session_not_terminal(&scope.session)?;

    let fallback_hash = hex::encode(Sha256::digest(
        format!(
            "video-session-consent:{}:v1.0",
            req.consent_type.as_pg_str()
        )
        .as_bytes(),
    ));
    let consent_id = video_session_repo::insert_session_consent_record(
        &mut tx,
        scope.session.clinic_id,
        scope.patient_id,
        user_id,
        req.consent_type,
        req.accepted,
        ctx.ip_address.as_deref(),
        ctx.user_agent.as_deref(),
        &fallback_hash,
    )
    .await?;

    let mut pat_rec = scope.session.patient_recording_consent_id;
    let mut doc_rec = scope.session.doctor_recording_consent_id;
    let mut summary = scope.network_quality_summary.clone();
    if !summary.is_object() {
        summary = json!({});
    }
    let mut pat_scribe = extract_uuid_field(&summary, "ai_scribe_patient_consent_id");
    let mut doc_scribe = extract_uuid_field(&summary, "ai_scribe_doctor_consent_id");

    let mut prior_to_revoke: Option<Uuid> = None;
    match (req.consent_type, role) {
        (RecordingConsentType::SessionRecording, ActorRole::Patient) => {
            if !req.accepted {
                prior_to_revoke = pat_rec;
            }
            pat_rec = req.accepted.then_some(consent_id);
        }
        (RecordingConsentType::SessionRecording, ActorRole::Doctor) => {
            if !req.accepted {
                prior_to_revoke = doc_rec;
            }
            doc_rec = req.accepted.then_some(consent_id);
        }
        (RecordingConsentType::AIScribe, ActorRole::Patient) => {
            if !req.accepted {
                prior_to_revoke = pat_scribe;
            }
            pat_scribe = req.accepted.then_some(consent_id);
            set_opt_uuid_field(&mut summary, "ai_scribe_patient_consent_id", pat_scribe);
        }
        (RecordingConsentType::AIScribe, ActorRole::Doctor) => {
            if !req.accepted {
                prior_to_revoke = doc_scribe;
            }
            doc_scribe = req.accepted.then_some(consent_id);
            set_opt_uuid_field(&mut summary, "ai_scribe_doctor_consent_id", doc_scribe);
        }
        _ => {}
    }

    if let Some(prev_id) = prior_to_revoke {
        video_session_repo::revoke_session_consent_record(&mut tx, prev_id).await?;
    }

    let recording_enabled = evaluate_two_party_recording_enabled(pat_rec, doc_rec);
    let ai_scribe_enabled = evaluate_two_party_recording_enabled(pat_scribe, doc_scribe);

    let updated = video_session_repo::update_recording_and_scribe_consent(
        &mut tx,
        session_id,
        recording_enabled,
        pat_rec,
        doc_rec,
        ai_scribe_enabled,
        &summary,
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "ConsentSigned",
        "Info",
        "VideoSession",
        Some(session_id),
        Some(scope.patient_id),
        "Success",
        json!({
            "consent_type": req.consent_type.as_pg_str(),
            "accepted": req.accepted,
            "consent_record_id": consent_id,
            "recording_enabled": recording_enabled,
            "ai_scribe_enabled": ai_scribe_enabled,
        }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    let (patient_consented, doctor_consented) = match req.consent_type {
        RecordingConsentType::SessionRecording => (pat_rec.is_some(), doc_rec.is_some()),
        RecordingConsentType::AIScribe => (pat_scribe.is_some(), doc_scribe.is_some()),
    };
    realtime_events::publish_recording_state_changed(
        &state.realtime,
        updated.id,
        updated.recording_enabled,
        updated.ai_scribe_enabled,
        patient_consented,
        doctor_consented,
        Some(ctx.request_id),
    )
    .await;

    Ok(updated)
}

pub(crate) async fn load_and_authorize_scope(
    tx: &mut Transaction<'_, Postgres>,
    ctx: &RequestContext,
    role: ActorRole,
    session_id: Uuid,
    for_update: bool,
) -> Result<VideoSessionScopeRow, DomainError> {
    let scope = if for_update {
        video_session_repo::lock_session_for_update(tx, session_id).await?
    } else {
        video_session_repo::get_session_scope(tx, session_id).await?
    }
    .ok_or_else(|| DomainError::NotFound("Video session not found".to_string()))?;

    if ctx.is_platform_admin {
        return Ok(scope);
    }
    let allowed = match role {
        ActorRole::Patient => match ctx.patient_id {
            Some(pid) if pid == scope.patient_id => true,
            Some(pid) => rebac_repo::patient_can_access_target(tx, pid, scope.patient_id).await?,
            None => false,
        },
        ActorRole::Doctor => {
            ctx.clinic_id == Some(scope.session.clinic_id) && ctx.doctor_id == Some(scope.doctor_id)
        }
        ActorRole::Admin => ctx.clinic_id == Some(scope.session.clinic_id),
        _ => false,
    };
    if !allowed {
        return Err(DomainError::RebacForbidden {
            detail: "You are not authorized to access this video session".to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }
    Ok(scope)
}

pub(crate) fn ensure_guest_session_match(
    ctx: &RequestContext,
    session_id: Uuid,
) -> Result<(), DomainError> {
    if ctx.video_session_id != Some(session_id) {
        return Err(DomainError::RebacForbidden {
            detail: "Guest token is strictly scoped to a different video session".to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }
    Ok(())
}

pub(crate) fn ensure_session_not_terminal(session: &VideoSessionView) -> Result<(), DomainError> {
    if is_video_session_terminal(session.status) {
        return Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Video session is already in terminal state {}",
                session.status.as_pg_str()
            ),
            internal_detail: format!(
                "video session {} terminal ({})",
                session.id,
                session.status.as_pg_str()
            ),
        });
    }
    Ok(())
}

pub(crate) async fn resolve_or_ensure_user_participant(
    tx: &mut Transaction<'_, Postgres>,
    scope: &VideoSessionScopeRow,
    role: ActorRole,
    user_id: Uuid,
) -> Result<SessionParticipantView, DomainError> {
    if let Some(existing) =
        video_chat_participants_repo::find_participant_by_user(tx, scope.session.id, user_id)
            .await?
    {
        return video_chat_participants_repo::mark_participant_joined(tx, existing.id).await;
    }
    if role == ActorRole::Patient {
        return Err(DomainError::RebacForbidden {
            detail: "Patient participant record not initialized for this video session".to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }
    let display_name = admission_repo::lookup_user_display_name(tx, user_id).await?;
    let (p_role, identity) = match role {
        ActorRole::Doctor => (ParticipantRole::Doctor, format!("doctor:{user_id}")),
        _ => (ParticipantRole::Specialist, format!("staff:{user_id}")),
    };
    video_chat_participants_repo::upsert_authenticated_participant(
        tx,
        scope.session.clinic_id,
        scope.session.id,
        user_id,
        p_role,
        &display_name,
        &identity,
    )
    .await
}

fn extract_uuid_field(obj: &serde_json::Value, key: &str) -> Option<Uuid> {
    obj.get(key)
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
}

fn set_opt_uuid_field(obj: &mut serde_json::Value, key: &str, val: Option<Uuid>) {
    if let Some(map) = obj.as_object_mut() {
        match val {
            Some(id) => {
                map.insert(key.to_string(), json!(id.to_string()));
            }
            None => {
                map.remove(key);
            }
        }
    }
}
