//! Route skeleton for `admin_governance` — generated 1:1 from `api/openapi.yaml`.
//! Every OpenAPI operation is pre-registered so no endpoint is missed across Milestones 1–4.

use crate::{error::ApiError, state::AppState};
use axum::{
    routing::{delete, get, patch, post},
    Router,
};
use clinic_domain::shared::error::DomainError;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/analytics/kpis", get(get_admin_kpis))
        .route("/admin/audit-logs", get(search_audit_logs))
        .route("/admin/audit-logs/export", get(export_audit_logs))
        .route(
            "/admin/branches",
            get(list_admin_branches).post(create_branch),
        )
        .route("/admin/branches/:id", patch(update_branch))
        .route("/admin/break-glass-events", get(list_break_glass_events))
        .route(
            "/admin/break-glass-events/:id",
            get(get_break_glass_event_detail),
        )
        .route(
            "/admin/clinic-doctors",
            get(list_clinic_doctors).post(assign_doctor_to_clinic_branch),
        )
        .route(
            "/admin/clinic-doctors/:id",
            delete(unassign_doctor_from_clinic_branch),
        )
        .route(
            "/admin/clinical-note-templates",
            get(list_clinical_note_templates).post(create_clinical_note_template),
        )
        .route(
            "/admin/clinical-note-templates/:id",
            patch(update_clinical_note_template).delete(delete_clinical_note_template),
        )
        .route(
            "/admin/clinics",
            get(list_admin_clinics).post(create_clinic),
        )
        .route(
            "/admin/clinics/:clinicId/settings",
            get(get_clinic_settings).patch(update_clinic_settings),
        )
        .route(
            "/admin/consent-templates",
            get(list_admin_consent_templates).post(publish_consent_template_version),
        )
        .route(
            "/admin/departments",
            get(list_admin_departments).post(create_department),
        )
        .route("/admin/departments/:id", patch(update_department))
        .route(
            "/admin/doctors/:doctorId/approve",
            post(approve_doctor_verification),
        )
        .route(
            "/admin/doctors/:doctorId/reject",
            post(reject_doctor_verification),
        )
        .route(
            "/admin/doctors/verification-queue",
            get(list_doctor_verification_queue),
        )
        .route(
            "/admin/formulary-drugs",
            get(list_admin_formulary_drugs).post(create_formulary_drug),
        )
        .route("/admin/formulary-drugs/:id", patch(update_formulary_drug))
        .route("/admin/privacy-requests", get(list_admin_privacy_requests))
        .route(
            "/admin/privacy-requests/:id/process",
            post(process_admin_privacy_request),
        )
        .route("/admin/rooms", get(list_admin_rooms).post(create_room))
        .route("/admin/rooms/:id", patch(update_room).delete(delete_room))
        .route(
            "/admin/staff-members",
            get(list_staff_members).post(provision_staff_member),
        )
        .route("/admin/staff-members/:id", patch(update_staff_member))
        .route(
            "/admin/triage-questionnaires",
            get(list_admin_triage_questionnaires).post(create_triage_questionnaire),
        )
        .route(
            "/admin/triage-questionnaires/:id",
            patch(update_triage_questionnaire).delete(delete_triage_questionnaire),
        )
}

