use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Canonical platform roles aligned with PostgreSQL `user_role` + `Guest` (SCR-006).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ActorRole {
    Patient,
    Doctor,
    Nurse,
    Receptionist,
    BillingSpecialist,
    Admin,
    Guest,
}

impl ActorRole {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Patient => "Patient",
            Self::Doctor => "Doctor",
            Self::Nurse => "Nurse",
            Self::Receptionist => "Receptionist",
            Self::BillingSpecialist => "BillingSpecialist",
            Self::Admin => "Admin",
            Self::Guest => "Guest",
        }
    }

    pub fn parse_pg_str(s: &str) -> Option<Self> {
        match s {
            "Patient" => Some(Self::Patient),
            "Doctor" => Some(Self::Doctor),
            "Nurse" => Some(Self::Nurse),
            "Receptionist" => Some(Self::Receptionist),
            "BillingSpecialist" => Some(Self::BillingSpecialist),
            "Admin" => Some(Self::Admin),
            "Guest" => Some(Self::Guest),
            _ => None,
        }
    }

    pub fn is_clinician(self) -> bool {
        matches!(self, Self::Doctor | Self::Nurse)
    }

    pub fn is_clinic_staff_or_doctor(self) -> bool {
        matches!(
            self,
            Self::Doctor | Self::Nurse | Self::Receptionist | Self::BillingSpecialist | Self::Admin
        )
    }
}

/// Verified Ed25519 Access JWT claims (15-min TTL, AD-11/NFR-1.1).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessTokenClaims {
    pub sub: Uuid,
    pub sid: Uuid,
    pub jti: Uuid,
    pub iss: String,
    pub iat: i64,
    pub exp: i64,
    pub role: ActorRole,
    pub clinic_ids: Vec<Uuid>,
    pub is_platform_admin: bool,
    pub patient_id: Option<Uuid>,
    pub doctor_id: Option<Uuid>,
    pub mfa: bool,
}

/// Short-lived (5-min) MFA challenge token claims issued when `mfa_enabled == true`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfaChallengeClaims {
    pub sub: Uuid,
    pub jti: Uuid,
    pub iss: String,
    pub iat: i64,
    pub exp: i64,
    pub purpose: String,
    pub device_name: Option<String>,
    pub device_os: Option<String>,
    pub device_type: Option<String>,
}

/// Scoped single-session Guest JWT claims minted via `POST /public/guest-invites/{token}/join` (`SCR-006`).
/// Strictly restricted to `video_session.{video_session_id}` and guest-allowed session endpoints.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuestSessionClaims {
    pub sub: Uuid,
    pub jti: Uuid,
    pub iss: String,
    pub iat: i64,
    pub exp: i64,
    pub role: ActorRole,
    pub purpose: String,
    pub clinic_id: Uuid,
    pub video_session_id: Uuid,
    pub participant_id: Uuid,
    pub participant_role: String,
    pub display_name: String,
}

/// Request-scoped RLS & audit context bound to every PostgreSQL transaction via `SET LOCAL app.*`.
#[derive(Debug, Clone, Default)]
pub struct RequestContext {
    pub request_id: Uuid,
    pub session_id: Option<Uuid>,
    pub token_jti: Option<Uuid>,
    pub token_exp: Option<i64>,
    pub clinic_id: Option<Uuid>,
    pub clinic_ids: Vec<Uuid>,
    pub user_id: Option<Uuid>,
    pub role: Option<ActorRole>,
    pub patient_id: Option<Uuid>,
    pub doctor_id: Option<Uuid>,
    pub break_glass_event_id: Option<Uuid>,
    pub break_glass_patient_id: Option<Uuid>,
    pub break_glass_expires_at: Option<DateTime<Utc>>,
    pub video_session_id: Option<Uuid>,
    pub participant_id: Option<Uuid>,
    pub is_platform_admin: bool,
    pub mfa_verified: bool,
    pub locale: Locale,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub idempotency_key: Option<String>,
    pub if_match: Option<String>,
}

impl RequestContext {
    pub fn require_user_id(&self) -> Result<Uuid, crate::shared::error::DomainError> {
        self.user_id.ok_or_else(|| {
            crate::shared::error::DomainError::Unauthorized("Authentication required".to_string())
        })
    }

    pub fn require_clinic_id(&self) -> Result<Uuid, crate::shared::error::DomainError> {
        self.clinic_id.ok_or_else(|| {
            crate::shared::error::DomainError::Validation(
                "X-Clinic-Id header is required for clinic-scoped operations".to_string(),
            )
        })
    }

    pub fn is_break_glass_active(&self) -> bool {
        self.break_glass_event_id.is_some() && self.break_glass_patient_id.is_some()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    #[default]
    En,
    Ar,
}

impl Locale {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ar => "ar",
        }
    }

    pub fn from_header(value: Option<&str>) -> Self {
        match value {
            Some(v) if v.trim().to_ascii_lowercase().starts_with("ar") => Self::Ar,
            _ => Self::En,
        }
    }
}
