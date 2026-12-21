//! Route skeleton for `ehr_clinical` — generated 1:1 from `api/openapi.yaml`.
//! Every OpenAPI operation is pre-registered so no endpoint is missed across Milestones 1–4.

use crate::{error::ApiError, state::AppState};
use axum::{
    routing::{get, patch, post},
    Router,
};
use clinic_domain::shared::error::DomainError;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/appointments/:id/triage",
            get(get_appointment_triage)
                .post(submit_patient_triage)
                .patch(nurse_update_triage_vitals),
        )
        .route("/attachments/:id", get(get_attachment_status))
        .route(
            "/attachments/:id/confirm-upload",
            post(confirm_attachment_upload),
        )
        .route(
            "/attachments/:id/download-url",
            get(get_attachment_download_url),
        )
        .route(
            "/attachments/presign-upload",
            post(presign_attachment_upload),
        )
        .route("/care-plan-tasks", get(list_nurse_care_plan_tasks))
        .route("/care-plan-tasks/:taskId", patch(update_care_plan_task))
        .route("/clinical-notes/:id", patch(update_clinical_note_draft))
        .route(
            "/clinical-notes/:id/amendments",
            get(list_note_amendments).post(append_note_amendment),
        )
        .route("/clinical-notes/:id/sign", post(sign_clinical_note))
        .route("/encounters/:id", get(get_encounter))
        .route(
            "/encounters/:id/care-plan",
            post(create_care_plan).patch(update_care_plan),
        )
        .route(
            "/encounters/:id/clinical-notes",
            post(create_clinical_note_draft),
        )
        .route("/encounters/:id/diagnoses", post(add_encounter_diagnosis))
        .route("/encounters/:id/finalize", post(finalize_encounter))
        .route("/encounters/:id/referrals", post(create_referral))
        .route(
            "/patients/:patientId/allergies",
            get(list_patient_allergies).post(create_patient_allergy),
        )
        .route(
            "/patients/:patientId/allergies/:allergyId",
            patch(update_patient_allergy).delete(refute_patient_allergy),
        )
        .route(
            "/patients/:patientId/care-plans",
            get(list_patient_care_plans),
        )
        .route(
            "/patients/:patientId/chart",
            get(get_patient_longitudinal_chart),
        )
        .route("/patients/:patientId/timeline", get(get_patient_timeline))
        .route(
            "/triage/questionnaires",
            get(list_active_triage_questionnaires),
        )
}

