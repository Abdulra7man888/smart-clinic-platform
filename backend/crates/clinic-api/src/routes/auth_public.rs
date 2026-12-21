//! Route skeleton for `auth_public` — generated 1:1 from `api/openapi.yaml`.
//! Every OpenAPI operation is pre-registered so no endpoint is missed across Milestones 1–4.

use crate::{error::ApiError, state::AppState};
use axum::{
    routing::{delete, get, post},
    Router,
};
use clinic_domain::shared::error::DomainError;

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

/// POST /auth/login [Milestone 1] — Sign in with email/phone + password (SCR-001)
async fn auth_login() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /auth/login",
    }))
}
/// POST /auth/logout [Milestone 1] — Revoke current user session (SCR-008)
async fn auth_logout() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /auth/logout",
    }))
}
/// DELETE /auth/mfa [Milestone 1] — Disable MFA after password/TOTP re-verification (SCR-008; blocked for Admin/Doctor if policy mandates MFA)
async fn auth_mfa_disable() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "DELETE /auth/mfa",
    }))
}
/// POST /auth/mfa/confirm [Milestone 1] — Confirm initial TOTP code to activate MFA (SCR-002, SCR-008)
async fn auth_mfa_confirm() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /auth/mfa/confirm",
    }))
}
/// POST /auth/mfa/setup [Milestone 1] — Initialize TOTP MFA enrollment and return provisioning URI + backup codes (SCR-002, SCR-008)
async fn auth_mfa_setup() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /auth/mfa/setup",
    }))
}
/// POST /auth/mfa/verify [Milestone 1] — Complete login MFA challenge using TOTP or backup code (SCR-001)
async fn auth_mfa_verify() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /auth/mfa/verify",
    }))
}
/// POST /auth/otp/resend [Milestone 1] — Throttled OTP resend (SCR-002)
async fn auth_resend_otp() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /auth/otp/resend",
    }))
}
/// POST /auth/otp/verify [Milestone 1] — Verify 6-digit signup/contact OTP (SCR-002)
async fn auth_verify_otp() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /auth/otp/verify",
    }))
}
/// POST /auth/password-reset/confirm [Milestone 1] — Confirm password reset token and set new Argon2id password (SCR-003)
async fn auth_password_reset_confirm() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /auth/password-reset/confirm",
    }))
}
/// POST /auth/password-reset/request [Milestone 1] — Request password reset OTP/link without account enumeration (SCR-003)
async fn auth_password_reset_request() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /auth/password-reset/request",
    }))
}
/// POST /auth/refresh [Milestone 1] — Rotate refresh token and issue fresh 15-min access JWT (SCR-001)
async fn auth_refresh() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /auth/refresh",
    }))
}
/// POST /auth/register [Milestone 1] — Register a new Patient user account & send OTP (SCR-002)
async fn auth_register() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /auth/register",
    }))
}
/// POST /auth/sso/exchange [Milestone 1] — Exchange Apple / Google / Microsoft / ClinicSSO OIDC code (PKCE) for platform tokens (SCR-001)
async fn auth_sso_exchange() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /auth/sso/exchange",
    }))
}
/// GET /public/guest-invites/{token} [Milestone 1] — Validate scoped multi-party video invite token before joining (SCR-006)
async fn public_inspect_guest_invite() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /public/guest-invites/{token}",
    }))
}
/// POST /public/guest-invites/{token}/join [Milestone 1] — Accept guest privacy notice and mint scoped LiveKit + WebSocket guest tokens (SCR-006)
async fn public_accept_guest_invite() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /public/guest-invites/{token}/join",
    }))
}
/// GET /public/prescriptions/verify/{qrHash} [Milestone 1] — Public minimal-PHI eRx QR verification backed by verify_prescription_by_qr() (SCR-005)
async fn public_verify_prescription_by_qr() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /public/prescriptions/verify/{qrHash}",
    }))
}
