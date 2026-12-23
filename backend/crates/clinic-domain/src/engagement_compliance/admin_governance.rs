//! Admin Analytics KPIs, Immutable AuditLog Explorer, Break-Glass Oversight & Privacy Processing
//! (`SCR-055`, `SCR-060`, `SCR-061`, `NFR-2.2`, `NFR-2.3`).

use crate::{
    engagement_compliance::{break_glass::BreakGlassEventView, privacy::PrivacyRequestView},
    shared::{
        error::DomainError,
        pagination::{CursorPageMeta, HybridPageMeta},
    },
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

pub const AUDIT_ACTIONS: [&str; 23] = [
    "PHIRead",
    "PHICreate",
    "PHIUpdate",
    "PHIExport",
    "AuthLogin",
    "AuthFailed",
    "AuthLogout",
    "ReBACDenied403",
    "BreakGlassOverride",
    "AllergyAlertOverride",
    "NoteSigned",
    "NoteAmended",
    "PrescriptionSigned",
    "PrescriptionRevoked",
    "InvoiceIssued",
    "PaymentProcessed",
    "RefundIssued",
    "ConsentSigned",
    "ErasureRequested",
    "ErasureCompleted",
    "DoctorVerified",
    "LicenseSuspended",
    "SystemConfigChanged",
];

pub const AUDIT_SEVERITIES: [&str; 4] = ["Info", "Warning", "High", "Critical"];

// -----------------------------------------------------------------------------
// Admin KPIs (`SCR-055`)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct AdminKpisQuery {
    pub branch_id: Option<Uuid>,
    pub date_from: NaiveDate,
    pub date_to: NaiveDate,
}

