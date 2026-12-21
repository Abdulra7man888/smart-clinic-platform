pub mod login;
pub mod mfa;
pub mod password_reset;
pub mod registration;
pub mod session;

use crate::state::AppState;
use chrono::{Duration, Utc};
use clinic_domain::identity_tenancy::auth_models::AuthTokenResponse;
use clinic_domain::shared::{
    auth::{AccessTokenClaims, ActorRole, MfaChallengeClaims, RequestContext},
    error::DomainError,
    outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::{
        session_repo,
        user_repo::{self, UserAuthRecord},
    },
    security::cipher::{generate_random_token_hex, sha256_hex},
};
use serde_json::json;
use uuid::Uuid;

/// Validates lockout and account status before issuing tokens.
pub fn ensure_account_can_sign_in(user: &UserAuthRecord) -> Result<(), DomainError> {
    if let Some(locked_until) = user.locked_until {
        if locked_until > Utc::now() {
            let secs = (locked_until - Utc::now()).num_seconds().max(1) as u64;
            return Err(DomainError::AccountLocked {
                locked_until: Some(locked_until),
                retry_after_seconds: secs,
            });
        }
    }
    if user.account_status == "Suspended" {
        return Err(DomainError::Unauthorized(
            "Account is suspended. Contact clinic administration.".to_string(),
        ));
    }
    if user.account_status == "PendingVerification" {
        return Err(DomainError::Unauthorized(
            "Account verification is pending. Verify your OTP first.".to_string(),
        ));
    }
    Ok(())
}

/// Builds a 5-min MFA challenge response when `user.mfa_enabled == true`.
pub fn build_mfa_challenge_response(
    state: &AppState,
    user_id: Uuid,
    device_name: Option<String>,
    device_os: Option<String>,
    device_type: Option<String>,
) -> Result<AuthTokenResponse, DomainError> {
    let now = Utc::now().timestamp();
    let challenge = state.tokens.mint_mfa_challenge(&MfaChallengeClaims {
        sub: user_id,
        jti: Uuid::now_v7(),
        iss: state.tokens.issuer().to_string(),
        iat: now,
        exp: now + 300,
        purpose: "mfa_challenge".to_string(),
        device_name,
        device_os,
        device_type,
    })?;

    Ok(AuthTokenResponse {
        mfa_required: true,
        mfa_challenge_token: Some(challenge),
        access_token: None,
        refresh_token: None,
        expires_in_seconds: None,
        user: None,
    })
}

/// Resolves login context, claims/creates Patient profile, inserts RLS-scoped `user_sessions`,
/// emits `AuthLogin` audit log, and mints Ed25519 Access JWT + 256-bit refresh token.
pub async fn issue_session_and_tokens(
    state: &AppState,
    public_ctx: &RequestContext,
    user: UserAuthRecord,
    mfa_verified: bool,
    device_name: Option<&str>,
    device_os: Option<&str>,
    device_type: Option<&str>,
) -> Result<AuthTokenResponse, DomainError> {
    let rls_ctx = RequestContext {
        user_id: Some(user.id),
        role: Some(user.role),
        ..public_ctx.clone()
    };
    let mut tx = state.db.begin_tx(&rls_ctx).await?;

    let mut login_ctx = user_repo::resolve_login_context(&mut tx, user.id, user.role).await?;
    if user.role == ActorRole::Patient && login_ctx.patient_id.is_none() {
        let pid = user_repo::ensure_or_claim_patient_profile(&mut tx, &user).await?;
        login_ctx.patient_id = Some(pid);
    }

    let refresh_token = generate_random_token_hex();
    let refresh_hash = sha256_hex(&refresh_token);
    let refresh_exp = Utc::now() + Duration::seconds(state.tokens.refresh_ttl_seconds() as i64);

    let session_id = session_repo::create_user_session(
        &mut tx,
        user.id,
        &refresh_hash,
        device_name,
        device_os,
        device_type,
        public_ctx.ip_address.as_deref(),
        public_ctx.user_agent.as_deref(),
        refresh_exp,
    )
    .await?;

    let audit_ctx = RequestContext {
        clinic_id: login_ctx.clinic_ids.first().copied(),
        patient_id: login_ctx.patient_id,
        is_platform_admin: login_ctx.is_platform_admin,
        ..rls_ctx
    };
    emit_audit_log(
        &mut tx,
        &audit_ctx,
        "AuthLogin",
        "Info",
        "User",
        Some(user.id),
        login_ctx.patient_id,
        "Success",
        json!({ "session_id": session_id, "mfa": mfa_verified }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    let now = Utc::now().timestamp();
    let access_ttl = state.tokens.access_ttl_seconds();
    let access_token = state.tokens.mint_access_token(&AccessTokenClaims {
        sub: user.id,
        sid: session_id,
        jti: Uuid::now_v7(),
        iss: state.tokens.issuer().to_string(),
        iat: now,
        exp: now + access_ttl as i64,
        role: user.role,
        clinic_ids: login_ctx.clinic_ids.clone(),
        is_platform_admin: login_ctx.is_platform_admin,
        patient_id: login_ctx.patient_id,
        doctor_id: login_ctx.doctor_id,
        mfa: mfa_verified,
    })?;

    Ok(AuthTokenResponse {
        mfa_required: false,
        mfa_challenge_token: None,
        access_token: Some(access_token),
        refresh_token: Some(refresh_token),
        expires_in_seconds: Some(access_ttl),
        user: Some(user_repo::user_record_to_profile(&user, Some(&login_ctx))),
    })
}

/// Enqueues an OTP or password-reset dispatch event inside the caller's active ACID transaction.
#[allow(clippy::too_many_arguments)]
pub async fn enqueue_otp_outbox(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    request_id: Uuid,
    verification_id: Uuid,
    channel: &str,
    recipient: &str,
    purpose: &str,
    otp_code: &str,
    locale: &str,
) -> Result<(), DomainError> {
    let payload = OutboxPayloadEnvelope::v1(
        Some(request_id),
        json!({
            "verification_id": verification_id,
            "channel": channel,
            "recipient": recipient,
            "purpose": purpose,
            "otp_code": otp_code,
            "locale": locale,
        }),
    );
    enqueue_outbox(
        tx,
        &NewOutboxEvent {
            clinic_id: None,
            topic: topics::AUTH_OTP_DISPATCH.to_string(),
            payload: serde_json::to_value(payload)
                .map_err(|e| DomainError::Internal(e.to_string()))?,
            idempotency_key: Some(format!("otp:{verification_id}")),
        },
    )
    .await
}
