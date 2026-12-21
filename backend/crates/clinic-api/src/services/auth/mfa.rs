use super::{ensure_account_can_sign_in, issue_session_and_tokens};
use crate::state::AppState;
use chrono::Utc;
use clinic_domain::identity_tenancy::auth_models::{
    AuthTokenResponse, MfaConfirmRequest, MfaConfirmResponse, MfaDisableRequest, MfaSetupResponse,
    MfaVerifyRequest, ACCOUNT_LOCKOUT_MINUTES,
};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
};
use clinic_infra::{db::emit_audit_log, repos::user_repo, security::cipher::sha256_hex};
use serde_json::json;

pub async fn setup(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<MfaSetupResponse, DomainError> {
    let user_id = ctx.require_user_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let user = user_repo::find_user_by_id(&mut tx, user_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("User not found".to_string()))?;

    let secret = state.totp.generate_secret();
    let label = user
        .email
        .as_deref()
        .or(user.phone.as_deref())
        .unwrap_or(&user.full_name);
    let otpauth_uri = state.totp.provisioning_uri(&secret, label);
    let secret_masked = state.totp.mask_secret(&secret);
    let backup_codes = state.totp.generate_backup_codes(8);
    let backup_hashes: Vec<String> = backup_codes.iter().map(|c| sha256_hex(c)).collect();

    let key_version = 1i16;
    let secret_enc = state.adapters.cipher.encrypt(&secret, key_version)?;
    let codes_json =
        serde_json::to_vec(&backup_hashes).map_err(|e| DomainError::Internal(e.to_string()))?;
    let codes_enc = state.adapters.cipher.encrypt(&codes_json, key_version)?;

    user_repo::store_mfa_enrollment(&mut tx, user_id, &secret_enc, &codes_enc, key_version).await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(MfaSetupResponse {
        otpauth_uri,
        secret_masked,
        backup_codes,
    })
}

pub async fn confirm(
    state: &AppState,
    ctx: &RequestContext,
    req: MfaConfirmRequest,
) -> Result<MfaConfirmResponse, DomainError> {
    let user_id = ctx.require_user_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let user = user_repo::find_user_by_id(&mut tx, user_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("User not found".to_string()))?;

    let secret_enc = user.mfa_secret_encrypted.as_deref().ok_or_else(|| {
        DomainError::validation_field(
            "totp_code",
            "MFA_NOT_INITIALIZED",
            "Run /auth/mfa/setup first",
        )
    })?;
    let secret = state
        .adapters
        .cipher
        .decrypt(secret_enc, user.encryption_key_version)?;

    let now_unix = Utc::now().timestamp().max(0) as u64;
    if !state.totp.verify_code(&secret, &req.totp_code, now_unix) {
        return Err(DomainError::validation_field(
            "totp_code",
            "INVALID_TOTP",
            "Invalid 6-digit authenticator code",
        ));
    }

    user_repo::set_mfa_enabled(&mut tx, user_id, true).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "User",
        Some(user_id),
        ctx.patient_id,
        "Success",
        json!({ "mfa_enabled": true }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(MfaConfirmResponse { mfa_enabled: true })
}

/// Verifies TOTP or single-use backup code under `SELECT ... FOR UPDATE` row lock
/// and consumes `challenge.jti` to prevent replay within its 5-minute TTL.
pub async fn verify(
    state: &AppState,
    ctx: &RequestContext,
    req: MfaVerifyRequest,
) -> Result<AuthTokenResponse, DomainError> {
    let challenge = state
        .tokens
        .verify_mfa_challenge(&req.mfa_challenge_token)?;
    if state.cache.is_jti_revoked(challenge.jti).await == Some(true) {
        return Err(DomainError::Unauthorized(
            "MFA challenge has already been used".to_string(),
        ));
    }

    let mut tx = state.db.begin_public_tx().await?;
    let user = user_repo::find_user_by_id_for_update(&mut tx, challenge.sub)
        .await?
        .ok_or_else(|| DomainError::Unauthorized("Invalid MFA challenge".to_string()))?;

    ensure_account_can_sign_in(&user)?;

    let verified = verify_totp_or_consume_backup(state, &mut tx, &user, &req.code).await?;
    if !verified {
        let (_attempts, locked_until) = user_repo::record_failed_login(&mut tx, user.id).await?;
        tx.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if let Some(until) = locked_until {
            if until > Utc::now() {
                return Err(DomainError::AccountLocked {
                    locked_until: Some(until),
                    retry_after_seconds: (ACCOUNT_LOCKOUT_MINUTES * 60) as u64,
                });
            }
        }
        return Err(DomainError::Unauthorized(
            "Invalid MFA verification code".to_string(),
        ));
    }

    user_repo::record_successful_login(&mut tx, user.id).await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    let remaining = (challenge.exp - Utc::now().timestamp()).max(60) as u64;
    state.cache.revoke_jti(challenge.jti, remaining).await;

    issue_session_and_tokens(
        state,
        ctx,
        user,
        true,
        challenge.device_name.as_deref(),
        challenge.device_os.as_deref(),
        challenge.device_type.as_deref(),
    )
    .await
}

async fn verify_totp_or_consume_backup(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: &user_repo::UserAuthRecord,
    code: &str,
) -> Result<bool, DomainError> {
    let now_unix = Utc::now().timestamp().max(0) as u64;
    if let Some(secret_enc) = user.mfa_secret_encrypted.as_deref() {
        let secret = state
            .adapters
            .cipher
            .decrypt(secret_enc, user.encryption_key_version)?;
        if state.totp.verify_code(&secret, code, now_unix) {
            return Ok(true);
        }
    }

    if let Some(codes_enc) = user.mfa_backup_codes_encrypted.as_deref() {
        let raw = state
            .adapters
            .cipher
            .decrypt(codes_enc, user.encryption_key_version)?;
        let mut hashes: Vec<String> = serde_json::from_slice(&raw).unwrap_or_default();
        let candidate_hash = sha256_hex(code.trim());
        if let Some(pos) = hashes.iter().position(|h| h == &candidate_hash) {
            hashes.remove(pos);
            let updated_bytes =
                serde_json::to_vec(&hashes).map_err(|e| DomainError::Internal(e.to_string()))?;
            let updated_enc = state
                .adapters
                .cipher
                .encrypt(&updated_bytes, user.encryption_key_version)?;
            user_repo::update_mfa_backup_codes(tx, user.id, &updated_enc).await?;
            return Ok(true);
        }
    }

    Ok(false)
}

pub async fn disable(
    state: &AppState,
    ctx: &RequestContext,
    req: MfaDisableRequest,
) -> Result<(), DomainError> {
    let user_id = ctx.require_user_id()?;
    if ctx.role == Some(ActorRole::Admin) || ctx.is_platform_admin {
        return Err(DomainError::RebacForbidden {
            detail: "MFA is mandatory for Admin accounts and cannot be disabled".to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }

    // Read user outside tx before Argon2id verification
    let mut read_tx = state.db.begin_tx(ctx).await?;
    let user = user_repo::find_user_by_id(&mut read_tx, user_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("User not found".to_string()))?;
    let _ = read_tx.rollback().await;

    let pw_ok = match user.password_hash.as_deref() {
        Some(hash) => {
            state
                .passwords
                .verify_password(&req.current_password, hash)
                .await?
        }
        None => false,
    };
    if !pw_ok {
        return Err(DomainError::Unauthorized(
            "Current password is incorrect".to_string(),
        ));
    }

    let secret_enc = user
        .mfa_secret_encrypted
        .as_deref()
        .ok_or_else(|| DomainError::Validation("MFA is not enabled".to_string()))?;
    let secret = state
        .adapters
        .cipher
        .decrypt(secret_enc, user.encryption_key_version)?;
    let now_unix = Utc::now().timestamp().max(0) as u64;
    if !state.totp.verify_code(&secret, &req.totp_code, now_unix) {
        return Err(DomainError::validation_field(
            "totp_code",
            "INVALID_TOTP",
            "Invalid authenticator code",
        ));
    }

    let mut tx = state.db.begin_tx(ctx).await?;
    user_repo::set_mfa_enabled(&mut tx, user_id, false).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Warning",
        "User",
        Some(user_id),
        ctx.patient_id,
        "Success",
        json!({ "mfa_enabled": false }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(())
}
