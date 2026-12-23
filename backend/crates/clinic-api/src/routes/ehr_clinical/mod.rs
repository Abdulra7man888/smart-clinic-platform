//! Route aggregator for `ehr_clinical` — 100% live-wired with `api/openapi.yaml`.
//! Bounded context modules:
//! - `triage_attachments`: pre-visit triage, nurse vitals, quarantined attachments
//! - `allergies_chart`: longitudinal allergies, EHR chart, chronological timeline
//! - `encounters_notes`: encounters, immutable signed clinical notes, amendments, diagnoses, finalize
//! - `care_plans_referrals`: care plans, nurse/patient care tasks, internal/external referrals

mod allergies_chart;
mod care_plans_referrals;
mod encounters_notes;
mod triage_attachments;

use crate::state::AppState;
use axum::Router;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(triage_attachments::router())
        .merge(allergies_chart::router())
        .merge(encounters_notes::router())
        .merge(care_plans_referrals::router())
}