/// GET /appointments/{id}/triage [Milestone 3] — Read TriageIntake (chief complaint, AI intake summary, vitals) (SCR-030, SCR-042)
async fn get_appointment_triage() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /appointments/{id}/triage",
    }))
}
/// POST /appointments/{id}/triage [Milestone 3] — Patient submits pre-visit TriageIntake questionnaire & self-reported vitals (SCR-015)
async fn submit_patient_triage() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /appointments/{id}/triage",
    }))
}
/// PATCH /appointments/{id}/triage [Milestone 3] — Nurse verifies/records clinical vitals (vitals_source=NurseVerified) and urgent flags (SCR-042)
async fn nurse_update_triage_vitals() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "PATCH /appointments/{id}/triage",
    }))
}
/// GET /attachments/{id} [Milestone 3] — Check MedicalAttachment metadata, ClamAV scan_status (PendingScan/Clean/Infected), and AI ocr_status (SCR-020, SCR-023)
async fn get_attachment_status() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /attachments/{id}",
    }))
}
/// POST /attachments/{id}/confirm-upload [Milestone 3] — Confirm direct-to-S3 presigned PUT into quarantine/ and enqueue ClamAV + MIME scan via outbox_events (SCR-015, 017, 018, 023, 040)
async fn confirm_attachment_upload() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /attachments/{id}/confirm-upload",
    }))
}
/// GET /attachments/{id}/download-url [Milestone 3] — Mint short-lived (3m) S3 presigned GET URL after RBAC/ReBAC/Break-Glass check & PHIRead AuditLog (SCR-020, SCR-037B)
async fn get_attachment_download_url() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /attachments/{id}/download-url",
    }))
}
/// POST /attachments/presign-upload [Milestone 3] — Mint short-lived (5m) private S3 presigned PUT URL into quarantine/ prefix for ClamAV + MIME validation (SCR-006, 015, 017, 018, 023, 040)
async fn presign_attachment_upload() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /attachments/presign-upload",
    }))
}
/// GET /care-plan-tasks [Milestone 3] — Nurse assigned CarePlan follow-up and outreach tasks queue (SCR-043)
async fn list_nurse_care_plan_tasks() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /care-plan-tasks",
    }))
}
/// PATCH /care-plan-tasks/{taskId} [Milestone 3] — Complete or update a CarePlanTask (Patient adherence checkoff or Nurse outreach) (SCR-021, SCR-043)
async fn update_care_plan_task() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "PATCH /care-plan-tasks/{taskId}",
    }))
}
/// PATCH /clinical-notes/{id} [Milestone 3] — Update unsigned Draft ClinicalNote (blocked with 422 once signed_at IS NOT NULL per FR-4.3) (SCR-031)
async fn update_clinical_note_draft() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "PATCH /clinical-notes/{id}",
    }))
}
/// GET /clinical-notes/{id}/amendments [Milestone 3] — List append-only NoteAmendments for a signed ClinicalNote (SCR-032, SCR-037B)
async fn list_note_amendments() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /clinical-notes/{id}/amendments",
    }))
}
/// POST /clinical-notes/{id}/amendments [Milestone 3] — Append versioned NoteAmendment to a signed ClinicalNote (original note never mutated) (SCR-032)
async fn append_note_amendment() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /clinical-notes/{id}/amendments",
    }))
}
/// POST /clinical-notes/{id}/sign [Milestone 3] — Digitally sign & permanently lock ClinicalNote (computes content_sha256 & signature_hash, logs NoteSigned) (SCR-032)
async fn sign_clinical_note() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /clinical-notes/{id}/sign",
    }))
}
/// GET /encounters/{id} [Milestone 3] — Read Encounter with ClinicalNotes, NoteAmendments, Diagnoses, Prescriptions, LabOrders, Referrals, and CarePlan (SCR-020, SCR-031)
async fn get_encounter() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /encounters/{id}",
    }))
}
/// POST /encounters/{id}/care-plan [Milestone 3] — Author ongoing CarePlan goals, medication schedule, handouts, and nurse tasks (SCR-036)
async fn create_care_plan() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /encounters/{id}/care-plan",
    }))
}
/// PATCH /encounters/{id}/care-plan [Milestone 3] — Update CarePlan goals or status (SCR-036)
async fn update_care_plan() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "PATCH /encounters/{id}/care-plan",
    }))
}
/// POST /encounters/{id}/clinical-notes [Milestone 3] — Create Draft SOAP ClinicalNote (optionally applying AI Scribe draft) (SCR-031)
async fn create_clinical_note_draft() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /encounters/{id}/clinical-notes",
    }))
}
/// POST /encounters/{id}/diagnoses [Milestone 3] — Add ICD-10 coded Diagnosis to Encounter (SCR-031)
async fn add_encounter_diagnosis() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /encounters/{id}/diagnoses",
    }))
}
/// POST /encounters/{id}/finalize [Milestone 3] — Finalize Encounter & transition Appointment InProgress -> Completed, setting follow-up chat window and triggering invoice settlement (SCR-031)
async fn finalize_encounter() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /encounters/{id}/finalize",
    }))
}
/// POST /encounters/{id}/referrals [Milestone 3] — Issue Internal (Department) or External Specialist Referral (SCR-036)
async fn create_referral() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /encounters/{id}/referrals",
    }))
}
/// GET /patients/{patientId}/allergies [Milestone 3] — List longitudinal Allergy baseline (powers CDS alerts & SCR-026/031/037B/042)
async fn list_patient_allergies() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /patients/{patientId}/allergies",
    }))
}
/// POST /patients/{patientId}/allergies [Milestone 3] — Record a patient Allergy (SCR-026, SCR-027, SCR-042)
async fn create_patient_allergy() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /patients/{patientId}/allergies",
    }))
}
/// PATCH /patients/{patientId}/allergies/{allergyId} [Milestone 3] — Update allergy severity/status or clinician verification (SCR-026, SCR-042)
async fn update_patient_allergy() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "PATCH /patients/{patientId}/allergies/{allergyId}",
    }))
}
/// DELETE /patients/{patientId}/allergies/{allergyId} [Milestone 3] — Mark allergy Inactive/Refuted (soft-clinical status change; preserves audit trail) (SCR-026)
async fn refute_patient_allergy() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "DELETE /patients/{patientId}/allergies/{allergyId}",
    }))
}
/// GET /patients/{patientId}/care-plans [Milestone 3] — List active/past CarePlans, adherence schedules, and handouts (SCR-021)
async fn list_patient_care_plans() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /patients/{patientId}/care-plans",
    }))
}
/// GET /patients/{patientId}/chart [Milestone 3] — Unified Doctor/Nurse Longitudinal Patient Chart; supports normal ReBAC OR time-boxed Read-Only Break-Glass via X-Break-Glass-Id (SCR-031, SCR-037, SCR-037B)
async fn get_patient_longitudinal_chart() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /patients/{patientId}/chart",
    }))
}
/// GET /patients/{patientId}/timeline [Milestone 3] — Chronological patient EHR timeline for Patient Portal (SCR-020)
async fn get_patient_timeline() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /patients/{patientId}/timeline",
    }))
}
/// GET /triage/questionnaires [Milestone 3] — Fetch active dynamic pre-visit triage questionnaire schema for department/clinic (SCR-015)
async fn list_active_triage_questionnaires() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /triage/questionnaires",
    }))
}
