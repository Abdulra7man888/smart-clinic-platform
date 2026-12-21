use super::{enqueue_otp_outbox, issue_session_and_tokens};
use crate::state::AppState;
use chrono::{Duration, Utc};
use clinic_domain::identity_tenancy::auth_models::{
    AuthTokenResponse, RegisterRequest, RegisterResponse, ResendOtpRequest, ResendOtpResponse,
    VerifyOtpRequest, OTP_MAX_ATTEMPTS, OTP_RESEND_COOLDOWN_SECONDS, OTP_TTL_MINUTES,
};
use clinic_domain::shared::{auth::RequestContext, error::DomainError};
use clinic_infra::{
    repos::{user_repo, verification_repo},
    security::cipher::{generate_6_digit_otp, sha256_hex},
};

pub async fn register(
    state: &AppState,
    ctx: &RequestContext,
    req: RegisterRequest,
) -> Result<RegisterResponse, DomainError> {
    req.validate()?;

    let email = req
        .email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let phone = req
        .phone
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    // Run Argon2id outside DB transaction to protect PgBouncer pool capacity
    let password_hash = state.passwords.hash_password(&req.password).await?;
    let (channel, recipient) = match (&email, &phone) {
        (Some(e), _) => ("Email", e.as_str()),
        (None, Some(p)) => ("SMS", p.as_str()),
        (None, None) => unreachable!("validated above"),
    };

    let otp_code = generate_6_digit_otp();
    let contact_hash = sha256_hex(&recipient.to_ascii_lowercase());
    let expires_at = Utc::now() + Duration::minutes(OTP_TTL_MINUTES);

    let mut tx = state.db.begin_public_tx().await?;
    let user = user_repo::create_patient_user(
        &mut tx,
        email.as_deref(),
        phone.as_deref(),
        Some(&password_hash),
        "Local",
        None,
        req.full_name.trim(),
        req.full_name_ar.as_deref().map(str::trim),
        req.preferred_locale,
        &req.preferred_timezone,
        "PendingVerification",
    )
    .await?;

    let verification_id = verification_repo::create_verification_token(
        &mut tx,
        Some(user.id),
        &contact_hash,
        channel,
        "SignupOTP",
        &sha256_hex(&otp_code),
        OTP_MAX_ATTEMPTS,
        expires_at,
    )
    .await?;

    enqueue_otp_outbox(
        &mut tx,
        ctx.request_id,
        verification_id,
        channel,
        recipient,
        "SignupOTP",
        &otp_code,
        user.preferred_locale.as_pg_str(),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(RegisterResponse {
        user_id: user.id,
        verification_id,
        account_status: user.account_status,
        otp_channel: channel.to_string(),
    })
}

pub async fn verify_otp(
    state: &AppState,
    ctx: &RequestContext,
    req: VerifyOtpRequest,
) -> Result<AuthTokenResponse, DomainError> {
    let code = req.code.trim();
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return Err(DomainError::validation_field(
            "code",
            "INVALID_OTP",
            "OTP code must be 6 digits",
        ));
    }

    let mut tx = state.db.begin_public_tx().await?;
    let token_row =
        verification_repo::get_verification_token_for_update(&mut tx, req.verification_id)
            .await?
            .ok_or_else(|| {
                DomainError::validation_field(
                    "verification_id",
                    "OTP_NOT_FOUND",
                    "Invalid verification request",
                )
            })?;

    if token_row.consumed_at.is_some() || token_row.expires_at < Utc::now() {
        return Err(DomainError::validation_field(
            "code",
            "OTP_EXPIRED",
            "Verification code expired or already used",
        ));
    }
    if token_row.attempts >= token_row.max_attempts {
        return Err(DomainError::AccountLocked {
            locked_until: Some(token_row.expires_at),
            retry_after_seconds: (token_row.expires_at - Utc::now()).num_seconds().max(60) as u64,
        });
    }
    if let Some(expected_purpose) = req.purpose.as_deref() {
        if token_row.purpose != expected_purpose {
            return Err(DomainError::validation_field(
                "purpose",
                "OTP_PURPOSE_MISMATCH",
                "Verification purpose mismatch",
            ));
        }
    }

    if sha256_hex(code) != token_row.code_hash {
        let attempts =
            verification_repo::increment_verification_attempts(&mut tx, token_row.id).await?;
        tx.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if attempts >= token_row.max_attempts {
            return Err(DomainError::AccountLocked {
                locked_until: Some(token_row.expires_at),
                retry_after_seconds: 600,
            });
        }
        return Err(DomainError::validation_field(
            "code",
            "INVALID_OTP",
            "Incorrect 6-digit verification code",
        ));
    }

    verification_repo::consume_verification_token(&mut tx, token_row.id).await?;
    let user_id = token_row
        .user_id
        .ok_or_else(|| DomainError::Internal("verification token missing user_id".to_string()))?;
    user_repo::activate_user_account(&mut tx, user_id, &token_row.channel).await?;
    let user = user_repo::find_user_by_id(&mut tx, user_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("User not found".to_string()))?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    issue_session_and_tokens(state, ctx, user, false, Some("Web"), None, Some("Web")).await
}

pub async fn resend_otp(
    state: &AppState,
    ctx: &RequestContext,
    req: ResendOtpRequest,
) -> Result<ResendOtpResponse, DomainError> {
    let mut tx = state.db.begin_public_tx().await?;
    let prev = verification_repo::get_verification_token_for_update(&mut tx, req.verification_id)
        .await?
        .ok_or_else(|| {
            DomainError::validation_field(
                "verification_id",
                "OTP_NOT_FOUND",
                "Verification request not found",
            )
        })?;

    if prev.consumed_at.is_some() {
        return Err(DomainError::validation_field(
            "verification_id",
            "OTP_ALREADY_CONSUMED",
            "This verification request has already been completed",
        ));
    }

    let elapsed = (Utc::now() - prev.created_at).num_seconds();
    if elapsed < OTP_RESEND_COOLDOWN_SECONDS as i64 {
        return Err(DomainError::RateLimited {
            retry_after_seconds: (OTP_RESEND_COOLDOWN_SECONDS as i64 - elapsed).max(1) as u64,
        });
    }

    let user_id = prev
        .user_id
        .ok_or_else(|| DomainError::NotFound("User not found".to_string()))?;
    let user = user_repo::find_user_by_id(&mut tx, user_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("User not found".to_string()))?;
    let recipient = if prev.channel == "Email" {
        user.email.clone()
    } else {
        user.phone.clone()
    }
    .ok_or_else(|| DomainError::Validation("No contact channel on account".to_string()))?;

    verification_repo::consume_verification_token(&mut tx, prev.id).await?;
    let otp_code = generate_6_digit_otp();
    let purpose = req.purpose.as_deref().unwrap_or(&prev.purpose);
    let new_id = verification_repo::create_verification_token(
        &mut tx,
        Some(user.id),
        &prev.target_contact_hash,
        &prev.channel,
        purpose,
        &sha256_hex(&otp_code),
        OTP_MAX_ATTEMPTS,
        Utc::now() + Duration::minutes(OTP_TTL_MINUTES),
    )
    .await?;

    enqueue_otp_outbox(
        &mut tx,
        ctx.request_id,
        new_id,
        &prev.channel,
        &recipient,
        purpose,
        &otp_code,
        user.preferred_locale.as_pg_str(),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(ResendOtpResponse {
        verification_id: new_id,
        retry_after_seconds: OTP_RESEND_COOLDOWN_SECONDS,
    })
}
