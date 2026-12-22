//! Route skeleton for `prescriptions_labs` — generated 1:1 from `api/openapi.yaml`.
//! Every OpenAPI operation is pre-registered so no endpoint is missed across Milestones 1–4.

use crate::{
    error::ApiError, middleware::auth::AuthContext, services::clinical_catalogs, state::AppState,
};
use axum::{
    extract::{Query, State},
    routing::{get, patch, post},
    Json, Router,
};
use clinic_domain::{prescriptions_labs::formulary::FormularyDrugView, shared::error::DomainError};
use serde::{Deserialize, Serialize};

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/encounters/:id/lab-orders",
            get(list_encounter_lab_orders).post(create_lab_order),
        )
        .route(
            "/encounters/:id/prescriptions",
            post(create_draft_prescription),
        )
        .route("/formulary/drugs", get(search_formulary_drugs))
        .route("/lab-orders", get(list_doctor_lab_orders))
        .route("/lab-orders/:id/cancel", post(cancel_lab_order))
        .route(
            "/lab-orders/:id/results",
            get(list_lab_order_results).post(ingest_lab_order_results),
        )
        .route("/lab-orders/:id/review", post(mark_lab_order_reviewed))
        .route(
            "/lab-orders/:id/sample-collected",
            post(mark_lab_order_sample_collected),
        )
        .route(
            "/patients/:patientId/external-lab-uploads",
            post(register_external_lab_upload),
        )
        .route(
            "/patients/:patientId/lab-orders",
            get(list_patient_lab_orders),
        )
        .route(
            "/patients/:patientId/prescriptions",
            get(list_patient_prescriptions),
        )
        .route(
            "/prescriptions/:id/dispense",
            post(mark_prescription_dispensed),
        )
        .route("/prescriptions/:id/items", post(add_prescription_item))
        .route("/prescriptions/:id/pdf-url", get(get_prescription_pdf_url))
        .route(
            "/prescriptions/:id/pharmacy",
            patch(select_prescription_pharmacy),
        )
        .route("/prescriptions/:id/revoke", post(revoke_prescription))
        .route("/prescriptions/:id/sign", post(sign_prescription))
        .route("/prescriptions/cds-check", post(run_prescription_cds_check))
}

/// GET /encounters/{id}/lab-orders [Milestone 3] — List LabOrders placed during an Encounter (SCR-034)
async fn list_encounter_lab_orders() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /encounters/{id}/lab-orders",
    }))
}
/// POST /encounters/{id}/lab-orders [Milestone 3] — Place a new Lab or Imaging Order (SCR-034)
async fn create_lab_order() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /encounters/{id}/lab-orders",
    }))
}
/// POST /encounters/{id}/prescriptions [Milestone 3] — Author a Draft Prescription with optional replaces_prescription_id link (SCR-033)
async fn create_draft_prescription() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /encounters/{id}/prescriptions",
    }))
}
#[derive(Debug, Serialize)]
struct ListEnvelope<T> {
    data: Vec<T>,
}

#[derive(Debug, Deserialize)]
struct FormularySearchQuery {
    q: String,
    limit: Option<i64>,
}

