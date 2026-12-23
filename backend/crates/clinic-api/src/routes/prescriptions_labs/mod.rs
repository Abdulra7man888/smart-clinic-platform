//! Bounded Context 5 routes: E-Prescriptions, Formulary Search & Lab/Imaging Orders.

mod labs;
mod prescriptions;

use crate::state::AppState;
use axum::Router;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(prescriptions::router())
        .merge(labs::router())
}
