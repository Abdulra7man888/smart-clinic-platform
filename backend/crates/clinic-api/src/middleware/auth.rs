use crate::{error::ApiError, state::AppState};
use axum::{
    async_trait,
    extract::FromRequestParts,
    http::{header, request::Parts, Method},
};
use clinic_domain::shared::{
    auth::{ActorRole, Locale, RequestContext},
    error::DomainError,
};
use clinic_infra::repos::{break_glass_repo, rebac_repo, session_repo};
use uuid::Uuid;

/// Unauthenticated request context extractor (for `/auth/*` and `/public/*` endpoints).
/// Enforces per-IP Redis GCRA rate limiting and parses request metadata (`Accept-Language`, IP, UA).
pub struct PublicContext(pub RequestContext);

#[async_trait]
impl FromRequestParts<AppState> for PublicContext {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let request_id = extract_request_id(parts);
        let ip = extract_client_ip(parts);

        let rl_key = format!(
            "pub:{}:{}",
            parts.uri.path(),
            ip.as_deref().unwrap_or("unknown")
        );
        let decision = state.rate_limiter.check_gcra(&rl_key, 60, 60, 20).await;
        if !decision.allowed {
            return Err(ApiError::new(
                DomainError::RateLimited {
                    retry_after_seconds: decision.retry_after_seconds,
                },
                request_id,
            ));
        }

        let ctx = RequestContext {
            request_id,
            locale: Locale::from_header(header_str(parts, header::ACCEPT_LANGUAGE.as_str())),
            ip_address: ip,
            user_agent: header_str(parts, header::USER_AGENT.as_str()).map(ToString::to_string),
            idempotency_key: header_str(parts, "idempotency-key").map(ToString::to_string),
            if_match: header_str(parts, header::IF_MATCH.as_str()).map(ToString::to_string),
            ..Default::default()
        };
        Ok(Self(ctx))
    }
}

/// Authenticated Zero-Trust request context extractor implementing System Architecture Section 4:
/// - Verifies Ed25519 Bearer JWT (`iss`, `exp`)
/// - Checks Redis JTI revocation (falling back to PostgreSQL `user_sessions` if Redis is degraded)
/// - Enforces per-user GCRA rate limiting
/// - Validates `X-Clinic-Id` against JWT `clinic_ids` (or `is_platform_admin`)
/// - Validates `X-Patient-Profile-Id` depth-1 dependent ownership for Patients
/// - Validates `X-Break-Glass-Id` Read-Only EHR session for Doctors/Nurses (`403 BREAK_GLASS_READ_ONLY` on writes)
pub struct AuthContext(pub RequestContext);

#[async_trait]
impl FromRequestParts<AppState> for AuthContext {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let request_id = extract_request_id(parts);
        let bearer = header_str(parts, header::AUTHORIZATION.as_str())
            .and_then(|v| {
                v.strip_prefix("Bearer ")
                    .or_else(|| v.strip_prefix("bearer "))
            })
            .ok_or_else(|| {
                ApiError::new(
                    DomainError::Unauthorized("Missing Bearer authorization token".to_string()),
                    request_id,
                )
            })?;

        let claims = state
            .tokens
            .verify_access_token(bearer)
            .map_err(|e| ApiError::new(e, request_id))?;

        // Check Redis JTI & session-level revocation; fall back to PostgreSQL user_sessions if degraded (Decision D5)
        let jti_status = state.cache.is_jti_revoked(claims.jti).await;
        let sid_status = state.cache.is_session_revoked(claims.sid).await;
        if jti_status == Some(true) || sid_status == Some(true) {
            return Err(ApiError::new(
                DomainError::UnauthorizedWithReason {
                    detail: "Session has been revoked".to_string(),
                    reason: "SESSION_REVOKED",
                },
                request_id,
            ));
        }
        if jti_status.is_none() || sid_status.is_none() {
            let probe_ctx = RequestContext {
                request_id,
                user_id: Some(claims.sub),
                role: Some(claims.role),
                ..Default::default()
            };
            let mut tx = state
                .db
                .begin_tx(&probe_ctx)
                .await
                .map_err(|e| ApiError::new(e, request_id))?;
            let active = session_repo::is_session_active(&mut tx, claims.sid)
                .await
                .map_err(|e| ApiError::new(e, request_id))?;
            let _ = tx.rollback().await;
            if !active {
                return Err(ApiError::new(
                    DomainError::UnauthorizedWithReason {
                        detail: "Session has been revoked or expired".to_string(),
                        reason: "SESSION_REVOKED",
                    },
                    request_id,
                ));
            }
        }

        // Per-user GCRA rate limit
        let rl_key = format!("usr:{}", claims.sub);
        let decision = state.rate_limiter.check_gcra(&rl_key, 240, 60, 60).await;
        if !decision.allowed {
            return Err(ApiError::new(
                DomainError::RateLimited {
                    retry_after_seconds: decision.retry_after_seconds,
                },
                request_id,
            ));
        }

