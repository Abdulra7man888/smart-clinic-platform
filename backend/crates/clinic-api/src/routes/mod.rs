//! Complete REST API (`/api/v1`) router merging all 10 OpenAPI tag modules (253 operations).

pub mod admin_governance;
pub mod auth_public;
pub mod billing_insurance;
pub mod consultations_media;
pub mod ehr_clinical;
pub mod engagement_compliance;
pub mod health_webhooks;
pub mod identity_tenancy;
pub mod prescriptions_labs;
pub mod scheduling;

use crate::state::AppState;
use axum::Router;

pub const REGISTERED_OPENAPI_OPERATIONS: usize = 253;

pub fn api_v1_router() -> Router<AppState> {
    Router::new()
        .merge(admin_governance::router())
        .merge(auth_public::router())
        .merge(billing_insurance::router())
        .merge(consultations_media::router())
        .merge(ehr_clinical::router())
        .merge(engagement_compliance::router())
        .merge(health_webhooks::router())
        .merge(identity_tenancy::router())
        .merge(prescriptions_labs::router())
        .merge(scheduling::router())
}
