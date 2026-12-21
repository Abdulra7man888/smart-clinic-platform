use super::{build_mfa_challenge_response, ensure_account_can_sign_in, issue_session_and_tokens};
use crate::state::AppState;
use chrono::Utc;
use clinic_domain::identity_tenancy::auth_models::{
    AuthTokenResponse, LoginRequest, SsoExchangeRequest, ACCOUNT_LOCKOUT_MINUTES,
};
use clinic_domain::shared::{auth::RequestContext, error::DomainError};
use clinic_infra::{db::emit_audit_log, repos::user_repo};
use serde_json::json;

/// Valid dummy Argon2id hash verified on unknown identifiers to equalize response timing
/// and prevent timing-based account enumeration.
const DUMMY_ARGON2_HASH: &str =
    "$argon2id$v=19$m=4096,t=1,p=1$c21hcnRjbGluaWNkdW1teQ$4r3r3V3fT7y4H6K2s0m8P1q9W5x2B7n4J6l0V8c3D1E";

/// Authenticates email/phone + password without holding a PostgreSQL connection open during Argon2id.
pub async fn login(
    state: &AppState,
    ctx: &RequestContext,
    req: LoginRequest,
) -> Result<AuthTokenResponse, DomainError> {
    if req.identifier.trim().is_empty() || req.password.is_empty() {
        return Err(DomainError::validation_field(
            "identifier",
            "CREDENTIALS_REQUIRED",
            "Identifier and password are required",
        ));
    }

    // Step 1: Fast read-only lookup, immediately releasing PgBouncer connection before Argon2id CPU work
    let mut read_tx = state.db.begin_public_tx().await?;
    let maybe_user = user_repo::find_user_by_identifier(&mut read_tx, &req.identifier).await?;
    let _ = read_tx.rollback().await;

    let Some(user) = maybe_user else {
        let _ = state
            .passwords
            .verify_password(&req.password, DUMMY_ARGON2_HASH)
            .await;
        return Err(DomainError::Unauthorized(
            "Invalid email/phone or password".to_string(),
        ));
    };

    ensure_account_can_sign_in(&user)?;

    // Step 2: CPU-intensive Argon2id verification outside any DB transaction
    let password_ok = match user.password_hash.as_deref() {
        Some(hash) => state.passwords.verify_password(&req.password, hash).await?,
        None => false,
    };

    if !password_ok {
        return handle_failed_login(state, ctx, &user).await;
    }

    if user.mfa_enabled {
        return build_mfa_challenge_response(
            state,
            user.id,
            req.device_name,
            req.device_os,
            req.device_type,
        );
    }

    let mut write_tx = state.db.begin_public_tx().await?;
    user_repo::record_successful_login(&mut write_tx, user.id).await?;
    write_tx
        .commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    issue_session_and_tokens(
        state,
        ctx,
        user,
        false,
        req.device_name.as_deref(),
        req.device_os.as_deref(),
        req.device_type.as_deref(),
    )
    .await
}

async fn handle_failed_login(
    state: &AppState,
    ctx: &RequestContext,
    user: &user_repo::UserAuthRecord,
) -> Result<AuthTokenResponse, DomainError> {
    let mut tx = state.db.begin_public_tx().await?;
    let (_attempts, locked_until) = user_repo::record_failed_login(&mut tx, user.id).await?;
    let audit_ctx = RequestContext {
        user_id: Some(user.id),
        role: Some(user.role),
        ..ctx.clone()
    };
    let _ = emit_audit_log(
        &mut tx,
        &audit_ctx,
        "AuthFailed",
        if locked_until.is_some() {
            "High"
        } else {
            "Warning"
        },
        "User",
        Some(user.id),
        None,
        "Denied",
        json!({ "reason": "invalid_password" }),
    )
    .await;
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
    Err(DomainError::Unauthorized(
        "Invalid email/phone or password".to_string(),
    ))
}

/// Exchanges OIDC PKCE code via `SsoExchangeAdapter`, honoring lockout/suspension & MFA policy.
pub async fn sso_exchange(
    state: &AppState,
    ctx: &RequestContext,
    req: SsoExchangeRequest,
) -> Result<AuthTokenResponse, DomainError> {
    let identity = state
        .sso
        .exchange_pkce(
            &req.provider,
            &req.authorization_code,
            &req.code_verifier,
            &req.redirect_uri,
        )
        .await?;

    let mut tx = state.db.begin_public_tx().await?;
    let user = match user_repo::find_user_by_sso(&mut tx, &identity.provider, &identity.subject_id)
        .await?
    {
        Some(existing) => existing,
        None => {
            let by_email = match identity.email.as_deref() {
                Some(em) => user_repo::find_user_by_identifier(&mut tx, em).await?,
                None => None,
            };
            match by_email {
                Some(existing) => existing,
                None => {
                    user_repo::create_patient_user(
                        &mut tx,
                        identity.email.as_deref(),
                        None,
                        None,
                        &identity.provider,
                        Some(&identity.subject_id),
                        &identity.full_name,
                        None,
                        ctx.locale,
                        "Asia/Riyadh",
                        "Active",
                    )
                    .await?
                }
            }
        }
    };

    ensure_account_can_sign_in(&user)?;

    if user.mfa_enabled {
        let _ = tx.rollback().await;
        return build_mfa_challenge_response(
            state,
            user.id,
            req.device_name,
            req.device_os,
            Some("Web".to_string()),
        );
    }

    user_repo::record_successful_login(&mut tx, user.id).await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    issue_session_and_tokens(
        state,
        ctx,
        user,
        false,
        req.device_name.as_deref(),
        req.device_os.as_deref(),
        Some("Web"),
    )
    .await
}