/// GET /admin/analytics/kpis [Milestone 1] — Operational KPIs (completed visits, no-show rate, revenue, avg wait time) backed by read replica (SCR-055)
async fn get_admin_kpis() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/analytics/kpis",
    }))
}
/// GET /admin/audit-logs [Milestone 1] — Read-only Immutable PHI AuditLog Explorer across monthly partitions (SCR-060)
async fn search_audit_logs() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/audit-logs",
    }))
}
/// GET /admin/audit-logs/export [Milestone 1] — Export filtered AuditLog compliance report as CSV/JSON (logs PHIExport) (SCR-060)
async fn export_audit_logs() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/audit-logs/export",
    }))
}
/// GET /admin/branches [Milestone 1] — List clinic branches (SCR-056)
async fn list_admin_branches() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/branches",
    }))
}
/// POST /admin/branches [Milestone 1] — Create physical/virtual/hybrid Branch (SCR-056)
async fn create_branch() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /admin/branches",
    }))
}
/// PATCH /admin/branches/{id} [Milestone 1] — Update Branch details or operating hours (SCR-056)
async fn update_branch() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "PATCH /admin/branches/{id}",
    }))
}
/// GET /admin/break-glass-events [Milestone 1] — Admin Break-Glass Emergency Review Queue (SCR-061)
async fn list_break_glass_events() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/break-glass-events",
    }))
}
/// GET /admin/break-glass-events/{id} [Milestone 1] — Inspect BreakGlassEvent with its 1:1 Critical AuditLog and all PHI read events during the window (SCR-061)
async fn get_break_glass_event_detail() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/break-glass-events/{id}",
    }))
}
/// GET /admin/clinic-doctors [Milestone 1] — List doctors assigned to current Clinic/Branches and Departments (SCR-058)
async fn list_clinic_doctors() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/clinic-doctors",
    }))
}
/// POST /admin/clinic-doctors [Milestone 1] — Assign Doctor to Clinic/Branch (`clinic_doctors`) and Departments (`department_doctors`) (SCR-058)
async fn assign_doctor_to_clinic_branch() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /admin/clinic-doctors",
    }))
}
/// DELETE /admin/clinic-doctors/{id} [Milestone 1] — Remove/deactivate a Doctor's Clinic/Branch assignment (SCR-058)
async fn unassign_doctor_from_clinic_branch() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "DELETE /admin/clinic-doctors/{id}",
    }))
}
/// GET /admin/clinical-note-templates [Milestone 1] — List specialty SOAP ClinicalNote templates (SCR-059)
async fn list_clinical_note_templates() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/clinical-note-templates",
    }))
}
/// POST /admin/clinical-note-templates [Milestone 1] — Create specialty SOAP template (SCR-059)
async fn create_clinical_note_template() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /admin/clinical-note-templates",
    }))
}
/// PATCH /admin/clinical-note-templates/{id} [Milestone 1] — Update specialty SOAP template (SCR-059)
async fn update_clinical_note_template() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "PATCH /admin/clinical-note-templates/{id}",
    }))
}
/// DELETE /admin/clinical-note-templates/{id} [Milestone 1] — Soft-delete specialty SOAP template (SCR-059)
async fn delete_clinical_note_template() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "DELETE /admin/clinical-note-templates/{id}",
    }))
}
/// GET /admin/clinics [Milestone 1] — List clinics assigned to authenticated Clinic Admin (or all clinics for PlatformAdmin) (SCR-056)
async fn list_admin_clinics() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/clinics",
    }))
}
/// POST /admin/clinics [Milestone 1] — [PlatformAdmin Only] Provision a new Clinic tenant (requires app.is_platform_admin=true) (SCR-056)
async fn create_clinic() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /admin/clinics",
    }))
}
/// GET /admin/clinics/{clinicId}/settings [Milestone 1] — Read clinic cancellation/no-show windows, Break-Glass TTL (15-60m), retention years & channel config (SCR-062)
async fn get_clinic_settings() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/clinics/{clinicId}/settings",
    }))
}
/// PATCH /admin/clinics/{clinicId}/settings [Milestone 1] — Update clinic governance & compliance settings (writes SystemConfigChanged AuditLog) (SCR-056, SCR-062)
async fn update_clinic_settings() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "PATCH /admin/clinics/{clinicId}/settings",
    }))
}
/// GET /admin/consent-templates [Milestone 1] — List versioned digital ConsentTemplates (SCR-062)
async fn list_admin_consent_templates() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/consent-templates",
    }))
}
/// POST /admin/consent-templates [Milestone 1] — Publish a new bilingual version of Telemedicine/Privacy/Recording ConsentTemplate (SCR-062)
async fn publish_consent_template_version() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /admin/consent-templates",
    }))
}
/// GET /admin/departments [Milestone 1] — List clinic departments/specialties (SCR-056)
async fn list_admin_departments() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/departments",
    }))
}
/// POST /admin/departments [Milestone 1] — Create Department under a Branch (SCR-056)
async fn create_department() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /admin/departments",
    }))
}
/// PATCH /admin/departments/{id} [Milestone 1] — Update Department (SCR-056)
async fn update_department() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "PATCH /admin/departments/{id}",
    }))
}
/// POST /admin/doctors/{doctorId}/approve [Milestone 1] — Clinic Admin approves Doctor belonging to current Clinic (logs DoctorVerified) (SCR-057)
async fn approve_doctor_verification() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /admin/doctors/{doctorId}/approve",
    }))
}
/// POST /admin/doctors/{doctorId}/reject [Milestone 1] — Clinic Admin rejects Doctor belonging to current Clinic with mandatory reason (SCR-057)
async fn reject_doctor_verification() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /admin/doctors/{doctorId}/reject",
    }))
}
/// GET /admin/doctors/verification-queue [Milestone 1] — List Pending/Rejected/Expired doctor license queue scoped strictly to current Clinic (SCR-057)
async fn list_doctor_verification_queue() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/doctors/verification-queue",
    }))
}
/// GET /admin/formulary-drugs [Milestone 1] — Manage global/clinic FormularyDrug catalog (SCR-059)
async fn list_admin_formulary_drugs() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/formulary-drugs",
    }))
}
/// POST /admin/formulary-drugs [Milestone 1] — Add FormularyDrug entry with RxNorm/ATC/SFDA and CDS allergy classes (SCR-059)
async fn create_formulary_drug() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /admin/formulary-drugs",
    }))
}
/// PATCH /admin/formulary-drugs/{id} [Milestone 1] — Update FormularyDrug entry (SCR-059)
async fn update_formulary_drug() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "PATCH /admin/formulary-drugs/{id}",
    }))
}
/// GET /admin/privacy-requests [Milestone 1] — Clinic/Platform Admin queue of GDPR/PDPL DataExport & RightToErasure requests (SCR-060)
async fn list_admin_privacy_requests() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/privacy-requests",
    }))
}
/// POST /admin/privacy-requests/{id}/process [Milestone 1] — Admin approves/rejects GDPR/PDPL erasure request, invoking SECURITY DEFINER patient_anonymize_pii() (NFR-2.3, SCR-060)
async fn process_admin_privacy_request() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /admin/privacy-requests/{id}/process",
    }))
}
/// GET /admin/rooms [Milestone 1] — List physical rooms (SCR-056)
async fn list_admin_rooms() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/rooms",
    }))
}
/// POST /admin/rooms [Milestone 1] — Provision physical Room in a Branch (SCR-056)
async fn create_room() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /admin/rooms",
    }))
}
/// PATCH /admin/rooms/{id} [Milestone 1] — Update physical Room (SCR-056)
async fn update_room() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "PATCH /admin/rooms/{id}",
    }))
}
/// DELETE /admin/rooms/{id} [Milestone 1] — Soft-delete physical Room (SCR-056)
async fn delete_room() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "DELETE /admin/rooms/{id}",
    }))
}
/// GET /admin/staff-members [Milestone 1] — List clinic StaffMember accounts & role/branch assignments (SCR-058)
async fn list_staff_members() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/staff-members",
    }))
}
/// POST /admin/staff-members [Milestone 1] — Provision Nurse, Receptionist, BillingSpecialist, or Admin account scoped to Clinic/Branch (SCR-058)
async fn provision_staff_member() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /admin/staff-members",
    }))
}
/// PATCH /admin/staff-members/{id} [Milestone 1] — Update StaffMember branch, role, permissions override, or active status (SCR-058)
async fn update_staff_member() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "PATCH /admin/staff-members/{id}",
    }))
}
/// GET /admin/triage-questionnaires [Milestone 1] — List dynamic TriageIntake questionnaires (SCR-059)
async fn list_admin_triage_questionnaires() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /admin/triage-questionnaires",
    }))
}
/// POST /admin/triage-questionnaires [Milestone 1] — Create dynamic pre-visit TriageQuestionnaire (SCR-059)
async fn create_triage_questionnaire() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /admin/triage-questionnaires",
    }))
}
/// PATCH /admin/triage-questionnaires/{id} [Milestone 1] — Update TriageQuestionnaire (SCR-059)
async fn update_triage_questionnaire() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "PATCH /admin/triage-questionnaires/{id}",
    }))
}
/// DELETE /admin/triage-questionnaires/{id} [Milestone 1] — Soft-delete TriageQuestionnaire (SCR-059)
async fn delete_triage_questionnaire() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "DELETE /admin/triage-questionnaires/{id}",
    }))
}
