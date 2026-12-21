use crate::shared::pagination::CursorPageMeta;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsentTemplateView {
    pub id: Uuid,
    pub clinic_id: Option<Uuid>,
    pub consent_type: String,
    pub version: String,
    pub title: String,
    pub title_ar: String,
    pub body_markdown: String,
    pub body_markdown_ar: String,
    pub document_hash: String,
    pub is_active: bool,
    pub is_mandatory: bool,
    pub effective_from: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PendingConsentsResponse {
    pub pending_templates: Vec<ConsentTemplateView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsentRecordView {
    pub id: Uuid,
    pub clinic_id: Option<Uuid>,
    pub patient_id: Uuid,
    pub signed_by_user_id: Uuid,
    pub consent_template_id: Option<Uuid>,
    pub consent_type: String,
    pub policy_version: String,
    pub accepted: bool,
    pub signed_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub document_hash: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConsentRecordsPageResponse {
    pub data: Vec<ConsentRecordView>,
    pub meta: CursorPageMeta,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateConsentRecordRequest {
    pub patient_id: Uuid,
    pub consent_template_id: Uuid,
    pub accepted: bool,
}
