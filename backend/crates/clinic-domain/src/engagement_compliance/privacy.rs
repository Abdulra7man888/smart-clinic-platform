//! GDPR / Saudi PDPL Data Privacy Rights Domain Models (`SCR-008`, `NFR-2.3`).

use crate::shared::error::DomainError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrivacyRequestType {
    DataExport,
    RightToErasure,
}

impl FromStr for PrivacyRequestType {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "DataExport" => Ok(Self::DataExport),
            "RightToErasure" => Ok(Self::RightToErasure),
            other => Err(DomainError::validation_field(
                "request_type",
                "INVALID_PRIVACY_REQUEST_TYPE",
                format!("Unsupported privacy request_type: {other}"),
            )),
        }
    }
}

impl PrivacyRequestType {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::DataExport => "DataExport",
            Self::RightToErasure => "RightToErasure",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrivacyRequestStatus {
    Requested,
    Verifying,
    Processing,
    Completed,
    PartiallyRetained,
    Rejected,
}

impl FromStr for PrivacyRequestStatus {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Requested" => Ok(Self::Requested),
            "Verifying" => Ok(Self::Verifying),
            "Processing" => Ok(Self::Processing),
            "Completed" => Ok(Self::Completed),
            "PartiallyRetained" => Ok(Self::PartiallyRetained),
            "Rejected" => Ok(Self::Rejected),
            other => Err(DomainError::Validation(format!(
                "Invalid privacy request status: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreatePrivacyRequest {
    pub request_type: String,
    pub patient_id: Option<Uuid>,
    pub reauth_password_or_otp: Option<String>,
}

impl CreatePrivacyRequest {
    pub fn validate(&self) -> Result<PrivacyRequestType, DomainError> {
        PrivacyRequestType::from_str(self.request_type.trim())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacyRequestView {
    pub id: Uuid,
    pub user_id: Uuid,
    pub patient_id: Option<Uuid>,
    pub request_type: String,
    pub status: String,
    pub export_expires_at: Option<DateTime<Utc>>,
    pub statutory_retention_note: Option<String>,
    pub requested_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacyRequestListResponse {
    pub data: Vec<PrivacyRequestView>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn privacy_request_type_validates_canonical_values() {
        let req = CreatePrivacyRequest {
            request_type: "DataExport".to_string(),
            patient_id: None,
            reauth_password_or_otp: None,
        };
        assert_eq!(req.validate().unwrap(), PrivacyRequestType::DataExport);

        let bad = CreatePrivacyRequest {
            request_type: "DeleteEverything".to_string(),
            patient_id: None,
            reauth_password_or_otp: None,
        };
        assert!(bad.validate().is_err());
    }
}