        // Resolve & validate X-Clinic-Id against authoritative JWT clinic_ids
        let requested_clinic = parse_uuid_header(parts, "x-clinic-id", request_id)?;
        let effective_clinic = if let Some(cid) = requested_clinic {
            if claims.role.is_clinic_staff_or_doctor()
                && !claims.is_platform_admin
                && !claims.clinic_ids.contains(&cid)
            {
                return Err(ApiError::new(
                    DomainError::RebacForbidden {
                        detail: "You are not authorized for the requested clinic workspace"
                            .to_string(),
                        break_glass_eligible: false,
                        target_patient_id: None,
                    },
                    request_id,
                ));
            }
            Some(cid)
        } else if claims.clinic_ids.len() == 1 {
            Some(claims.clinic_ids[0])
        } else {
            None
        };

        let mut ctx = RequestContext {
            request_id,
            session_id: Some(claims.sid),
            token_jti: Some(claims.jti),
            token_exp: Some(claims.exp),
            clinic_id: effective_clinic,
            clinic_ids: claims.clinic_ids.clone(),
            user_id: Some(claims.sub),
            role: Some(claims.role),
            patient_id: claims.patient_id,
            doctor_id: claims.doctor_id,
            is_platform_admin: claims.is_platform_admin,
            mfa_verified: claims.mfa,
            locale: Locale::from_header(header_str(parts, header::ACCEPT_LANGUAGE.as_str())),
            ip_address: extract_client_ip(parts),
            user_agent: header_str(parts, header::USER_AGENT.as_str()).map(ToString::to_string),
            idempotency_key: header_str(parts, "idempotency-key").map(ToString::to_string),
            if_match: header_str(parts, header::IF_MATCH.as_str()).map(ToString::to_string),
            ..Default::default()
        };

        // Patient dependent profile switching (`X-Patient-Profile-Id`)
        if claims.role == ActorRole::Patient {
            if let Some(target_pid) = parse_uuid_header(parts, "x-patient-profile-id", request_id)?
            {
                let Some(primary_pid) = claims.patient_id else {
                    return Err(ApiError::new(
                        DomainError::RebacForbidden {
                            detail: "No primary patient profile associated with this account"
                                .to_string(),
                            break_glass_eligible: false,
                            target_patient_id: None,
                        },
                        request_id,
                    ));
                };
                if target_pid != primary_pid {
                    let mut tx = state
                        .db
                        .begin_tx(&ctx)
                        .await
                        .map_err(|e| ApiError::new(e, request_id))?;
                    let allowed =
                        rebac_repo::patient_can_access_target(&mut tx, primary_pid, target_pid)
                            .await
                            .map_err(|e| ApiError::new(e, request_id))?;
                    let _ = tx.rollback().await;
                    if !allowed {
                        return Err(ApiError::new(
                            DomainError::RebacForbidden {
                                detail: "Requested patient profile is not a managed dependent"
                                    .to_string(),
                                break_glass_eligible: false,
                                target_patient_id: None,
                            },
                            request_id,
                        ));
                    }
                    ctx.patient_id = Some(target_pid);
                }
            }
        }

        // Clinician Break-Glass Read-Only EHR override (`X-Break-Glass-Id`, AD-12)
        if let Some(bg_id) = parse_uuid_header(parts, "x-break-glass-id", request_id)? {
            if !claims.role.is_clinician() {
                return Err(ApiError::new(
                    DomainError::RebacForbidden {
                        detail: "Break-Glass override is restricted to Doctor and Nurse roles"
                            .to_string(),
                        break_glass_eligible: false,
                        target_patient_id: None,
                    },
                    request_id,
                ));
            }
            if state.cache.is_break_glass_revoked(bg_id).await == Some(true) {
                return Err(ApiError::new(
                    DomainError::RebacForbidden {
                        detail: "Break-Glass session has been revoked".to_string(),
                        break_glass_eligible: true,
                        target_patient_id: None,
                    },
                    request_id,
                ));
            }
            let mut tx = state
                .db
                .begin_tx(&ctx)
                .await
                .map_err(|e| ApiError::new(e, request_id))?;
            let grant = break_glass_repo::get_active_break_glass_grant(&mut tx, bg_id, claims.sub)
                .await
                .map_err(|e| ApiError::new(e, request_id))?;
            let _ = tx.rollback().await;

            let Some(grant) = grant else {
                return Err(ApiError::new(
                    DomainError::RebacForbidden {
                        detail: "Break-Glass session is invalid, expired, or revoked".to_string(),
                        break_glass_eligible: true,
                        target_patient_id: None,
                    },
                    request_id,
                ));
            };

            // Strictly Read-Only EHR scope: block all mutations except early self-revocation
            let is_self_revoke = parts.method == Method::POST
                && parts
                    .uri
                    .path()
                    .ends_with(&format!("/compliance/break-glass/{bg_id}/revoke"));
            if !matches!(parts.method, Method::GET | Method::HEAD) && !is_self_revoke {
                return Err(ApiError::new(
                    DomainError::BreakGlassReadOnly {
                        active_break_glass_id: Some(grant.id),
                        expires_at: Some(grant.expires_at),
                    },
                    request_id,
                ));
            }

            ctx.break_glass_event_id = Some(grant.id);
            ctx.break_glass_patient_id = Some(grant.patient_id);
            ctx.break_glass_expires_at = Some(grant.expires_at);
        }