/// GET /formulary/drugs — Bilingual EN/AR trigram autocomplete against active FormularyDrug catalog (SCR-033)
async fn search_formulary_drugs(
    State(state): State<AppState>,
    AuthContext(ctx): AuthContext,
    Query(q): Query<FormularySearchQuery>,
) -> Result<Json<ListEnvelope<FormularyDrugView>>, ApiError> {
    let data = clinical_catalogs::search_formulary_drugs(&state, &ctx, &q.q, q.limit.unwrap_or(20))
        .await
        .map_err(|e| ApiError::new(e, ctx.request_id))?;
    Ok(Json(ListEnvelope { data }))
}
/// GET /lab-orders [Milestone 3] — Doctor diagnostic orders & Priority Abnormal Review queue (SCR-028, SCR-034)
async fn list_doctor_lab_orders() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /lab-orders",
    }))
}
/// POST /lab-orders/{id}/cancel [Milestone 3] — Cancel LabOrder prior to sample collection (Ordered -> Cancelled) (SCR-034)
async fn cancel_lab_order() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /lab-orders/{id}/cancel",
    }))
}
/// GET /lab-orders/{id}/results [Milestone 3] — View structured biomarker rows with reference ranges, abnormal flags, and AI OCR confidence (SCR-023, SCR-034)
async fn list_lab_order_results() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /lab-orders/{id}/results",
    }))
}
/// POST /lab-orders/{id}/results [Milestone 3] — Ingest structured biomarker LabResults & transition LabOrder SampleCollected -> ResultReceived (FR-5.4, SCR-034)
async fn ingest_lab_order_results() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /lab-orders/{id}/results",
    }))
}
/// POST /lab-orders/{id}/review [Milestone 3] — Doctor marks ResultReceived -> ReviewedByDoctor and notifies Patient (SCR-034)
async fn mark_lab_order_reviewed() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /lab-orders/{id}/review",
    }))
}
/// POST /lab-orders/{id}/sample-collected [Milestone 3] — Nurse/Lab records specimen collection transitioning LabOrder Ordered -> SampleCollected (FR-5.4, SCR-034, SCR-042)
async fn mark_lab_order_sample_collected() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /lab-orders/{id}/sample-collected",
    }))
}
/// POST /patients/{patientId}/external-lab-uploads [Milestone 3] — Attach uploaded external Lab Report PDF for AI OCR biomarker extraction (SCR-023)
async fn register_external_lab_upload() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /patients/{patientId}/external-lab-uploads",
    }))
}
/// GET /patients/{patientId}/lab-orders [Milestone 3] — List diagnostic LabOrders & status tracker for Patient or Clinician Chart (SCR-023, SCR-037B)
async fn list_patient_lab_orders() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /patients/{patientId}/lab-orders",
    }))
}
/// GET /patients/{patientId}/prescriptions [Milestone 3] — List signed/past/revoked e-Prescriptions for Patient or Clinician Chart (SCR-022, SCR-037B)
async fn list_patient_prescriptions() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /patients/{patientId}/prescriptions",
    }))
}
/// POST /prescriptions/{id}/dispense [Milestone 3] — Confirm pharmacy dispensing transitioning Prescription Signed -> Dispensed (FR-5.3, SCR-033)
async fn mark_prescription_dispensed() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /prescriptions/{id}/dispense",
    }))
}
/// POST /prescriptions/{id}/items [Milestone 3] — Add medication line item to Draft Prescription (blocked once not Draft) (SCR-033)
async fn add_prescription_item() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /prescriptions/{id}/items",
    }))
}
/// GET /prescriptions/{id}/pdf-url [Milestone 3] — Mint short-lived presigned GET URL for signed eRx PDF (SCR-022)
async fn get_prescription_pdf_url() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /prescriptions/{id}/pdf-url",
    }))
}
/// PATCH /prescriptions/{id}/pharmacy [Milestone 3] — Patient selects fulfillment pharmacy and optionally dispatches e-dispensing API payload (SCR-022)
async fn select_prescription_pharmacy() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "PATCH /prescriptions/{id}/pharmacy",
    }))
}
/// POST /prescriptions/{id}/revoke [Milestone 3] — Revoke Signed Prescription before dispensing (Signed -> Revoked) with mandatory reason and optional replacement Draft (SCR-033)
async fn revoke_prescription() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /prescriptions/{id}/revoke",
    }))
}
/// POST /prescriptions/{id}/sign [Milestone 3] — Digitally sign Prescription (Draft -> Signed), generate tamper-evident PDF + QR hash; requires >=1 item and mandatory override reason if high-severity CDS alert exists (SCR-033)
async fn sign_prescription() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /prescriptions/{id}/sign",
    }))
}
/// POST /prescriptions/cds-check [Milestone 3] — Real-time Clinical Decision Support check for drug-allergy and drug-drug interactions before signing (FR-4.5, SCR-033)
async fn run_prescription_cds_check() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /prescriptions/cds-check",
    }))
}
