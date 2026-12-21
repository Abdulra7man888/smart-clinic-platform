use http::StatusCode;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Standardized RFC 7807 Problem Details error response (`application/problem+json`).
/// Never contains raw PostgreSQL internals, SQL text, stack traces, or PHI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProblemDetails {
    #[serde(rename = "type")]
    pub type_uri: String,
    pub title: String,
    pub status: u16,
    pub detail: String,
    pub code: String,
    pub request_id: Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra: Option<serde_json::Value>,
}

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("validation error: {0}")]
    Validation(String),

    #[error("unauthorized: {0}")]
    Unauthorized(String),

    #[error("access denied (ReBAC/RBAC): {detail}")]
    RebacForbidden {
        detail: String,
        break_glass_eligible: bool,
        target_patient_id: Option<Uuid>,
    },

    #[error("break-glass session is strictly read-only")]
    BreakGlassReadOnly,

    #[error("resource not found: {0}")]
    NotFound(String),

    #[error("slot conflict: {0}")]
    SlotConflict(String),

    #[error("duplicate account")]
    DuplicateAccount,

    #[error("idempotency conflict: {0}")]
    IdempotencyConflict(String),

    #[error("concurrent modification (ETag mismatch)")]
    ConcurrentModification,

    #[error("state machine / domain invariant violation: {public_detail}")]
    StateMachineViolation {
        public_detail: String,
        internal_detail: String,
    },

    #[error("account temporarily locked")]
    AccountLocked { retry_after_seconds: u64 },

    #[error("consent update required")]
    ConsentUpdateRequired,

    #[error("rate limited")]
    RateLimited { retry_after_seconds: u64 },

    #[error("not implemented yet (milestone {milestone}): {endpoint}")]
    NotImplemented {
        milestone: u8,
        endpoint: &'static str,
    },

    /// Full internal detail is logged server-side only; HTTP clients receive a safe generic message.
    #[error("internal error: {0}")]
    Internal(String),
}

impl DomainError {
    pub fn status_code(&self) -> StatusCode {
        match self {
            Self::Validation(_) => StatusCode::BAD_REQUEST,
            Self::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            Self::RebacForbidden { .. } | Self::BreakGlassReadOnly => StatusCode::FORBIDDEN,
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::SlotConflict(_) | Self::DuplicateAccount | Self::IdempotencyConflict(_) => {
                StatusCode::CONFLICT
            }
            Self::ConcurrentModification => StatusCode::PRECONDITION_FAILED,
            Self::StateMachineViolation { .. } => StatusCode::UNPROCESSABLE_ENTITY,
            Self::AccountLocked { .. } => StatusCode::LOCKED,
            Self::ConsentUpdateRequired => StatusCode::PRECONDITION_REQUIRED,
            Self::RateLimited { .. } => StatusCode::TOO_MANY_REQUESTS,
            Self::NotImplemented { .. } => StatusCode::NOT_IMPLEMENTED,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn canonical_code(&self) -> &'static str {
        match self {
            Self::Validation(_) => "VALIDATION_ERROR",
            Self::Unauthorized(_) => "UNAUTHORIZED",
            Self::RebacForbidden { .. } => "REBAC_FORBIDDEN",
            Self::BreakGlassReadOnly => "BREAK_GLASS_READ_ONLY",
            Self::NotFound(_) => "RESOURCE_NOT_FOUND",
            Self::SlotConflict(_) => "SLOT_CONFLICT",
            Self::DuplicateAccount => "DUPLICATE_ACCOUNT",
            Self::IdempotencyConflict(_) => "IDEMPOTENCY_CONFLICT",
            Self::ConcurrentModification => "CONCURRENT_MODIFICATION",
            Self::StateMachineViolation { .. } => "STATE_MACHINE_VIOLATION",
            Self::AccountLocked { .. } => "ACCOUNT_LOCKED",
            Self::ConsentUpdateRequired => "CONSENT_UPDATE_REQUIRED",
            Self::RateLimited { .. } => "RATE_LIMITED",
            Self::NotImplemented { .. } => "NOT_IMPLEMENTED",
            Self::Internal(_) => "INTERNAL_ERROR",
        }
    }

    /// Maps PostgreSQL SQLSTATE codes (`23P01`, `23505`, `23514`, `42501`) to safe client errors
    /// while preserving full server-side diagnostics without leaking raw SQL/PHI to HTTP callers.
    pub fn from_pg_code(sqlstate: &str, constraint: Option<&str>, message: &str) -> Self {
        match sqlstate {
            "23P01" => match constraint {
                Some("excl_appointments_room_no_overlap") => Self::SlotConflict(
                    "Selected physical clinic room is already reserved for this time window"
                        .to_string(),
                ),
                _ => Self::SlotConflict(
                    "Selected doctor time slot is no longer available".to_string(),
                ),
            },
            "23505" => match constraint {
                Some("uq_users_active_email") | Some("uq_users_active_phone") => {
                    Self::DuplicateAccount
                }
                _ => Self::IdempotencyConflict(
                    "A conflicting or duplicate request was already processed".to_string(),
                ),
            },
            "23514" => Self::StateMachineViolation {
                public_detail:
                    "The requested operation violates a domain rule or lifecycle state transition"
                        .to_string(),
                internal_detail: message.to_string(),
            },
            "42501" => Self::RebacForbidden {
                detail: "Access denied by security policy".to_string(),
                break_glass_eligible: false,
                target_patient_id: None,
            },
            _ => Self::Internal(format!("pg[{sqlstate}]: {message}")),
        }
    }

    /// Produces a client-safe RFC 7807 ProblemDetails payload (redacting internal/DB errors).
    pub fn to_problem(&self, request_id: Uuid) -> ProblemDetails {
        let (safe_detail, extra) = match self {
            Self::RebacForbidden {
                detail,
                break_glass_eligible,
                target_patient_id,
            } => (
                detail.clone(),
                Some(serde_json::json!({
                    "break_glass_eligible": break_glass_eligible,
                    "target_patient_id": target_patient_id,
                })),
            ),
            Self::StateMachineViolation { public_detail, .. } => (public_detail.clone(), None),
            Self::AccountLocked { retry_after_seconds }
            | Self::RateLimited { retry_after_seconds } => (
                self.to_string(),
                Some(serde_json::json!({ "retry_after_seconds": retry_after_seconds })),
            ),
            Self::DuplicateAccount => (
                "An account with these credentials already exists. Please sign in or reset your password.".to_string(),
                None,
            ),
            Self::Internal(_) => (
                "An unexpected internal error occurred. Reference the request_id if contacting support.".to_string(),
                None,
            ),
            _ => (self.to_string(), None),
        };

        ProblemDetails {
            type_uri: format!(
                "https://api.alshifa-clinic.example/errors/{}",
                self.canonical_code()
            ),
            title: self.canonical_code().to_string(),
            status: self.status_code().as_u16(),
            detail: safe_detail,
            code: self.canonical_code().to_string(),
            request_id,
            extra,
        }
    }
}
