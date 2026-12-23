//! Route skeleton for Lab & Imaging Orders (`M3-S4`) — aligned 1:1 with `api/openapi.yaml`.

use crate::{error::ApiError, state::AppState};
use axum::{
    routing::{get, post},
    Router,
};
use clinic_domain::shared::error::DomainError;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/encounters/:id/lab-orders",
            get(list_encounter_lab_orders).post(create_lab_order),
        )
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
}

async fn list_encounter_lab_orders() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /encounters/{id}/lab-orders",
    }))
}
async fn create_lab_order() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /encounters/{id}/lab-orders",
    }))
}
async fn list_doctor_lab_orders() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /lab-orders",
    }))
}
async fn cancel_lab_order() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /lab-orders/{id}/cancel",
    }))
}
async fn list_lab_order_results() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /lab-orders/{id}/results",
    }))
}
async fn ingest_lab_order_results() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /lab-orders/{id}/results",
    }))
}
async fn mark_lab_order_reviewed() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /lab-orders/{id}/review",
    }))
}
async fn mark_lab_order_sample_collected() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /lab-orders/{id}/sample-collected",
    }))
}
async fn register_external_lab_upload() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "POST /patients/{patientId}/external-lab-uploads",
    }))
}
async fn list_patient_lab_orders() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 3,
        endpoint: "GET /patients/{patientId}/lab-orders",
    }))
}
