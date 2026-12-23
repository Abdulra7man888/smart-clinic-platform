//! Thin HTTP route adapters for `auth_public` — aligned 1:1 with `api/openapi.yaml`.
//! Strictly adheres to SRP: extracts inputs, delegates to `services::auth::*`, and maps `DomainError`.

use crate::{
    error::ApiError,
    middleware::auth::{AuthContext, PublicContext},
    services::{auth, guest_invites, prescriptions_fulfillment},
    state::AppState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, post},
    Json, Router,
};
use clinic_domain::consultations_media::{
    video::{AcceptGuestInviteRequest, GuestInviteInfoView},
    waiting_room::LiveKitJoinCredentialsView,
};
use clinic_domain::identity_tenancy::auth_models::{
    AuthTokenResponse, LoginRequest, MfaConfirmRequest, MfaConfirmResponse, MfaDisableRequest,
    MfaSetupResponse, MfaVerifyRequest, PasswordResetAcceptedResponse, PasswordResetConfirmRequest,
    PasswordResetRequestPayload, RefreshTokenRequest, RegisterRequest, RegisterResponse,
    ResendOtpRequest, ResendOtpResponse, SsoExchangeRequest, VerifyOtpRequest,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/login", post(auth_login))
        .route("/auth/logout", post(auth_logout))
        .route("/auth/mfa", delete(auth_mfa_disable))
        .route("/auth/mfa/confirm", post(auth_mfa_confirm))
        .route("/auth/mfa/setup", post(auth_mfa_setup))
        .route("/auth/mfa/verify", post(auth_mfa_verify))
        .route("/auth/otp/resend", post(auth_resend_otp))
        .route("/auth/otp/verify", post(auth_verify_otp))
        .route(
            "/auth/password-reset/confirm",
            post(auth_password_reset_confirm),
        )
        .route(
            "/auth/password-reset/request",
            post(auth_password_reset_request),
        )
        .route("/auth/refresh", post(auth_refresh))
        .route("/auth/register", post(auth_register))
        .route("/auth/sso/exchange", post(auth_sso_exchange))
        .route(
            "/public/guest-invites/:token",
            get(public_inspect_guest_invite),
        )
        .route(
            "/public/guest-invites/:token/join",
            post(public_accept_guest_invite),
        )
        .route(
            "/public/prescriptions/verify/:qrHash",
            get(public_verify_prescription_by_qr),
        )
}

async fn auth_register(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Json(req): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<RegisterResponse>), ApiError> {
    let resp = auth::registration::register(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::CREATED, Json(resp)))
}

async fn auth_login(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Json(req): Json<LoginRequest>,
) -> Result<Json<AuthTokenResponse>, ApiError> {
    let resp = auth::login::login(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

async fn auth_sso_exchange(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Json(req): Json<SsoExchangeRequest>,
) -> Result<Json<AuthTokenResponse>, ApiError> {
    let resp = auth::login::sso_exchange(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

async fn auth_verify_otp(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Json(req): Json<VerifyOtpRequest>,
) -> Result<Json<AuthTokenResponse>, ApiError> {
    let resp = auth::registration::verify_otp(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

async fn auth_resend_otp(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Json(req): Json<ResendOtpRequest>,
) -> Result<Json<ResendOtpResponse>, ApiError> {
    let resp = auth::registration::resend_otp(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

async fn auth_mfa_setup(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<Json<MfaSetupResponse>, ApiError> {
    let resp = auth::mfa::setup(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

async fn auth_mfa_confirm(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<MfaConfirmRequest>,
) -> Result<Json<MfaConfirmResponse>, ApiError> {
    let resp = auth::mfa::confirm(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

async fn auth_mfa_verify(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Json(req): Json<MfaVerifyRequest>,
) -> Result<Json<AuthTokenResponse>, ApiError> {
    let resp = auth::mfa::verify(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

async fn auth_mfa_disable(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Json(req): Json<MfaDisableRequest>,
) -> Result<StatusCode, ApiError> {
    auth::mfa::disable(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn auth_refresh(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Json(req): Json<RefreshTokenRequest>,
) -> Result<Json<AuthTokenResponse>, ApiError> {
    let resp = auth::session::refresh(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(resp))
}

async fn auth_logout(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
) -> Result<StatusCode, ApiError> {
    auth::session::logout(&state, &ctx)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn auth_password_reset_request(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Json(req): Json<PasswordResetRequestPayload>,
) -> Result<(StatusCode, Json<PasswordResetAcceptedResponse>), ApiError> {
    let resp = auth::password_reset::request_reset(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok((StatusCode::ACCEPTED, Json(resp)))
}

async fn auth_password_reset_confirm(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Json(req): Json<PasswordResetConfirmRequest>,
) -> Result<StatusCode, ApiError> {
    auth::password_reset::confirm_reset(&state, &ctx, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(StatusCode::NO_CONTENT)
}

/// GET /public/guest-invites/{token} — Validate scoped multi-party video invite token before joining (SCR-006)
async fn public_inspect_guest_invite(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Path(token): Path<String>,
) -> Result<Json<GuestInviteInfoView>, ApiError> {
    let info = guest_invites::inspect_guest_invite(&state, &token)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(info))
}

/// POST /public/guest-invites/{token}/join — Accept guest privacy notice and mint scoped LiveKit + WebSocket guest tokens (SCR-006)
async fn public_accept_guest_invite(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Path(token): Path<String>,
    Json(req): Json<AcceptGuestInviteRequest>,
) -> Result<Json<LiveKitJoinCredentialsView>, ApiError> {
    let creds = guest_invites::accept_guest_invite(&state, &ctx, &token, req)
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(creds))
}

/// GET /public/prescriptions/verify/{qrHash} — Minimal non-PHI public eRx QR verification (SCR-005)
async fn public_verify_prescription_by_qr(
    State(state): State<AppState>,
    PublicContext(ctx): PublicContext,
    Path(qr_hash): Path<String>,
) -> Result<
    Json<clinic_domain::prescriptions_labs::prescriptions::PublicPrescriptionVerificationView>,
    ApiError,
> {
    let verified =
        prescriptions_fulfillment::public_verify_prescription_by_qr(&state, &ctx, &qr_hash)
            .await
            .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(verified))
}
