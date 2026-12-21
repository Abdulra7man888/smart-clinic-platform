use crate::state::AppState;
use chrono::{Duration, Utc};
use clinic_domain::identity_tenancy::auth_models::{AuthTokenResponse, RefreshTokenRequest};
use clinic_domain::shared::{
    auth::{AccessTokenClaims, RequestContext},
    error::DomainError,
};
use clinic_infra::{
    db::emit_audit_log,
    repos::{session_repo, user_repo},
    security::cipher::{generate_random_token_hex, sha256_hex},
};
use serde_json::json;
use uuid::Uuid;

const ROTATED_TOKEN_TRACK_TTL_SECONDS: u64 = 60 * 60 * 24 * 7;

/// Rotates refresh token, tracks rotated token hashes in Redis/fallback for O(1) reuse detection,
/// and revokes the entire session family + emits `High` `AuthFailed` alert on reuse.
pub async fn refresh(
    state: &AppState,
    ctx: &RequestContext,
    req: RefreshTokenRequest,
) -> Result<AuthTokenResponse, DomainError> {
    let raw_token = req.refresh_token.trim();
    if raw_token.is_empty() {
        return Err(DomainError::Unauthorized(
            "Refresh token is required".to_string(),
        ));
    }
    let token_hash = sha256_hex(raw_token);

    let mut resolve_tx = state.db.begin_public_tx().await?;
    let maybe_resolved =
        session_repo::resolve_refresh_session(&mut resolve_tx, &token_hash).await?;
    let _ = resolve_tx.rollback().await;

    let Some(resolved) = maybe_resolved else {
        // Check if this hash belongs to a previously rotated token -> trigger family-wide revocation!
        if let Some(meta) = state
            .cache
            .get_string(&format!("rotated_rt:{token_hash}"))
            .await
        {
            handle_rotated_token_reuse(state, ctx, &meta).await;
        }
        return Err(DomainError::UnauthorizedWithReason {
            detail: "Refresh token is invalid or has already been rotated".to_string(),
            reason: "SESSION_REVOKED",
        });
    };

    let user_ctx = RequestContext {
        user_id: Some(resolved.user_id),
        role: Some(resolved.user_role),
        ..ctx.clone()
    };
    let mut tx = state.db.begin_tx(&user_ctx).await?;

    if resolved.revoked_at.is_some() {
        let revoked_ids = session_repo::revoke_all_user_sessions(&mut tx, resolved.user_id).await?;
        let _ = emit_audit_log(
            &mut tx,
            &user_ctx,
            "AuthFailed",
            "High",
            "UserSession",
            Some(resolved.session_id),
            None,
            "Denied",
            json!({ "reason": "revoked_refresh_token_reuse", "action": "family_revoked" }),
        )
        .await;
        tx.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        invalidate_sessions_in_cache(state, &revoked_ids).await;
        return Err(DomainError::UnauthorizedWithReason {
            detail: "Session security alert: revoked refresh token reuse detected".to_string(),
            reason: "SESSION_REVOKED",
        });
    }

    if resolved.expires_at <= Utc::now() {
        return Err(DomainError::UnauthorizedWithReason {
            detail: "Refresh token expired".to_string(),
            reason: "TOKEN_EXPIRED",
        });
    }

    let new_refresh = generate_random_token_hex();
    let new_expires_at = Utc::now() + Duration::seconds(state.tokens.refresh_ttl_seconds() as i64);
    let rotated = session_repo::rotate_user_session(
        &mut tx,
        resolved.session_id,
        &sha256_hex(&new_refresh),
        new_expires_at,
    )
    .await?;

    if !rotated {
        return Err(DomainError::UnauthorizedWithReason {
            detail: "Session is no longer active".to_string(),
            reason: "SESSION_REVOKED",
        });
    }

    let user = user_repo::find_user_by_id(&mut tx, resolved.user_id)
        .await?
        .ok_or_else(|| DomainError::Unauthorized("Account not found".to_string()))?;
    let login_ctx = user_repo::resolve_login_context(&mut tx, user.id, user.role).await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    // Record old hash so any replay of this rotated token revokes the entire session family
    state
        .cache
        .set_string(
            &format!("rotated_rt:{token_hash}"),
            format!("{}:{}", resolved.user_id, resolved.session_id),
            ROTATED_TOKEN_TRACK_TTL_SECONDS,
        )
        .await;

    let now = Utc::now().timestamp();
    let access_ttl = state.tokens.access_ttl_seconds();
    let access_token = state.tokens.mint_access_token(&AccessTokenClaims {
        sub: user.id,
        sid: resolved.session_id,
        jti: Uuid::now_v7(),
        iss: state.tokens.issuer().to_string(),
        iat: now,
        exp: now + access_ttl as i64,
        role: user.role,
        clinic_ids: login_ctx.clinic_ids.clone(),
        is_platform_admin: login_ctx.is_platform_admin,
        patient_id: login_ctx.patient_id,
        doctor_id: login_ctx.doctor_id,
        mfa: user.mfa_enabled,
    })?;

    Ok(AuthTokenResponse {
        mfa_required: false,
        mfa_challenge_token: None,
        access_token: Some(access_token),
        refresh_token: Some(new_refresh),
        expires_in_seconds: Some(access_ttl),
        user: Some(user_repo::user_record_to_profile(&user, Some(&login_ctx))),
    })
}

async fn handle_rotated_token_reuse(state: &AppState, ctx: &RequestContext, meta: &str) {
    let mut parts = meta.split(':');
    let Some(user_id) = parts.next().and_then(|s| Uuid::parse_str(s).ok()) else {
        return;
    };
    let session_id = parts.next().and_then(|s| Uuid::parse_str(s).ok());
    let user_ctx = RequestContext {
        user_id: Some(user_id),
        ..ctx.clone()
    };
    if let Ok(mut tx) = state.db.begin_tx(&user_ctx).await {
        if let Ok(revoked_ids) = session_repo::revoke_all_user_sessions(&mut tx, user_id).await {
            let _ = emit_audit_log(
                &mut tx,
                &user_ctx,
                "AuthFailed",
                "High",
                "UserSession",
                session_id,
                None,
                "Denied",
                json!({ "reason": "rotated_refresh_token_reuse", "action": "family_revoked" }),
            )
            .await;
            if tx.commit().await.is_ok() {
                invalidate_sessions_in_cache(state, &revoked_ids).await;
            }
        }
    }
}

pub async fn logout(state: &AppState, ctx: &RequestContext) -> Result<(), DomainError> {
    let user_id = ctx.require_user_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    if let Some(sid) = ctx.session_id {
        session_repo::revoke_session_by_id(&mut tx, sid).await?;
    }
    emit_audit_log(
        &mut tx,
        ctx,
        "AuthLogout",
        "Info",
        "User",
        Some(user_id),
        ctx.patient_id,
        "Success",
        json!({ "session_id": ctx.session_id }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    let ttl = ctx
        .token_exp
        .map(|exp| (exp - Utc::now().timestamp()).max(60) as u64)
        .unwrap_or_else(|| state.tokens.access_ttl_seconds());
    if let Some(jti) = ctx.token_jti {
        state.cache.revoke_jti(jti, ttl).await;
    }
    if let Some(sid) = ctx.session_id {
        state.cache.revoke_session(sid, ttl).await;
    }
    Ok(())
}

pub async fn invalidate_sessions_in_cache(state: &AppState, session_ids: &[Uuid]) {
    let ttl = state.tokens.access_ttl_seconds();
    for &sid in session_ids {
        state.cache.revoke_session(sid, ttl).await;
    }
}
