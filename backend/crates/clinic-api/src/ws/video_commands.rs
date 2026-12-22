//! Inbound Client-to-Server Commands on `video_session.{sessionId}` (`api/asyncapi.yaml` v1.1.1):
//! - `video_session.recording_consent_request` -> broadcasts `video_session.recording_consent_requested`
//! - `video_session.recording_consent_responded` -> persists consent + broadcasts `video_session.recording_state_changed`
//! - `video_session.chat_send` -> encrypts, persists & broadcasts `video_session.chat_message`
//! - `video_session.chat_typing_send` -> broadcasts ephemeral `video_session.chat_typing`

use crate::services::{realtime_events, video_chat, video_sessions};
use crate::state::AppState;
use crate::ws::authz::WsAuthState;
use crate::ws::protocol::ProtocolErrorFrame;
use clinic_domain::consultations_media::{
    realtime::{WsChannel, WsErrorCode},
    video::{
        ChatMessageType, RecordingConsentType, SendChatMessageRequest,
        SubmitRecordingConsentRequest,
    },
};
use clinic_domain::shared::auth::ActorRole;
use serde::Deserialize;
use std::collections::HashMap;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(tag = "event_type")]
pub enum VideoSessionClientCommand {
    #[serde(rename = "video_session.recording_consent_request")]
    RecordingConsentRequest {
        channel: String,
        #[serde(default)]
        correlation_id: Option<Uuid>,
        video_session_id: Uuid,
        consent_type: RecordingConsentType,
        #[allow(dead_code)]
        requested_by_role: String,
    },
    #[serde(rename = "video_session.recording_consent_responded")]
    RecordingConsentResponded {
        channel: String,
        #[serde(default)]
        correlation_id: Option<Uuid>,
        video_session_id: Uuid,
        consent_type: RecordingConsentType,
        accepted: bool,
    },
    #[serde(rename = "video_session.chat_send")]
    ChatSend {
        channel: String,
        #[serde(default)]
        correlation_id: Option<Uuid>,
        #[allow(dead_code)]
        client_message_id: Uuid,
        message_type: ChatMessageType,
        #[serde(default)]
        body: Option<String>,
        #[serde(default)]
        attachment_storage_key: Option<String>,
        #[serde(default)]
        attachment_filename: Option<String>,
    },
    #[serde(rename = "video_session.chat_typing_send")]
    ChatTypingSend {
        channel: String,
        #[serde(default)]
        correlation_id: Option<Uuid>,
        sender_display_name: String,
        is_typing: bool,
    },
}

/// Attempts to parse & execute a `video_session.*` inbound command.
/// Returns `Some(keep_open)` if the frame matched a video-session command, or `None` otherwise.
pub async fn try_handle_video_command(
    state: &AppState,
    auth: &WsAuthState,
    out_tx: &mpsc::Sender<String>,
    subscriptions: &HashMap<String, JoinHandle<()>>,
    raw: &str,
) -> Option<bool> {
    let cmd = serde_json::from_str::<VideoSessionClientCommand>(raw).ok()?;

    let channel_str = match &cmd {
        VideoSessionClientCommand::RecordingConsentRequest { channel, .. }
        | VideoSessionClientCommand::RecordingConsentResponded { channel, .. }
        | VideoSessionClientCommand::ChatSend { channel, .. }
        | VideoSessionClientCommand::ChatTypingSend { channel, .. } => channel.clone(),
    };

    let Some(WsChannel::VideoSession { session_id }) = WsChannel::parse(&channel_str) else {
        return Some(send_err(
            out_tx,
            WsErrorCode::ChannelNotFound,
            "Invalid video_session channel address",
            Some(channel_str),
        ));
    };

    if !subscriptions.contains_key(&channel_str) {
        return Some(send_err(
            out_tx,
            WsErrorCode::RebacForbidden,
            "Subscribe to video_session channel before sending session commands",
            Some(channel_str),
        ));
    }

    match cmd {
        VideoSessionClientCommand::RecordingConsentRequest {
            correlation_id,
            video_session_id,
            consent_type,
            ..
        } => {
            if video_session_id != session_id
                || !matches!(auth.role, ActorRole::Doctor | ActorRole::Patient)
            {
                return Some(send_err(
                    out_tx,
                    WsErrorCode::RebacForbidden,
                    "Only Doctor or Patient participants may initiate recording consent",
                    Some(channel_str),
                ));
            }
            // Authoritatively derive requester role from verified JWT claims (prevent spoofing).
            let effective_role = auth.role.as_pg_str();
            realtime_events::publish_recording_consent_requested(
                &state.realtime,
                session_id,
                consent_type,
                effective_role,
                correlation_id,
            )
            .await;
            Some(true)
        }

        VideoSessionClientCommand::RecordingConsentResponded {
            video_session_id,
            consent_type,
            accepted,
            ..
        } => {
            if video_session_id != session_id {
                return Some(send_err(
                    out_tx,
                    WsErrorCode::InvalidPayload,
                    "video_session_id does not match channel",
                    Some(channel_str.to_string()),
                ));
            }
            let req = SubmitRecordingConsentRequest {
                consent_type,
                accepted,
            };
            if let Err(err) =
                video_sessions::submit_recording_consent(state, &auth.ctx, session_id, req).await
            {
                return Some(send_err(
                    out_tx,
                    WsErrorCode::RebacForbidden,
                    err.to_string(),
                    Some(channel_str.to_string()),
                ));
            }
            Some(true)
        }

        VideoSessionClientCommand::ChatSend {
            message_type,
            body,
            attachment_storage_key,
            attachment_filename,
            ..
        } => {
            let req = SendChatMessageRequest {
                message_type,
                body,
                attachment_storage_key,
                attachment_filename,
                attachment_mime_type: None,
                attachment_size_bytes: None,
            };
            if let Err(err) = video_chat::send_chat_message(state, &auth.ctx, session_id, req).await
            {
                return Some(send_err(
                    out_tx,
                    WsErrorCode::InvalidPayload,
                    err.to_string(),
                    Some(channel_str.to_string()),
                ));
            }
            Some(true)
        }

        VideoSessionClientCommand::ChatTypingSend {
            correlation_id,
            sender_display_name,
            is_typing,
            ..
        } => {
            let clean_name = sender_display_name.trim();
            if clean_name.is_empty() {
                return Some(send_err(
                    out_tx,
                    WsErrorCode::InvalidPayload,
                    "sender_display_name is required",
                    Some(channel_str.to_string()),
                ));
            }
            realtime_events::publish_chat_typing(
                &state.realtime,
                session_id,
                clean_name,
                is_typing,
                correlation_id,
            )
            .await;
            Some(true)
        }
    }
}

fn send_err(
    out_tx: &mpsc::Sender<String>,
    code: WsErrorCode,
    message: impl Into<String>,
    channel: Option<String>,
) -> bool {
    let frame = ProtocolErrorFrame::new(code, message, channel);
    match serde_json::to_string(&frame) {
        Ok(text) => out_tx.try_send(text).is_ok(),
        Err(_) => true,
    }
}
