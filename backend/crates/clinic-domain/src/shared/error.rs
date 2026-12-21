use http::StatusCode;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Standardized RFC 7807 Problem Details error response (`application/problem+json`).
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

    #[error("idempotency conflict: {0}")]
    IdempotencyConflict(String),

    #[error("concurrent modification (ETag mismatch)")]
    ConcurrentModification,

    #[error("state machine / domain invariant violation: {0}")]
    StateMachineViolation(String),

    #[error("consent update required")]
    ConsentUpdateRequired,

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
            Self::SlotConflict(_) | Self::IdempotencyConflict(_) => StatusCode::CONFLICT,
            Self::ConcurrentModification => StatusCode::PRECONDITION_FAILED,
            Self::StateMachineViolation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::ConsentUpdateRequired => StatusCode::PRECONDITION_REQUIRED,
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
            Self::IdempotencyConflict(_) => "IDEMPOTENCY_CONFLICT",
            Self::ConcurrentModification => "CONCURRENT_MODIFICATION",
            Self::StateMachineViolation(_) => "STATE_MACHINE_VIOLATION",
            Self::ConsentUpdateRequired => "CONSENT_UPDATE_REQUIRED",
            Self::Internal(_) => "INTERNAL_ERROR",
        }
    }

    /// Maps PostgreSQL SQLSTATE codes (`23P01`, `23505`, `23514`, `42501`) to canonical RFC 7807 errors.
    pub fn from_pg_code(sqlstate: &str, constraint: Option<&str>, message: &str) -> Self {
        match sqlstate {
            "23P01" => Self::SlotConflict(format!(
                "Time slot or room conflict ({})",
                constraint.unwrap_or("excl_appointments")
            )),
            "23505" => Self::IdempotencyConflict(format!(
                "Unique constraint conflict ({})",
                constraint.unwrap_or("unique")
            )),
            "23514" => Self::StateMachineViolation(message.to_string()),
            "42501" => Self::RebacForbidden {
                detail: "Access denied by security policy".to_string(),
                break_glass_eligible: false,
                target_patient_id: None,
            },
            _ => Self::Internal(message.to_string()),
        }
    }

    pub fn to_problem(&self, request_id: Uuid) -> ProblemDetails {
        let extra = match self {
            Self::RebacForbidden {
                break_glass_eligible,
                target_patient_id,
                ..
            } => Some(serde_json::json!({
                "break_glass_eligible": break_glass_eligible,
                "target_patient_id": target_patient_id,
            })),
            _ => None,
        };

        ProblemDetails {
            type_uri: format!("https://api.alshifa-clinic.example/errors/{}", self.canonical_code()),
            title: self.canonical_code().to_string(),
            status: self.status_code().as_u16(),
            detail: self.to_string(),
            code: self.canonical_code().to_string(),
            request_id,
            extra,
        }
    }
}
