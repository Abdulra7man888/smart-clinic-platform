//! Lightweight CQRS Read Projections for Longitudinal Patient Chart (`SCR-037B`)
//! and Chronological Patient Timeline (`SCR-020`), aligned 1:1 with `api/openapi.yaml`.

use crate::{
    ehr_clinical::{
        allergies::AllergyView, attachments::MedicalAttachmentView, triage::TriageIntakeView,
    },
    identity_tenancy::patient_models::PatientProfileView,
    shared::{error::DomainError, pagination::CursorPageMeta},
};
use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BreakGlassBannerView {
    pub break_glass_event_id: Uuid,
    pub granted_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub clinical_justification: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteAmendmentView {
    pub id: Uuid,
    pub clinical_note_id: Uuid,
    pub author_doctor_id: Uuid,
    pub amendment_sequence: i32,
    pub section_amended: String,
    pub reason: String,
    pub amendment_text: String,
    pub signature_hash: String,
    pub signed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClinicalNoteView {
    pub id: Uuid,
    pub encounter_id: Uuid,
    pub patient_id: Uuid,
    pub author_doctor_id: Uuid,
    pub template_id: Option<Uuid>,
    pub ai_transcript_id: Option<Uuid>,
    pub note_type: String,
    pub subjective: Option<String>,
    pub objective: Option<String>,
    pub assessment: Option<String>,
    pub plan: Option<String>,
    pub structured_fields: Value,
    pub ai_draft_applied: bool,
    pub is_signed: bool,
    pub signed_at: Option<DateTime<Utc>>,
    pub signed_by_doctor_id: Option<Uuid>,
    pub signature_hash: Option<String>,
    pub content_sha256: Option<String>,
    pub amendments: Vec<NoteAmendmentView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosisView {
    pub id: Uuid,
    pub encounter_id: Uuid,
    pub icd10_code: String,
    pub icd10_description: String,
    pub diagnosis_type: String,
    pub clinical_status: String,
    pub onset_date: Option<NaiveDate>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrescriptionItemView {
    pub id: Uuid,
    pub prescription_id: Uuid,
    pub formulary_drug_id: Uuid,
    pub drug_name_snapshot: String,
    pub strength_snapshot: String,
    pub dosage_form_snapshot: String,
    pub dosage_instruction: String,
    pub frequency: String,
    pub duration_days: i16,
    pub quantity: f64,
    pub refills_allowed: i16,
    pub special_instructions: Option<String>,
    pub cds_alerts_detected: Vec<Value>,
    pub cds_override_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrescriptionView {
    pub id: Uuid,
    pub encounter_id: Uuid,
    pub patient_id: Uuid,
    pub doctor_id: Uuid,
    pub replaces_prescription_id: Option<Uuid>,
    pub prescription_number: String,
    pub status: String,
    pub qr_verification_hash: Option<String>,
    pub signed_at: Option<DateTime<Utc>>,
    pub expires_at: Option<NaiveDate>,
    pub selected_pharmacy_name: Option<String>,
    pub dispensed_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub revocation_reason: Option<String>,
    pub cds_override_logged: bool,
    pub cds_override_reason: Option<String>,
    pub items: Vec<PrescriptionItemView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabOrderView {
    pub id: Uuid,
    pub encounter_id: Uuid,
    pub patient_id: Uuid,
    pub doctor_id: Uuid,
    pub order_number: String,
    pub order_category: String,
    pub test_code: String,
    pub test_name: String,
    pub priority: String,
    pub status: String,
    pub clinical_indication: Option<String>,
    pub fasting_required: bool,
    pub external_lab_name: Option<String>,
    pub sample_collected_at: Option<DateTime<Utc>>,
    pub result_received_at: Option<DateTime<Utc>>,
    pub reviewed_at: Option<DateTime<Utc>>,
    pub has_abnormal_results: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReferralView {
    pub id: Uuid,
    pub encounter_id: Uuid,
    pub patient_id: Uuid,
    pub referring_doctor_id: Uuid,
    pub referral_type: String,
    pub target_department_id: Option<Uuid>,
    pub target_doctor_id: Option<Uuid>,
    pub external_specialist_name: Option<String>,
    pub external_facility_name: Option<String>,
    pub urgency: String,
    pub clinical_summary: String,
    pub reason_for_referral: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CarePlanTaskView {
    pub id: Uuid,
    pub care_plan_id: Uuid,
    pub patient_id: Uuid,
    pub assigned_staff_id: Option<Uuid>,
    pub task_type: String,
    pub title: String,
    pub instructions: Option<String>,
    pub due_at: DateTime<Utc>,
    pub status: String,
    pub completed_at: Option<DateTime<Utc>>,
    pub outcome_notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CarePlanView {
    pub id: Uuid,
    pub encounter_id: Uuid,
    pub patient_id: Uuid,
    pub doctor_id: Uuid,
    pub assigned_nurse_staff_id: Option<Uuid>,
    pub title: String,
    pub goals: Vec<Value>,
    pub lifestyle_instructions: Option<String>,
    pub medication_adherence_schedule: Vec<Value>,
    pub education_handouts: Vec<Value>,
    pub follow_up_due_date: Option<NaiveDate>,
    pub status: String,
    pub tasks: Vec<CarePlanTaskView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncounterDetailView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    pub patient_id: Uuid,
    pub doctor_id: Uuid,
    pub appointment_id: Option<Uuid>,
    pub async_consultation_id: Option<Uuid>,
    pub encounter_number: String,
    pub encounter_type: String,
    pub status: String,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    pub follow_up_chat_expires_at: Option<DateTime<Utc>>,
    pub follow_up_message_limit: i16,
    pub triage: Option<TriageIntakeView>,
    pub clinical_notes: Vec<ClinicalNoteView>,
    pub diagnoses: Vec<DiagnosisView>,
    pub prescriptions: Vec<PrescriptionView>,
    pub lab_orders: Vec<LabOrderView>,
    pub referrals: Vec<ReferralView>,
    pub care_plan: Option<CarePlanView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatientLongitudinalChartView {
    pub patient: PatientProfileView,
    pub allergies: Vec<AllergyView>,
    pub encounters: Vec<EncounterDetailView>,
    pub active_prescriptions: Vec<PrescriptionView>,
    pub recent_lab_orders: Vec<LabOrderView>,
    pub attachments: Vec<MedicalAttachmentView>,
    pub is_read_only: bool,
    pub break_glass_banner: Option<BreakGlassBannerView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TimelineItemType {
    Encounter,
    Diagnosis,
    Allergy,
    Referral,
    Attachment,
}

impl TimelineItemType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Encounter => "Encounter",
            Self::Diagnosis => "Diagnosis",
            Self::Allergy => "Allergy",
            Self::Referral => "Referral",
            Self::Attachment => "Attachment",
        }
    }

    pub fn parse_filter(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "Encounter" => Ok(Self::Encounter),
            "Diagnosis" => Ok(Self::Diagnosis),
            "Allergy" => Ok(Self::Allergy),
            "Referral" => Ok(Self::Referral),
            "Attachment" => Ok(Self::Attachment),
            _ => Err(DomainError::validation_field(
                "item_type",
                "INVALID_ITEM_TYPE",
                "item_type must be one of Encounter, Diagnosis, Allergy, Referral, Attachment",
            )),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatientTimelineItemView {
    pub item_type: TimelineItemType,
    pub occurred_at: DateTime<Utc>,
    pub entity_id: Uuid,
    pub summary: String,
    pub payload: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatientTimelineResponse {
    pub data: Vec<PatientTimelineItemView>,
    pub meta: CursorPageMeta,
}

/// Composite keyset cursor for heterogeneous `UNION ALL` timeline rows ordered by
/// `(occurred_at DESC, entity_id DESC)`.
/// Complexity: O(1) encode/decode time and space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineCursor {
    pub occurred_at: DateTime<Utc>,
    pub entity_id: Uuid,
}

impl TimelineCursor {
    pub fn encode(self) -> String {
        format!("{}_{}", self.occurred_at.timestamp_micros(), self.entity_id)
    }

    pub fn decode(raw: &str) -> Result<Self, DomainError> {
        let trimmed = raw.trim();
        let (micros_str, id_str) = trimmed.split_once('_').ok_or_else(|| {
            DomainError::validation_field(
                "cursor",
                "INVALID_CURSOR",
                "Timeline cursor format is invalid",
            )
        })?;
        let micros = micros_str.parse::<i64>().map_err(|_| {
            DomainError::validation_field(
                "cursor",
                "INVALID_CURSOR",
                "Timeline cursor timestamp is invalid",
            )
        })?;
        let occurred_at = Utc.timestamp_micros(micros).single().ok_or_else(|| {
            DomainError::validation_field(
                "cursor",
                "INVALID_CURSOR",
                "Timeline cursor timestamp is out of range",
            )
        })?;
        let entity_id = Uuid::parse_str(id_str).map_err(|_| {
            DomainError::validation_field(
                "cursor",
                "INVALID_CURSOR",
                "Timeline cursor entity UUID is invalid",
            )
        })?;
        Ok(Self {
            occurred_at,
            entity_id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeline_cursor_round_trips_and_validates_item_types() {
        let ts = Utc.timestamp_micros(1_766_300_000_123_456).unwrap();
        let id = Uuid::now_v7();
        let cursor = TimelineCursor {
            occurred_at: ts,
            entity_id: id,
        };
        let encoded = cursor.encode();
        assert_eq!(TimelineCursor::decode(&encoded).unwrap(), cursor);
        assert!(TimelineCursor::decode("bad-cursor").is_err());

        assert_eq!(
            TimelineItemType::parse_filter("Diagnosis").unwrap(),
            TimelineItemType::Diagnosis
        );
        assert!(TimelineItemType::parse_filter("Unknown").is_err());
    }
}
