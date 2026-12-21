use crate::shared::auth::{ActorRole, Locale};
use crate::shared::error::DomainError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

pub const MIN_PASSWORD_LEN: usize = 12;
pub const MAX_FAILED_LOGIN_ATTEMPTS: i16 = 5;
pub const ACCOUNT_LOCKOUT_MINUTES: i64 = 15;
pub const OTP_TTL_MINUTES: i64 = 10;
pub const OTP_RESEND_COOLDOWN_SECONDS: u64 = 60;
pub const OTP_MAX_ATTEMPTS: i16 = 5;

#[derive(Debug, Clone, Deserialize)]
pub struct RegisterRequest {
    pub email: Option<String>,
    pub phone: Option<String>,
    pub password: String,
    pub full_name: String,
    pub full_name_ar: Option<String>,
    #[serde(default)]
    pub preferred_locale: Locale,
    #[serde(default = "default_timezone")]
    pub preferred_timezone: String,
}

fn default_timezone() -> String {
    "Asia/Riyadh".to_string()
}

impl RegisterRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        let has_email = self
            .email
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let has_phone = self
            .phone
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if !has_email && !has_phone {
            return Err(DomainError::validation_field(
                "email",
                "CONTACT_REQUIRED",
                "Either email or phone must be provided",
            ));
        }
        if let Some(email) = &self.email {
            let trimmed = email.trim();
            if !trimmed.is_empty() && (!trimmed.contains('@') || trimmed.len() > 254) {
                return Err(DomainError::validation_field(
                    "email",
                    "INVALID_EMAIL",
                    "Provide a valid email address",
                ));
            }
        }
        if self.password.len() < MIN_PASSWORD_LEN {
            return Err(DomainError::validation_field(
                "password",
                "PASSWORD_TOO_SHORT",
                format!("Password must be at least {MIN_PASSWORD_LEN} characters"),
            ));
        }
        let name = self.full_name.trim();
        if name.is_empty() || name.len() > 200 {
            return Err(DomainError::validation_field(
                "full_name",
                "INVALID_NAME",
                "Full name is required (max 200 characters)",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RegisterResponse {
    pub user_id: Uuid,
    pub verification_id: Uuid,
    pub account_status: String,
    pub otp_channel: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoginRequest {
    pub identifier: String,
    pub password: String,
    pub device_name: Option<String>,
    pub device_os: Option<String>,
    pub device_type: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SsoExchangeRequest {
    pub provider: String,
    pub authorization_code: String,
    pub code_verifier: String,
    pub redirect_uri: String,
    pub device_name: Option<String>,
    pub device_os: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VerifyOtpRequest {
    pub verification_id: Uuid,
    pub code: String,
    pub purpose: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResendOtpRequest {
    pub verification_id: Uuid,
    pub purpose: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResendOtpResponse {
    pub verification_id: Uuid,
    pub retry_after_seconds: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MfaSetupResponse {
    pub otpauth_uri: String,
    pub secret_masked: String,
    pub backup_codes: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MfaConfirmRequest {
    pub totp_code: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MfaConfirmResponse {
    pub mfa_enabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MfaVerifyRequest {
    pub mfa_challenge_token: String,
    pub code: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MfaDisableRequest {
    pub current_password: String,
    pub totp_code: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RefreshTokenRequest {
    pub refresh_token: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PasswordResetRequestPayload {
    pub identifier: String,
    pub channel: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PasswordResetAcceptedResponse {
    pub accepted: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PasswordResetConfirmRequest {
    pub token: String,
    pub new_password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfile {
    pub id: Uuid,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub sso_provider: String,
    pub role: ActorRole,
    pub full_name: String,
    pub full_name_ar: Option<String>,
    pub avatar_url: Option<String>,
    pub preferred_locale: Locale,
    pub preferred_timezone: String,
    pub theme_preference: String,
    pub notification_preferences: Value,
    pub mfa_enabled: bool,
    pub account_status: String,
    pub last_login_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_platform_admin: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clinic_ids: Option<Vec<Uuid>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub patient_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doctor_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AuthTokenResponse {
    pub mfa_required: bool,
    pub mfa_challenge_token: Option<String>,
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
    pub expires_in_seconds: Option<u64>,
    pub user: Option<UserProfile>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateCurrentUserRequest {
    pub full_name: Option<String>,
    pub full_name_ar: Option<String>,
    pub preferred_locale: Option<Locale>,
    pub preferred_timezone: Option<String>,
    pub theme_preference: Option<String>,
    pub notification_preferences: Option<Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UserSessionView {
    pub id: Uuid,
    pub device_name: Option<String>,
    pub device_os: Option<String>,
    pub device_type: Option<String>,
    pub ip_address: Option<String>,
    pub last_active_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub is_current: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct UserSessionsResponse {
    pub data: Vec<UserSessionView>,
}

/// Pure domain helper deriving `PlatformAdmin` per locked Decision D1:
/// `users.role == Admin && active_staff_members.is_empty()`.
pub fn derive_is_platform_admin(role: ActorRole, has_active_staff_membership: bool) -> bool {
    role == ActorRole::Admin && !has_active_staff_membership
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_admin_only_when_admin_without_clinic_staff_membership() {
        assert!(derive_is_platform_admin(ActorRole::Admin, false));
        assert!(!derive_is_platform_admin(ActorRole::Admin, true));
        assert!(!derive_is_platform_admin(ActorRole::Doctor, false));
        assert!(!derive_is_platform_admin(ActorRole::Patient, false));
    }

    #[test]
    fn register_validation_enforces_contact_and_password_length() {
        let bad = RegisterRequest {
            email: None,
            phone: None,
            password: "short".to_string(),
            full_name: "Sara".to_string(),
            full_name_ar: None,
            preferred_locale: Locale::En,
            preferred_timezone: "Asia/Riyadh".to_string(),
        };
        assert!(bad.validate().is_err());

        let good = RegisterRequest {
            email: Some("sara@example.com".to_string()),
            phone: None,
            password: "StrongPassword123!".to_string(),
            full_name: "Sara Al-Mansour".to_string(),
            full_name_ar: Some("سارة المنصور".to_string()),
            preferred_locale: Locale::En,
            preferred_timezone: "Asia/Riyadh".to_string(),
        };
        assert!(good.validate().is_ok());
    }
}
