use super::{enqueue_otp_outbox, session::invalidate_sessions_in_cache};
use crate::state::AppState;
use chrono::{Duration, Utc};
use clinic_domain::identity_tenancy::auth_models::{
    PasswordResetAcceptedResponse, PasswordResetConfirmRequest, PasswordResetRequestPayload,
    MIN_PASSWORD_LEN, OTP_MAX_ATTEMPTS, OTP_TTL_MINUTES,
};
use clinic_domain::shared::{auth::RequestContext, error::DomainError};
use clinic_infra::{
    db::emit_audit_log,
    repos::{session_repo, user_repo, verification_repo},
    security::cipher::{generate_random_token_hex, sha256_hex},
};
use serde_json::json;

/// Dispatches a 256-bit cryptographically random password reset token without revealing account existence.
pub async fn request_reset(
    state: &AppState,
    ctx: &RequestContext,
    req: PasswordResetRequestPayload,
) -> Result<PasswordResetAcceptedResponse, DomainError> {
    if req.identifier.trim().is_empty() || (req.channel != "Email" && req.channel != "SMS") {
        return Err(DomainError::validation_field(
            "identifier",
            "INVALID_RESET_REQUEST",
            "Provide identifier and channel (Email or SMS)",
        ));
    }

    let mut tx = state.db.begin_public_tx().await?;
    if let Some(user) = user_repo::find_user_by_identifier(&mut tx, &req.identifier).await? {
        let recipient = if req.channel == "Email" {
            user.email.clone()
        } else {
            user.phone.clone()
        };
        if let Some(recipient) = recipient {
            // 256-bit random token (never 6-digit OTP) since /confirm looks up by token hash alone
            let reset_token = generate_random_token_hex();
            let ver_id = verification_repo::create_verification_token(
                &mut tx,
                Some(user.id),
                &sha256_hex(&recipient.to_ascii_lowercase()),
                &req.channel,
                "PasswordReset",
                &sha256_hex(&reset_token),
                OTP_MAX_ATTEMPTS,
                Utc::now() + Duration::minutes(OTP_TTL_MINUTES),
            )
            .await?;

            enqueue_otp_outbox(
                &mut tx,
                ctx.request_id,
                ver_id,
                &req.channel,
                &recipient,
                "PasswordReset",
                &reset_token,
                user.preferred_locale.as_pg_str(),
            )
            .await?;
        }
    }

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(PasswordResetAcceptedResponse { accepted: true })
}

/// Validates 256-bit reset token, updates Argon2id password, and immediately revokes all user sessions.
pub async fn confirm_reset(
    state: &AppState,
    ctx: &RequestContext,
    req: PasswordResetConfirmRequest,
) -> Result<(), DomainError> {
    if req.new_password.len() < MIN_PASSWORD_LEN {
        return Err(DomainError::validation_field(
            "new_password",
            "PASSWORD_TOO_SHORT",
            format!("Password must be at least {MIN_PASSWORD_LEN} characters"),
        ));
    }

    let token_hash = sha256_hex(req.token.trim());
    let new_hash = state.passwords.hash_password(&req.new_password).await?;

    let mut tx = state.db.begin_public_tx().await?;
    let ver = verification_repo::find_password_reset_token_for_update(&mut tx, &token_hash)
        .await?
        .ok_or_else(|| {
            DomainError::validation_field(
                "token",
                "INVALID_RESET_TOKEN",
                "Reset token is invalid or expired",
            )
        })?;

    if ver.expires_at < Utc::now() {
        return Err(DomainError::validation_field(
            "token",
            "EXPIRED_RESET_TOKEN",
            "Reset token has expired",
        ));
    }

    let user_id = ver
        .user_id
        .ok_or_else(|| DomainError::Internal("reset token missing user_id".to_string()))?;

    verification_repo::consume_verification_token(&mut tx, ver.id).await?;
    user_repo::update_user_password(&mut tx, user_id, &new_hash).await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    let user_ctx = RequestContext {
        user_id: Some(user_id),
        ..ctx.clone()
    };
    let mut sess_tx = state.db.begin_tx(&user_ctx).await?;
    let revoked_ids = session_repo::revoke_all_user_sessions(&mut sess_tx, user_id).await?;
    emit_audit_log(
        &mut sess_tx,
        &user_ctx,
        "SystemConfigChanged",
        "High",
        "User",
        Some(user_id),
        None,
        "Success",
        json!({ "action": "password_reset_completed", "sessions_revoked": revoked_ids.len() }),
    )
    .await?;
    sess_tx
        .commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    invalidate_sessions_in_cache(state, &revoked_ids).await;
    Ok(())
}