        Ok(Self(ctx))
    }
}

/// Request context extractor for endpoints accepting either a standard User Access JWT
/// (`bearerAuth`) OR a single-session Guest JWT (`guestInviteToken`, `SCR-006`).
/// Strictly enforces that Guest JWTs can only carry `ActorRole::Guest` + their bound
/// `video_session_id` / `participant_id` and can NEVER access non-video endpoints.
pub struct VideoAuthContext(pub RequestContext);

#[async_trait]
impl FromRequestParts<AppState> for VideoAuthContext {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let request_id = extract_request_id(parts);
        let bearer = header_str(parts, header::AUTHORIZATION.as_str())
            .and_then(|v| {
                v.strip_prefix("Bearer ")
                    .or_else(|| v.strip_prefix("bearer "))
            })
            .ok_or_else(|| {
                ApiError::new(
                    DomainError::Unauthorized("Missing Bearer authorization token".to_string()),
                    request_id,
                )
            })?;

        match state.tokens.verify_guest_session_token(bearer) {
            Ok(guest) => {
                if state.cache.is_jti_revoked(guest.jti).await == Some(true) {
                    return Err(ApiError::new(
                        DomainError::UnauthorizedWithReason {
                            detail: "Guest session token has been revoked".to_string(),
                            reason: "SESSION_REVOKED",
                        },
                        request_id,
                    ));
                }
                let rl_key = format!("gst:{}", guest.participant_id);
                let decision = state.rate_limiter.check_gcra(&rl_key, 240, 60, 60).await;
                if !decision.allowed {
                    return Err(ApiError::new(
                        DomainError::RateLimited {
                            retry_after_seconds: decision.retry_after_seconds,
                        },
                        request_id,
                    ));
                }
                return Ok(Self(RequestContext {
                    request_id,
                    token_jti: Some(guest.jti),
                    token_exp: Some(guest.exp),
                    clinic_id: Some(guest.clinic_id),
                    clinic_ids: vec![guest.clinic_id],
                    user_id: None,
                    role: Some(ActorRole::Guest),
                    video_session_id: Some(guest.video_session_id),
                    participant_id: Some(guest.participant_id),
                    locale: Locale::from_header(header_str(
                        parts,
                        header::ACCEPT_LANGUAGE.as_str(),
                    )),
                    ip_address: extract_client_ip(parts),
                    user_agent: header_str(parts, header::USER_AGENT.as_str())
                        .map(ToString::to_string),
                    idempotency_key: header_str(parts, "idempotency-key").map(ToString::to_string),
                    if_match: header_str(parts, header::IF_MATCH.as_str()).map(ToString::to_string),
                    ..Default::default()
                }));
            }
            Err(
                err @ DomainError::UnauthorizedWithReason {
                    reason: "TOKEN_EXPIRED",
                    ..
                },
            ) => return Err(ApiError::new(err, request_id)),
            Err(_) => {}
        }

        let AuthContext(ctx) = AuthContext::from_request_parts(parts, state).await?;
        Ok(Self(ctx))
    }
}

fn extract_request_id(parts: &Parts) -> Uuid {
    parts
        .extensions
        .get::<Uuid>()
        .copied()
        .unwrap_or_else(Uuid::now_v7)
}

fn header_str<'a>(parts: &'a Parts, name: &str) -> Option<&'a str> {
    parts.headers.get(name).and_then(|v| v.to_str().ok())
}

fn parse_uuid_header(
    parts: &Parts,
    name: &str,
    request_id: Uuid,
) -> Result<Option<Uuid>, ApiError> {
    let Some(raw) = header_str(parts, name) else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    Uuid::parse_str(trimmed).map(Some).map_err(|_| {
        ApiError::new(
            DomainError::validation_field(name, "INVALID_UUID", format!("Invalid UUID in {name}")),
            request_id,
        )
    })
}

fn extract_client_ip(parts: &Parts) -> Option<String> {
    header_str(parts, "x-forwarded-for")
        .and_then(|v| v.split(',').next())
        .or_else(|| header_str(parts, "x-real-ip"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
