//! Route skeleton for `identity_tenancy` — generated 1:1 from `api/openapi.yaml`.
//! Every OpenAPI operation is pre-registered so no endpoint is missed across Milestones 1–4.

use crate::{error::ApiError, state::AppState};
use axum::{
    routing::{delete, get, post},
    Router,
};
use clinic_domain::shared::error::DomainError;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/consents/pending", get(get_pending_consents))
        .route(
            "/consents/records",
            get(list_consent_records).post(create_consent_record),
        )
        .route("/consents/records/:id/revoke", post(revoke_consent_record))
        .route(
            "/doctors/me",
            get(get_doctor_self_profile).patch(update_doctor_self_profile),
        )
        .route(
            "/doctors/me/credentials/submit",
            post(submit_doctor_credentials),
        )
        .route("/doctors/me/dashboard", get(get_doctor_dashboard))
        .route("/doctors/me/patients", get(list_doctor_rebac_patients))
        .route(
            "/patients/:patientId",
            get(get_patient_profile).patch(update_patient_profile),
        )
        .route("/patients/me/dashboard", get(get_patient_dashboard))
        .route(
            "/patients/me/dependents",
            get(list_dependents).post(create_dependent),
        )
        .route("/patients/search", get(search_clinic_patients))
        .route("/patients/walk-in", post(register_walk_in_patient))
        .route(
            "/privacy/requests",
            get(list_privacy_requests).post(create_privacy_request),
        )
        .route(
            "/privacy/requests/:id/download-url",
            get(get_privacy_export_download_url),
        )
        .route(
            "/users/me",
            get(get_current_user).patch(update_current_user),
        )
        .route("/users/me/sessions", get(list_user_sessions))
        .route("/users/me/sessions/:sessionId", delete(revoke_user_session))
}

/// GET /consents/pending [Milestone 1] — Check mandatory active ConsentTemplate versions pending signature (SCR-004)
async fn get_pending_consents() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /consents/pending",
    }))
}
/// GET /consents/records [Milestone 1] — List signed digital consent history (SCR-008)
async fn list_consent_records() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /consents/records",
    }))
}
/// POST /consents/records [Milestone 1] — Sign a versioned ConsentTemplate (Telemedicine, PrivacyPolicy, GuardianConsent, etc.) (SCR-004, SCR-027, SCR-048)
async fn create_consent_record() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /consents/records",
    }))
}
/// POST /consents/records/{id}/revoke [Milestone 1] — One-time revocation of an active ConsentRecord (sets revoked_at; signed fields remain immutable per 0009) (SCR-008)
async fn revoke_consent_record() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /consents/records/{id}/revoke",
    }))
}
/// GET /doctors/me [Milestone 1] — Get authenticated Doctor profile, license verification status, and compensation model (SCR-040)
async fn get_doctor_self_profile() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /doctors/me",
    }))
}
/// PATCH /doctors/me [Milestone 1] — Update Doctor bio, languages, digital signature key, and availability toggle (SCR-040)
async fn update_doctor_self_profile() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "PATCH /doctors/me",
    }))
}
/// POST /doctors/me/credentials/submit [Milestone 1] — Upload/resubmit medical license & specialty certificates for Admin verification (SCR-040)
async fn submit_doctor_credentials() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /doctors/me/credentials/submit",
    }))
}
/// GET /doctors/me/dashboard [Milestone 1] — Doctor Console daily queue, waiting room alerts, abnormal lab count, and license expiry status (SCR-028)
async fn get_doctor_dashboard() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /doctors/me/dashboard",
    }))
}
/// GET /doctors/me/patients [Milestone 1] — ReBAC-scoped Patient Directory containing only patients with active/historical care relationship (SCR-037)
async fn list_doctor_rebac_patients() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /doctors/me/patients",
    }))
}
/// GET /patients/{patientId} [Milestone 1] — Read patient demographics & medical baseline (ReBAC + Break-Glass guarded) (SCR-026)
async fn get_patient_profile() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /patients/{patientId}",
    }))
}
/// PATCH /patients/{patientId} [Milestone 1] — Update patient demographics, emergency contact, and medical baseline (SCR-026, SCR-027)
async fn update_patient_profile() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "PATCH /patients/{patientId}",
    }))
}
/// GET /patients/me/dashboard [Milestone 1] — Aggregated Patient Portal dashboard (next visit, pending triage, unpaid invoices, active Rx count) (SCR-010)
async fn get_patient_dashboard() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /patients/me/dashboard",
    }))
}
/// GET /patients/me/dependents [Milestone 1] — List family/dependent profiles managed by primary Patient account holder (SCR-027)
async fn list_dependents() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /patients/me/dependents",
    }))
}
/// POST /patients/me/dependents [Milestone 1] — Create depth-1 dependent Patient profile with guardian linkage (SCR-027)
async fn create_dependent() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /patients/me/dependents",
    }))
}
/// GET /patients/search [Milestone 1] — Clinic-scoped Receptionist/Admin patient lookup by name, MRN, or hashed National ID (SCR-045)
async fn search_clinic_patients() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /patients/search",
    }))
}
/// POST /patients/walk-in [Milestone 1] — Receptionist quick walk-in patient registration (SCR-048)
async fn register_walk_in_patient() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /patients/walk-in",
    }))
}
/// GET /privacy/requests [Milestone 1] — List GDPR/PDPL data export and right-to-erasure requests (SCR-008)
async fn list_privacy_requests() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /privacy/requests",
    }))
}
/// POST /privacy/requests [Milestone 1] — Submit GDPR/PDPL DataExport or RightToErasure request with re-authentication (SCR-008)
async fn create_privacy_request() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /privacy/requests",
    }))
}
/// GET /privacy/requests/{id}/download-url [Milestone 1] — Mint short-lived presigned download URL for completed GDPR/PDPL export bundle (SCR-008)
async fn get_privacy_export_download_url() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /privacy/requests/{id}/download-url",
    }))
}
/// GET /users/me [Milestone 1] — Get authenticated user profile, preferences, and accessible clinics/roles (SCR-008)
async fn get_current_user() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /users/me",
    }))
}
/// PATCH /users/me [Milestone 1] — Update locale (en/ar), timezone, Light/Dark theme, and notification preferences (SCR-008)
async fn update_current_user() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "PATCH /users/me",
    }))
}
/// GET /users/me/sessions [Milestone 1] — List active devices & sessions for authenticated user (SCR-008)
async fn list_user_sessions() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /users/me/sessions",
    }))
}
/// DELETE /users/me/sessions/{sessionId} [Milestone 1] — Revoke a specific active device session immediately (SCR-008)
async fn revoke_user_session() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "DELETE /users/me/sessions/{sessionId}",
    }))
}
