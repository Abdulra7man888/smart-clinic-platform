//! Application Services for Notification Center (`SCR-009`), Encounter Reviews (`FR-7.1`),
//! and Consented AI Ambient Scribe (`SCR-031`, `FR-7.3`) + live `user.{userId}.notifications` WS.

use crate::{
    middleware::guards::{require_mandatory_consents, require_roles},
    state::AppState,
};
use clinic_domain::{
    consultations_media::realtime::{event_types, WsChannel, WsEventEnvelope},
    engagement_compliance::engagement::{
        AiTranscriptView, ListNotificationsQuery, NotificationListResponse, NotificationView,
        ReviewView, SubmitReviewRequest,
    },
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
        outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
    },
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::{ai_scribe_repo, engagement_repo},
};
use serde_json::json;
use uuid::Uuid;

// -----------------------------------------------------------------------------
// Notifications (`SCR-009` + `user.{userId}.notifications` WS)
// -----------------------------------------------------------------------------

pub async fn list_notifications(
    state: &AppState,
    ctx: &RequestContext,
    query: ListNotificationsQuery,
) -> Result<NotificationListResponse, DomainError> {
    let user_id = ctx.require_user_id()?;
    let (cursor_id, limit) = query.validate()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let resp = engagement_repo::list_user_notifications(&mut tx, user_id, &query, cursor_id, limit)
        .await?;
    let _ = tx.rollback().await;
    Ok(resp)
}

pub async fn mark_notification_read(
    state: &AppState,
    ctx: &RequestContext,
    notification_id: Uuid,
) -> Result<(), DomainError> {
    let user_id = ctx.require_user_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let unread_count = engagement_repo::mark_notification_read(&mut tx, user_id, notification_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Notification not found".to_string()))?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    publish_unread_count(state, user_id, unread_count, Some(ctx.request_id)).await;
    Ok(())
}

pub async fn mark_all_notifications_read(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<(), DomainError> {
    let user_id = ctx.require_user_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let _ = engagement_repo::mark_all_notifications_read(&mut tx, user_id).await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    publish_unread_count(state, user_id, 0, Some(ctx.request_id)).await;
    Ok(())
}

// -----------------------------------------------------------------------------
// Encounter Reviews (`POST /encounters/{id}/review`)
// -----------------------------------------------------------------------------

pub async fn submit_encounter_review(
    state: &AppState,
    ctx: &RequestContext,
    encounter_id: Uuid,
    req: SubmitReviewRequest,
) -> Result<ReviewView, DomainError> {
    require_roles(ctx, &[ActorRole::Patient])?;
    req.validate()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    require_mandatory_consents(&mut tx, ctx).await?;

    let created = engagement_repo::submit_encounter_review(&mut tx, encounter_id, &req).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "PHICreate",
        "Info",
        "Review",
        Some(created.review.id),
        Some(created.patient_id),
        "Success",
        json!({
            "encounter_id": encounter_id,
            "doctor_id": created.review.doctor_id,
            "rating": created.review.rating,
            "is_anonymous": created.review.is_anonymous,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    publish_notification_received(
        state,
        created.doctor_user_id,
        &created.notification,
        Some(ctx.request_id),
    )
    .await;

    Ok(created.review)
}

// -----------------------------------------------------------------------------
// Consented AI Ambient Scribe (`SCR-031`, `FR-7.3`)
// -----------------------------------------------------------------------------

pub async fn start_ai_ambient_scribe(
    state: &AppState,
    ctx: &RequestContext,
    video_session_id: Uuid,
) -> Result<AiTranscriptView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let clinic_id = ctx.require_clinic_id()?;
    let doctor_user_id = ctx.require_user_id()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let started =
        ai_scribe_repo::start_ai_scribe(&mut tx, clinic_id, doctor_user_id, video_session_id)
            .await?;

    if started.needs_transcription {
        let payload = OutboxPayloadEnvelope::v1(
            Some(ctx.request_id),
            json!({
                "ai_transcript_id": started.transcript.id,
                "video_session_id": video_session_id,
                "clinic_id": clinic_id,
                "doctor_user_id": doctor_user_id,
            }),
        );
        enqueue_outbox(
            &mut tx,
            &NewOutboxEvent {
                clinic_id: Some(clinic_id),
                topic: topics::AI_SCRIBE_TRANSCRIBE.to_string(),
                payload: serde_json::to_value(payload)
                    .map_err(|e| DomainError::Internal(e.to_string()))?,
                idempotency_key: Some(format!(
                    "ai_scribe:{}:{}",
                    started.transcript.id,
                    Uuid::now_v7()
                )),
            },
        )
        .await?;
    }

    emit_audit_log(
        &mut tx,
        ctx,
        "PHICreate",
        "Info",
        "AITranscript",
        Some(started.transcript.id),
        Some(started.patient_id),
        "Success",
        json!({ "video_session_id": video_session_id, "status": started.transcript.status }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(started.transcript)
}

pub async fn get_ai_transcript(
    state: &AppState,
    ctx: &RequestContext,
    video_session_id: Uuid,
) -> Result<AiTranscriptView, DomainError> {
    let role = require_roles(ctx, &[ActorRole::Doctor, ActorRole::Admin])?;
    let clinic_id = ctx.require_clinic_id()?;
    let user_id = ctx.require_user_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let transcript = ai_scribe_repo::get_ai_transcript(
        &mut tx,
        clinic_id,
        video_session_id,
        user_id,
        role == ActorRole::Admin,
    )
    .await?
    .ok_or_else(|| {
        DomainError::NotFound("AI transcript not found for video session".to_string())
    })?;
    let _ = tx.rollback().await;
    Ok(transcript)
}

pub async fn discard_ai_transcript_draft(
    state: &AppState,
    ctx: &RequestContext,
    video_session_id: Uuid,
) -> Result<AiTranscriptView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let clinic_id = ctx.require_clinic_id()?;
    let doctor_user_id = ctx.require_user_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let (discarded, patient_id) = ai_scribe_repo::discard_ai_transcript(
        &mut tx,
        state.adapters.cipher.as_ref(),
        clinic_id,
        doctor_user_id,
        video_session_id,
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "AITranscript",
        Some(discarded.id),
        Some(patient_id),
        "Success",
        json!({ "video_session_id": video_session_id, "action": "discarded" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(discarded)
}

pub async fn publish_notification_received(
    state: &AppState,
    user_id: Uuid,
    notif: &NotificationView,
    correlation_id: Option<Uuid>,
) {
    let ev = WsEventEnvelope::new(
        WsChannel::UserNotifications { user_id },
        event_types::NOTIFICATION_RECEIVED,
        correlation_id,
        json!({
            "id": notif.id,
            "category": notif.category,
            "priority": notif.priority,
            "title": notif.title,
            "title_ar": notif.title_ar,
            "body": notif.body,
            "body_ar": notif.body_ar,
            "deep_link_path": notif.deep_link_path,
            "created_at": notif.created_at,
        }),
    );
    state.realtime.publish(ev).await;
}

async fn publish_unread_count(
    state: &AppState,
    user_id: Uuid,
    unread_count: i64,
    correlation_id: Option<Uuid>,
) {
    let ev = WsEventEnvelope::new(
        WsChannel::UserNotifications { user_id },
        event_types::UNREAD_COUNT_UPDATED,
        correlation_id,
        json!({ "unread_count": unread_count }),
    );
    state.realtime.publish(ev).await;
}
