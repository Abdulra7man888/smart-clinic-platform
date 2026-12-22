use chrono::{DateTime, Utc};
use http::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use thiserror::Error;
use uuid::Uuid;

/// Standardized RFC 7807 Problem Details error response (`application/problem+json`).
/// Never contains raw PostgreSQL internals, SQL text, stack traces, or PHI.
/// Flattened `extra` map ensures OpenAPI 3.1.0 `allOf` error properties serialize at top level.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProblemDetails {
    #[serde(rename = "type")]
    pub type_uri: String,
    pub title: String,
    pub status: u16,
    pub detail: String,
    pub code: String,
    pub request_id: Uuid,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub extra: Option<Map<String, Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldError {
    pub field: String,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("validation error: {0}")]
    Validation(String),

    #[error("validation error")]
    ValidationFields {
        detail: String,
        field_errors: Vec<FieldError>,
    },

    #[error("unauthorized: {0}")]
    Unauthorized(String),

    #[error("unauthorized: {detail}")]
    UnauthorizedWithReason {
        detail: String,
        reason: &'static str,
    },

    #[error("access denied (ReBAC/RBAC): {detail}")]
    RebacForbidden {
        detail: String,
        break_glass_eligible: bool,
        target_patient_id: Option<Uuid>,
    },

    #[error("break-glass session is strictly read-only")]
    BreakGlassReadOnly {
        active_break_glass_id: Option<Uuid>,
        expires_at: Option<DateTime<Utc>>,
    },

    #[error("resource not found: {0}")]
    NotFound(String),

    #[error("resource gone: {0}")]
    Gone(String),

    #[error("slot conflict: {0}")]
    SlotConflict(String),

    #[error("slot conflict: {detail}")]
    SlotConflictDetailed {
        detail: String,
        conflict_type: String,
        suggested_slots: Vec<Value>,
        waitlist_eligible: bool,
    },

    #[error("duplicate account")]
    DuplicateAccount,

    #[error("idempotency conflict: {0}")]
    IdempotencyConflict(String),

    #[error("concurrent modification (ETag mismatch)")]
    ConcurrentModification { current_etag: Option<String> },

    #[error("state machine / domain invariant violation: {public_detail}")]
    StateMachineViolation {
        public_detail: String,
        internal_detail: String,
    },

    #[error("payment hold expired: {detail}")]
    HoldExpired { detail: String },

    #[error("account temporarily locked")]
    AccountLocked {
        locked_until: Option<DateTime<Utc>>,
        retry_after_seconds: u64,
    },

    #[error("consent update required")]
    ConsentUpdateRequired { pending_templates: Vec<Value> },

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
    pub fn validation_field(
        field: impl Into<String>,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        let message = message.into();
        Self::ValidationFields {
            detail: message.clone(),
            field_errors: vec![FieldError {
                field: field.into(),
                code: code.into(),
                message,
            }],
        }
    }

    pub fn status_code(&self) -> StatusCode {
        match self {
            Self::Validation(_) | Self::ValidationFields { .. } => StatusCode::BAD_REQUEST,
            Self::Unauthorized(_) | Self::UnauthorizedWithReason { .. } => StatusCode::UNAUTHORIZED,
            Self::RebacForbidden { .. } | Self::BreakGlassReadOnly { .. } => StatusCode::FORBIDDEN,
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::Gone(_) => StatusCode::GONE,
            Self::SlotConflict(_)
            | Self::SlotConflictDetailed { .. }
            | Self::DuplicateAccount
            | Self::IdempotencyConflict(_) => StatusCode::CONFLICT,
            Self::ConcurrentModification { .. } => StatusCode::PRECONDITION_FAILED,
            Self::StateMachineViolation { .. } | Self::HoldExpired { .. } => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            Self::AccountLocked { .. } => StatusCode::LOCKED,
            Self::ConsentUpdateRequired { .. } => StatusCode::PRECONDITION_REQUIRED,
            Self::RateLimited { .. } => StatusCode::TOO_MANY_REQUESTS,
            Self::NotImplemented { .. } => StatusCode::NOT_IMPLEMENTED,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn canonical_code(&self) -> &'static str {
        match self {
            Self::Validation(_) | Self::ValidationFields { .. } => "VALIDATION_ERROR",
            Self::Unauthorized(_) | Self::UnauthorizedWithReason { .. } => "UNAUTHORIZED",
            Self::RebacForbidden { .. } => "REBAC_FORBIDDEN",
            Self::BreakGlassReadOnly { .. } => "BREAK_GLASS_READ_ONLY",
            Self::NotFound(_) => "RESOURCE_NOT_FOUND",
            Self::Gone(_) => "RESOURCE_GONE",
            Self::SlotConflict(_) | Self::SlotConflictDetailed { .. } => "SLOT_CONFLICT",
            Self::DuplicateAccount => "DUPLICATE_ACCOUNT",
            Self::IdempotencyConflict(_) => "IDEMPOTENCY_CONFLICT",
            Self::ConcurrentModification { .. } => "CONCURRENT_MODIFICATION",
            Self::StateMachineViolation { .. } => "STATE_MACHINE_VIOLATION",
            Self::HoldExpired { .. } => "HOLD_EXPIRED",
            Self::AccountLocked { .. } => "ACCOUNT_LOCKED",
            Self::ConsentUpdateRequired { .. } => "CONSENT_UPDATE_REQUIRED",
            Self::RateLimited { .. } => "RATE_LIMITED",
            Self::NotImplemented { .. } => "NOT_IMPLEMENTED",
            Self::Internal(_) => "INTERNAL_ERROR",
        }
    }

    pub fn retry_after_seconds(&self) -> Option<u64> {
        match self {
            Self::RateLimited {
                retry_after_seconds,
            }
            | Self::AccountLocked {
                retry_after_seconds,
                ..
            } => Some(*retry_after_seconds),
            _ => None,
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
        let mut map = Map::new();
        let safe_detail = match self {
            Self::Validation(msg) => {
                map.insert("field_errors".to_string(), Value::Array(Vec::new()));
                msg.clone()
            }
            Self::ValidationFields {
                detail,
                field_errors,
            } => {
                map.insert(
                    "field_errors".to_string(),
                    serde_json::to_value(field_errors).unwrap_or(Value::Array(Vec::new())),
                );
                detail.clone()
            }
            Self::UnauthorizedWithReason { detail, reason } => {
                map.insert("reason".to_string(), Value::String((*reason).to_string()));
                detail.clone()
            }
            Self::RebacForbidden {
                detail,
                break_glass_eligible,
                target_patient_id,
            } => {
                map.insert(
                    "break_glass_eligible".to_string(),
                    Value::Bool(*break_glass_eligible),
                );
                if let Some(pid) = target_patient_id {
                    map.insert("target_patient_id".to_string(), Value::String(pid.to_string()));
                }
                detail.clone()
            }
            Self::BreakGlassReadOnly {
                active_break_glass_id,
                expires_at,
            } => {
                if let Some(id) = active_break_glass_id {
                    map.insert(
                        "active_break_glass_id".to_string(),
                        Value::String(id.to_string()),
                    );
                }
                if let Some(exp) = expires_at {
                    map.insert("expires_at".to_string(), Value::String(exp.to_rfc3339()));
                }
                "Break-Glass emergency sessions are strictly Read-Only. Clinical mutations are blocked.".to_string()
            }
            Self::SlotConflictDetailed {
                detail,
                conflict_type,
                suggested_slots,
                waitlist_eligible,
            } => {
                map.insert(
                    "conflict_type".to_string(),
                    Value::String(conflict_type.clone()),
                );
                map.insert(
                    "suggested_slots".to_string(),
                    Value::Array(suggested_slots.clone()),
                );
                map.insert(
                    "waitlist_eligible".to_string(),
                    Value::Bool(*waitlist_eligible),
                );
                detail.clone()
            }
            Self::ConcurrentModification { current_etag } => {
                if let Some(etag) = current_etag {
                    map.insert("current_etag".to_string(), Value::String(etag.clone()));
                }
                "The resource was modified by another request. Refresh and retry with the latest ETag.".to_string()
            }
            Self::StateMachineViolation { public_detail, .. } => public_detail.clone(),
            Self::HoldExpired { detail } => detail.clone(),
            Self::AccountLocked {
                locked_until,
                retry_after_seconds,
            } => {
                if let Some(until) = locked_until {
                    map.insert(
                        "locked_until".to_string(),
                        Value::String(until.to_rfc3339()),
                    );
                }
                map.insert(
                    "retry_after_seconds".to_string(),
                    Value::Number((*retry_after_seconds).into()),
                );
                "Account temporarily locked after repeated failed attempts. Try again later.".to_string()
            }
            Self::ConsentUpdateRequired { pending_templates } => {
                map.insert(
                    "pending_templates".to_string(),
                    Value::Array(pending_templates.clone()),
                );
                "Mandatory digital consent policies must be reviewed and signed before continuing.".to_string()
            }
            Self::RateLimited {
                retry_after_seconds,
            } => {
                map.insert(
                    "retry_after_seconds".to_string(),
                    Value::Number((*retry_after_seconds).into()),
                );
                "Too many requests. Please wait before retrying.".to_string()
            }
            Self::DuplicateAccount => {
                "An account with these credentials already exists. Please sign in or reset your password.".to_string()
            }
            Self::Internal(_) => {
                "An unexpected internal error occurred. Reference the request_id if contacting support.".to_string()
            }
            _ => self.to_string(),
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
            extra: if map.is_empty() { None } else { Some(map) },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problem_details_flattens_extra_fields_per_openapi_allof() {
        let err = DomainError::RebacForbidden {
            detail: "No care relationship".to_string(),
            break_glass_eligible: true,
            target_patient_id: Some(Uuid::nil()),
        };
        let problem = err.to_problem(Uuid::nil());
        let json = serde_json::to_value(&problem).expect("serialize problem");
        assert_eq!(json["code"], "REBAC_FORBIDDEN");
        assert_eq!(json["break_glass_eligible"], true);
        assert_eq!(json["target_patient_id"], Uuid::nil().to_string());
        assert!(json.get("extra").is_none());
    }
}
