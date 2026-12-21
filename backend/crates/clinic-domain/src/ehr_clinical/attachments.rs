//! Quarantined Medical Attachments, Upload Security Policy & ClamAV Scan FSM
//! (`SCR-015`, `SCR-041`, `SCR-042`, `SCR-020`, `SCR-023`, `SCR-040`).

use crate::shared::error::{DomainError, FieldError};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use uuid::Uuid;

pub const MAX_ATTACHMENT_SIZE_BYTES: i64 = 52_428_800; // 50 MiB per OpenAPI
pub const PRESIGN_UPLOAD_TTL_SECONDS: u64 = 300; // 5 minutes
pub const PRESIGN_DOWNLOAD_TTL_SECONDS: u64 = 180; // 3 minutes

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AttachmentCategory {
    LabReportPDF,
    ImagingDICOM,
    SymptomPhoto,
    ReferralLetter,
    Handout,
    ExternalRecord,
    DoctorLicense,
    DigitalSignature,
    Other,
}

impl AttachmentCategory {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::LabReportPDF => "LabReportPDF",
            Self::ImagingDICOM => "ImagingDICOM",
            Self::SymptomPhoto => "SymptomPhoto",
            Self::ReferralLetter => "ReferralLetter",
            Self::Handout => "Handout",
            Self::ExternalRecord => "ExternalRecord",
            Self::DoctorLicense => "DoctorLicense",
            Self::DigitalSignature => "DigitalSignature",
            Self::Other => "Other",
        }
    }

    pub fn from_pg_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "LabReportPDF" => Ok(Self::LabReportPDF),
            "ImagingDICOM" => Ok(Self::ImagingDICOM),
            "SymptomPhoto" => Ok(Self::SymptomPhoto),
            "ReferralLetter" => Ok(Self::ReferralLetter),
            "Handout" => Ok(Self::Handout),
            "ExternalRecord" => Ok(Self::ExternalRecord),
            "DoctorLicense" => Ok(Self::DoctorLicense),
            "DigitalSignature" => Ok(Self::DigitalSignature),
            "Other" => Ok(Self::Other),
            other => Err(DomainError::Internal(format!(
                "invalid attachment_category from database: {other}"
            ))),
        }
    }

    /// Returns the initial AI OCR status for this attachment category.
    pub fn initial_ocr_status(self) -> OcrStatus {
        match self {
            Self::LabReportPDF => OcrStatus::Pending,
            _ => OcrStatus::NotApplicable,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AttachmentScanStatus {
    PendingScan,
    Clean,
    Infected,
    ScanFailed,
}

impl AttachmentScanStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::PendingScan => "PendingScan",
            Self::Clean => "Clean",
            Self::Infected => "Infected",
            Self::ScanFailed => "ScanFailed",
        }
    }

    pub fn from_pg_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "PendingScan" => Ok(Self::PendingScan),
            "Clean" => Ok(Self::Clean),
            "Infected" => Ok(Self::Infected),
            "ScanFailed" => Ok(Self::ScanFailed),
            other => Err(DomainError::Internal(format!(
                "invalid attachment_scan_status from database: {other}"
            ))),
        }
    }

    /// Explicit Finite State Machine for malware quarantine scanning.
    /// Complexity: O(1) time, O(1) space.
    pub fn transition_to(self, target: Self) -> Result<Self, DomainError> {
        let allowed = matches!(
            (self, target),
            (Self::PendingScan, Self::Clean)
                | (Self::PendingScan, Self::Infected)
                | (Self::PendingScan, Self::ScanFailed)
                | (Self::ScanFailed, Self::PendingScan)
                | (Self::ScanFailed, Self::Clean)
                | (Self::ScanFailed, Self::Infected)
        );
        if allowed {
            Ok(target)
        } else {
            Err(DomainError::StateMachineViolation {
                public_detail: format!(
                    "Cannot transition attachment scan status from {} to {}",
                    self.as_pg_str(),
                    target.as_pg_str()
                ),
                internal_detail: format!(
                    "illegal attachment scan_status transition {:?} -> {:?}",
                    self, target
                ),
            })
        }
    }

    /// Ensures quarantined or infected objects can NEVER be downloaded via presigned GET.
    pub fn require_downloadable(self) -> Result<(), DomainError> {
        match self {
            Self::Clean => Ok(()),
            Self::PendingScan => Err(DomainError::StateMachineViolation {
                public_detail:
                    "Attachment is still undergoing malware scanning and cannot be downloaded yet"
                        .to_string(),
                internal_detail: "download blocked: scan_status=PendingScan".to_string(),
            }),
            Self::Infected => Err(DomainError::StateMachineViolation {
                public_detail:
                    "Attachment was quarantined as infected by security scanning and cannot be downloaded"
                        .to_string(),
                internal_detail: "download blocked: scan_status=Infected".to_string(),
            }),
            Self::ScanFailed => Err(DomainError::StateMachineViolation {
                public_detail:
                    "Attachment malware scan failed; please re-upload or retry verification"
                        .to_string(),
                internal_detail: "download blocked: scan_status=ScanFailed".to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OcrStatus {
    NotApplicable,
    Pending,
    Completed,
    Failed,
}

impl OcrStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::NotApplicable => "NotApplicable",
            Self::Pending => "Pending",
            Self::Completed => "Completed",
            Self::Failed => "Failed",
        }
    }

    pub fn from_pg_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "NotApplicable" => Ok(Self::NotApplicable),
            "Pending" => Ok(Self::Pending),
            "Completed" => Ok(Self::Completed),
            "Failed" => Ok(Self::Failed),
            other => Err(DomainError::Internal(format!(
                "invalid ocr_status from database: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PresignAttachmentUploadRequest {
    pub category: AttachmentCategory,
    pub file_name: String,
    pub mime_type: String,
    pub file_size_bytes: i64,
    pub sha256_checksum: String,
    pub patient_id: Option<Uuid>,
    pub encounter_id: Option<Uuid>,
    pub video_session_id: Option<Uuid>,
    pub doctor_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresignAttachmentUploadResponse {
    pub attachment_id: Uuid,
    pub storage_key: String,
    pub upload_url: String,
    pub expires_at: DateTime<Utc>,
    pub required_headers: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MedicalAttachmentView {
    pub id: Uuid,
    pub patient_id: Option<Uuid>,
    pub doctor_id: Option<Uuid>,
    pub video_session_id: Option<Uuid>,
    pub encounter_id: Option<Uuid>,
    pub category: AttachmentCategory,
    pub file_name: String,
    pub mime_type: String,
    pub file_size_bytes: i64,
    pub ocr_status: OcrStatus,
    pub ocr_extracted_data: Option<Value>,
    pub created_at: DateTime<Utc>,
    pub scan_status: AttachmentScanStatus,
    pub scanned_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresignedDownloadResponse {
    pub download_url: String,
    pub expires_at: DateTime<Utc>,
    pub content_type: Option<String>,
}

impl PresignAttachmentUploadRequest {
    /// Validates upload metadata against size limits, SHA-256 hex format, and MIME allowlist.
    /// Complexity: O(L) where L = filename/checksum length (bounded <= 255), O(1) extra space.
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut errors = Vec::new();
        let trimmed_name = self.file_name.trim();
        if trimmed_name.is_empty() || trimmed_name.len() > 255 {
            errors.push(FieldError {
                field: "file_name".to_string(),
                code: "INVALID_FILE_NAME".to_string(),
                message: "file_name must be between 1 and 255 characters".to_string(),
            });
        }
        if !(1..=MAX_ATTACHMENT_SIZE_BYTES).contains(&self.file_size_bytes) {
            errors.push(FieldError {
                field: "file_size_bytes".to_string(),
                code: "FILE_SIZE_OUT_OF_RANGE".to_string(),
                message: "file_size_bytes must be between 1 byte and 50 MiB".to_string(),
            });
        }
        if !is_valid_sha256_hex(&self.sha256_checksum) {
            errors.push(FieldError {
                field: "sha256_checksum".to_string(),
                code: "INVALID_SHA256".to_string(),
                message: "sha256_checksum must be a 64-character hexadecimal string".to_string(),
            });
        }
        let mime = self.mime_type.trim().to_ascii_lowercase();
        if !is_allowed_mime_type(self.category, &mime) {
            errors.push(FieldError {
                field: "mime_type".to_string(),
                code: "DISALLOWED_MIME_TYPE".to_string(),
                message: format!(
                    "MIME type '{}' is not allowed for category {}",
                    self.mime_type,
                    self.category.as_pg_str()
                ),
            });
        }

        if !errors.is_empty() {
            return Err(DomainError::ValidationFields {
                detail: "Attachment upload metadata failed security validation".to_string(),
                field_errors: errors,
            });
        }
        Ok(())
    }
}

/// Validates 64-character hexadecimal SHA-256 checksum in O(1) (fixed 64 bytes).
pub fn is_valid_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Category-aware MIME allowlist blocking active/script payloads (HTML/JS/SVG/EXE).
/// Complexity: O(1) time, O(1) space.
pub fn is_allowed_mime_type(category: AttachmentCategory, normalized_mime: &str) -> bool {
    match category {
        AttachmentCategory::LabReportPDF
        | AttachmentCategory::ReferralLetter
        | AttachmentCategory::Handout => {
            matches!(
                normalized_mime,
                "application/pdf" | "image/jpeg" | "image/png" | "image/webp"
            )
        }
        AttachmentCategory::ImagingDICOM => {
            matches!(
                normalized_mime,
                "application/dicom"
                    | "application/octet-stream"
                    | "image/jpeg"
                    | "image/png"
                    | "application/pdf"
            )
        }
        AttachmentCategory::SymptomPhoto | AttachmentCategory::DigitalSignature => {
            matches!(normalized_mime, "image/jpeg" | "image/png" | "image/webp")
        }
        AttachmentCategory::DoctorLicense
        | AttachmentCategory::ExternalRecord
        | AttachmentCategory::Other => {
            matches!(
                normalized_mime,
                "application/pdf" | "image/jpeg" | "image/png" | "image/webp" | "text/plain"
            )
        }
    }
}

/// Strips path traversal sequences and unsafe characters from filenames for safe S3 object keys.
/// Complexity: O(L) time, O(L) space.
pub fn sanitize_file_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("attachment.bin");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() {
        "attachment.bin".to_string()
    } else {
        trimmed.chars().take(120).collect()
    }
}

/// Builds the private S3 `quarantine/` prefix key for initial untrusted uploads.
pub fn build_quarantine_storage_key(
    clinic_id: Option<Uuid>,
    attachment_id: Uuid,
    file_name: &str,
) -> String {
    let scope = clinic_id
        .map(|c| c.to_string())
        .unwrap_or_else(|| "global".to_string());
    let safe_name = sanitize_file_name(file_name);
    format!("quarantine/{scope}/{attachment_id}/{safe_name}")
}

/// Derives the promoted `clinical/` S3 key once ClamAV confirms an object is `Clean`.
pub fn derive_clinical_storage_key(quarantine_key: &str) -> String {
    if let Some(rest) = quarantine_key.strip_prefix("quarantine/") {
        format!("clinical/{rest}")
    } else if quarantine_key.starts_with("clinical/") {
        quarantine_key.to_string()
    } else {
        format!("clinical/{quarantine_key}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_status_fsm_enforces_quarantine_invariants() {
        assert_eq!(
            AttachmentScanStatus::PendingScan
                .transition_to(AttachmentScanStatus::Clean)
                .unwrap(),
            AttachmentScanStatus::Clean
        );
        assert_eq!(
            AttachmentScanStatus::PendingScan
                .transition_to(AttachmentScanStatus::Infected)
                .unwrap(),
            AttachmentScanStatus::Infected
        );
        assert!(AttachmentScanStatus::Infected
            .transition_to(AttachmentScanStatus::Clean)
            .is_err());
        assert!(AttachmentScanStatus::PendingScan
            .require_downloadable()
            .is_err());
        assert!(AttachmentScanStatus::Infected
            .require_downloadable()
            .is_err());
        assert!(AttachmentScanStatus::Clean.require_downloadable().is_ok());
    }

    #[test]
    fn upload_policy_blocks_html_and_bad_checksum() {
        let req = PresignAttachmentUploadRequest {
            category: AttachmentCategory::SymptomPhoto,
            file_name: "../../evil.html".to_string(),
            mime_type: "text/html".to_string(),
            file_size_bytes: 1024,
            sha256_checksum: "not-a-sha256".to_string(),
            patient_id: Some(Uuid::now_v7()),
            encounter_id: None,
            video_session_id: None,
            doctor_id: None,
        };
        assert!(req.validate().is_err());
        assert_eq!(
            sanitize_file_name("../../my photo (1).jpg"),
            "my_photo__1_.jpg"
        );
    }

    #[test]
    fn quarantine_key_promotes_cleanly_to_clinical_prefix() {
        let cid = Uuid::nil();
        let aid = Uuid::nil();
        let qk = build_quarantine_storage_key(Some(cid), aid, "lab report.pdf");
        assert!(qk.starts_with("quarantine/"));
        let ck = derive_clinical_storage_key(&qk);
        assert!(ck.starts_with("clinical/"));
        assert!(ck.ends_with("/lab_report.pdf"));
    }
}
