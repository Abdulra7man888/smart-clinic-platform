//! Route router for `ehr_clinical` — aligned 1:1 with `api/openapi.yaml`.
//! Pre-visit triage, nurse vitals, and quarantined attachments live in `triage_attachments.rs`.

mod triage_attachments;

use crate::{error::ApiError, state::AppState};
use axum::{
    routing::{get, patch, post},
    Router,
};
use clinic_domain::shared::error::DomainError;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(triage_attachments::router())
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
}

/// GET /care-plan-tasks [Milestone 3] — Nurse assigned CarePlan follow-up and outreach tasks queue (SCR-043)
async fn list_nurse_care_plan_tasks() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /care-plan-tasks",
    }))
}
/// PATCH /care-plan-tasks/{taskId} [Milestone 3] — Complete or update a CarePlanTask (SCR-021, SCR-043)
async fn update_care_plan_task() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "PATCH /care-plan-tasks/{taskId}",
    }))
}
/// PATCH /clinical-notes/{id} [Milestone 3] — Update unsigned Draft ClinicalNote (SCR-031)
async fn update_clinical_note_draft() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "PATCH /clinical-notes/{id}",
    }))
}
/// GET /clinical-notes/{id}/amendments [Milestone 3] — List append-only NoteAmendments (SCR-032, SCR-037B)
async fn list_note_amendments() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /clinical-notes/{id}/amendments",
    }))
}
/// POST /clinical-notes/{id}/amendments [Milestone 3] — Append versioned NoteAmendment (SCR-032)
async fn append_note_amendment() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /clinical-notes/{id}/amendments",
    }))
}
/// POST /clinical-notes/{id}/sign [Milestone 3] — Digitally sign & permanently lock ClinicalNote (SCR-032)
async fn sign_clinical_note() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /clinical-notes/{id}/sign",
    }))
}
/// GET /encounters/{id} [Milestone 3] — Read Encounter with ClinicalNotes, Diagnoses, Prescriptions, LabOrders (SCR-020, SCR-031)
async fn get_encounter() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /encounters/{id}",
    }))
}
/// POST /encounters/{id}/care-plan [Milestone 3] — Author ongoing CarePlan goals and nurse tasks (SCR-036)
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
/// POST /encounters/{id}/clinical-notes [Milestone 3] — Create Draft SOAP ClinicalNote (SCR-031)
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
/// POST /encounters/{id}/finalize [Milestone 3] — Finalize Encounter & transition Appointment to Completed (SCR-031)
async fn finalize_encounter() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /encounters/{id}/finalize",
    }))
}
/// POST /encounters/{id}/referrals [Milestone 3] — Issue Internal or External Specialist Referral (SCR-036)
async fn create_referral() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /encounters/{id}/referrals",
    }))
}
/// GET /patients/{patientId}/allergies [Milestone 3] — List longitudinal Allergy baseline (SCR-026/031/037B/042)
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
/// PATCH /patients/{patientId}/allergies/{allergyId} [Milestone 3] — Update allergy severity/status (SCR-026, SCR-042)
async fn update_patient_allergy() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "PATCH /patients/{patientId}/allergies/{allergyId}",
    }))
}
/// DELETE /patients/{patientId}/allergies/{allergyId} [Milestone 3] — Mark allergy Inactive/Refuted (SCR-026)
async fn refute_patient_allergy() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "DELETE /patients/{patientId}/allergies/{allergyId}",
    }))
}
/// GET /patients/{patientId}/care-plans [Milestone 3] — List active/past CarePlans (SCR-021)
async fn list_patient_care_plans() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /patients/{patientId}/care-plans",
    }))
}
/// GET /patients/{patientId}/chart [Milestone 3] — Unified Doctor/Nurse Longitudinal Patient Chart (SCR-031, SCR-037, SCR-037B)
async fn get_patient_longitudinal_chart() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /patients/{patientId}/chart",
    }))
}
/// GET /patients/{patientId}/timeline [Milestone 3] — Chronological patient EHR timeline (SCR-020)
async fn get_patient_timeline() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /patients/{patientId}/timeline",
    }))
}
