//! Inbound Client-to-Server Commands on `follow_up.{encounterId}` (`api/asyncapi.yaml` v1.1.1):
//! - `follow_up.send` -> validates quota/window, encrypts, persists & broadcasts `follow_up.message`
//! - `follow_up.read_receipt_send` -> marks counterpart messages read & broadcasts `follow_up.read_receipt`

use crate::services::follow_up;
use crate::state::AppState;
use crate::ws::authz::WsAuthState;
use crate::ws::protocol::ProtocolErrorFrame;
use chrono::{DateTime, Utc};
use clinic_domain::consultations_media::{
    follow_up::{classify_follow_up_error, SendFollowUpMessageRequest},
    realtime::{WsChannel, WsErrorCode},
};
use clinic_domain::shared::error::DomainError;
use serde::Deserialize;
use std::collections::HashMap;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(tag = "event_type")]
pub enum FollowUpClientCommand {
    #[serde(rename = "follow_up.send")]
    Send {
        channel: String,
        #[serde(default)]
        #[allow(dead_code)]
        correlation_id: Option<Uuid>,
        #[allow(dead_code)]
        client_message_id: Uuid,
        body: String,
        #[serde(default)]
        attachment_storage_key: Option<String>,
    },
    #[serde(rename = "follow_up.read_receipt_send")]
    ReadReceiptSend {
        channel: String,
        #[serde(default)]
        #[allow(dead_code)]
        correlation_id: Option<Uuid>,
        encounter_id: Uuid,
        #[allow(dead_code)]
        read_at: DateTime<Utc>,
    },
}

/// Attempts to parse & execute a `follow_up.*` inbound WebSocket command.
/// Returns `Some(keep_open)` if the frame matched a follow-up command, or `None` otherwise.
pub async fn try_handle_follow_up_command(
    state: &AppState,
    auth: &WsAuthState,
    out_tx: &mpsc::Sender<String>,
    subscriptions: &HashMap<String, JoinHandle<()>>,
    raw: &str,
) -> Option<bool> {
    let cmd = serde_json::from_str::<FollowUpClientCommand>(raw).ok()?;

    let channel_str = match &cmd {
        FollowUpClientCommand::Send { channel, .. }
        | FollowUpClientCommand::ReadReceiptSend { channel, .. } => channel.clone(),
    };

    let Some(WsChannel::FollowUpChat { encounter_id }) = WsChannel::parse(&channel_str) else {
        return Some(send_err(
            out_tx,
            WsErrorCode::ChannelNotFound,
            "Invalid follow_up channel address",
            Some(channel_str),
        ));
    };

    if !subscriptions.contains_key(&channel_str) {
        return Some(send_err(
            out_tx,
            WsErrorCode::RebacForbidden,
            "Subscribe to follow_up channel before sending follow-up commands",
            Some(channel_str),
        ));
    }

    match cmd {
        FollowUpClientCommand::Send {
            body,
            attachment_storage_key,
            ..
        } => {
            let req = SendFollowUpMessageRequest {
                body,
                attachment_storage_key,
            };
            if let Err(err) =
                follow_up::send_follow_up_message(state, &auth.ctx, encounter_id, req).await
            {
                let code = map_domain_err_to_ws_code(&err);
                return Some(send_err(out_tx, code, err.to_string(), Some(channel_str)));
            }
            Some(true)
        }

        FollowUpClientCommand::ReadReceiptSend {
            encounter_id: payload_enc_id,
            ..
        } => {
            if payload_enc_id != encounter_id {
                return Some(send_err(
                    out_tx,
                    WsErrorCode::InvalidPayload,
                    "encounter_id does not match channel",
                    Some(channel_str),
                ));
            }
            if let Err(err) =
                follow_up::mark_follow_up_messages_read(state, &auth.ctx, encounter_id).await
            {
                let code = map_domain_err_to_ws_code(&err);
                return Some(send_err(out_tx, code, err.to_string(), Some(channel_str)));
            }
            Some(true)
        }
    }
}

fn map_domain_err_to_ws_code(err: &DomainError) -> WsErrorCode {
    if let Some(violation) = classify_follow_up_error(err) {
        return violation.ws_error_code();
    }
    match err {
        DomainError::Unauthorized(_) | DomainError::UnauthorizedWithReason { .. } => {
            WsErrorCode::Unauthorized
        }
        DomainError::RebacForbidden { .. } | DomainError::BreakGlassReadOnly { .. } => {
            WsErrorCode::RebacForbidden
        }
        DomainError::NotFound(_) => WsErrorCode::ChannelNotFound,
        DomainError::RateLimited { .. } => WsErrorCode::RateLimited,
        _ => WsErrorCode::InvalidPayload,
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