impl AdminKpisQuery {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.date_to < self.date_from {
            return Err(DomainError::validation_field(
                "date_to",
                "INVALID_DATE_RANGE",
                "date_to must be on or after date_from",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminKpisResponse {
    pub completed_visits: i64,
    pub no_show_rate_percent: f64,
    pub total_revenue: f64,
    pub currency: String,
    pub average_wait_minutes: f64,
    pub active_branches_count: i64,
    pub pending_doctor_verifications: i64,
    pub pending_break_glass_reviews: i64,
}

// -----------------------------------------------------------------------------
// Immutable AuditLog Explorer & Export (`SCR-060`)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SearchAuditLogsQuery {
    pub action: Option<String>,
    pub severity: Option<String>,
    pub actor_user_id: Option<Uuid>,
    pub patient_id: Option<Uuid>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub cursor: Option<String>,
    pub limit: Option<i64>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

impl SearchAuditLogsQuery {
    pub fn validate(&self) -> Result<Option<Uuid>, DomainError> {
        if let Some(ref act) = self.action {
            if !AUDIT_ACTIONS.contains(&act.as_str()) {
                return Err(DomainError::validation_field(
                    "action",
                    "INVALID_AUDIT_ACTION",
                    format!("Unsupported audit action: {act}"),
                ));
            }
        }
        if let Some(ref sev) = self.severity {
            if !AUDIT_SEVERITIES.contains(&sev.as_str()) {
                return Err(DomainError::validation_field(
                    "severity",
                    "INVALID_AUDIT_SEVERITY",
                    format!("Unsupported audit severity: {sev}"),
                ));
            }
        }
        if let (Some(f), Some(t)) = (self.from, self.to) {
            if t < f {
                return Err(DomainError::validation_field(
                    "to",
                    "INVALID_DATE_RANGE",
                    "to must be on or after from",
                ));
            }
        }
        let cursor_id = match self
            .cursor
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(raw) => Some(Uuid::parse_str(raw).map_err(|_| {
                DomainError::validation_field(
                    "cursor",
                    "INVALID_CURSOR",
                    "cursor must be a valid UUID",
                )
            })?),
            None => None,
        };
        Ok(cursor_id)
    }

    pub fn uses_cursor_mode(&self) -> bool {
        self.page.is_none() && (self.cursor.is_some() || self.limit.is_some())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExportAuditLogsQuery {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub format: Option<String>,
}

impl ExportAuditLogsQuery {
    pub fn validate(&self) -> Result<&str, DomainError> {
        if self.to < self.from {
            return Err(DomainError::validation_field(
                "to",
                "INVALID_DATE_RANGE",
                "to must be on or after from",
            ));
        }
        let fmt = self.format.as_deref().unwrap_or("csv");
        if !matches!(fmt, "csv" | "json") {
            return Err(DomainError::validation_field(
                "format",
                "INVALID_EXPORT_FORMAT",
                "format must be csv or json",
            ));
        }
        Ok(fmt)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogView {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    pub clinic_id: Option<Uuid>,
    pub actor_user_id: Option<Uuid>,
    pub actor_role: String,
    pub action: String,
    pub severity: String,
    pub target_entity_type: String,
    pub target_entity_id: Option<Uuid>,
    pub patient_id: Option<Uuid>,
    pub ip_address: Option<String>,
    pub request_id: Option<Uuid>,
    pub http_method: Option<String>,
    pub http_path: Option<String>,
    pub outcome: String,
    pub metadata: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogListResponse {
    pub data: Vec<AuditLogView>,
    pub meta: HybridPageMeta,
}

// -----------------------------------------------------------------------------
// Break-Glass Review Queue & Forensics (`SCR-061`)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListBreakGlassQuery {
    pub review_status: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

impl ListBreakGlassQuery {
    pub fn validate(&self) -> Result<(Option<Uuid>, i64), DomainError> {
        if let Some(ref st) = self.review_status {
            if !matches!(
                st.as_str(),
                "PendingReview" | "ReviewedApproved" | "FlaggedViolation"
            ) {
                return Err(DomainError::validation_field(
                    "review_status",
                    "INVALID_REVIEW_STATUS",
                    "review_status must be PendingReview, ReviewedApproved, or FlaggedViolation",
                ));
            }
        }
        let cursor_id = match self
            .cursor
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(raw) => Some(Uuid::parse_str(raw).map_err(|_| {
                DomainError::validation_field(
                    "cursor",
                    "INVALID_CURSOR",
                    "cursor must be a valid UUID",
                )
            })?),
            None => None,
        };
        Ok((cursor_id, self.limit.unwrap_or(25).clamp(1, 100)))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BreakGlassEventListResponse {
    pub data: Vec<BreakGlassEventView>,
    pub meta: CursorPageMeta,
}

#[derive(Debug, Clone, Serialize)]
pub struct BreakGlassEventDetailResponse {
    pub event: BreakGlassEventView,
    pub trigger_audit_log: AuditLogView,
    pub session_phi_reads: Vec<AuditLogView>,
}

// -----------------------------------------------------------------------------
// Admin GDPR/PDPL Privacy Queue & Processing (`SCR-061`)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListAdminPrivacyRequestsQuery {
    pub status: Option<String>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

impl ListAdminPrivacyRequestsQuery {
    pub fn validate(&self) -> Result<(), DomainError> {
        if let Some(ref st) = self.status {
            if !matches!(
                st.as_str(),
                "Requested"
                    | "Verifying"
                    | "Processing"
                    | "Completed"
                    | "PartiallyRetained"
                    | "Rejected"
            ) {
                return Err(DomainError::validation_field(
                    "status",
                    "INVALID_PRIVACY_STATUS",
                    format!("Unsupported privacy request status: {st}"),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminPrivacyRequestListResponse {
    pub data: Vec<PrivacyRequestView>,
    pub meta: HybridPageMeta,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProcessPrivacyRequestInput {
    pub decision: String,
    pub reason: Option<String>,
}

impl ProcessPrivacyRequestInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        match self.decision.as_str() {
            "ExecuteAnonymization" => Ok(()),
            "Reject" => {
                if self
                    .reason
                    .as_deref()
                    .map(str::trim)
                    .unwrap_or_default()
                    .len()
                    < 5
                {
                    return Err(DomainError::validation_field(
                        "reason",
                        "REJECT_REASON_REQUIRED",
                        "reason (min 5 chars) is required when rejecting a privacy request",
                    ));
                }
                Ok(())
            }
            _ => Err(DomainError::validation_field(
                "decision",
                "INVALID_PRIVACY_DECISION",
                "decision must be ExecuteAnonymization or Reject",
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admin_governance_validators_enforce_bounds() {
        let q = AdminKpisQuery {
            branch_id: None,
            date_from: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            date_to: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
        };
        assert!(q.validate().is_err());

        let rej_bad = ProcessPrivacyRequestInput {
            decision: "Reject".to_string(),
            reason: Some("no".to_string()),
        };
        assert!(rej_bad.validate().is_err());

        let exec_ok = ProcessPrivacyRequestInput {
            decision: "ExecuteAnonymization".to_string(),
            reason: None,
        };
        assert!(exec_ok.validate().is_ok());
    }
}
