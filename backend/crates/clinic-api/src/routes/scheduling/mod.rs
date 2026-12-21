//! Thin HTTP route module for `scheduling` — aligned 1:1 with `api/openapi.yaml`.
//! Decomposed by domain sub-capability: discovery, schedules/rooms, appointments, and waitlist.

mod appointments;
mod discovery;
mod schedules_rooms;
mod waitlist;

use crate::state::AppState;
use axum::{
    routing::{delete, get, patch, post},
    Router,
};
use clinic_domain::shared::pagination::CursorPageMeta;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub(super) struct ListEnvelope<T> {
    pub data: Vec<T>,
}

#[derive(Debug, Serialize)]
pub(super) struct CursorPageEnvelope<T> {
    pub data: Vec<T>,
    pub meta: CursorPageMeta,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/appointments", get(appointments::list_appointments))
        .route("/appointments/:id", get(appointments::get_appointment))
        .route(
            "/appointments/:id/admit",
            post(appointments::admit_appointment),
        )
        .route(
            "/appointments/:id/assign-room",
            post(appointments::assign_appointment_room),
        )
        .route(
            "/appointments/:id/cancel",
            post(appointments::cancel_appointment),
        )
        .route(
            "/appointments/:id/check-in",
            post(appointments::check_in_appointment),
        )
        .route(
            "/appointments/:id/checkout-room",
            post(appointments::checkout_appointment_room),
        )
        .route(
            "/appointments/:id/no-show",
            post(appointments::mark_appointment_no_show),
        )
        .route(
            "/appointments/:id/reschedule",
            post(appointments::reschedule_appointment),
        )
        .route(
            "/appointments/assisted-book",
            post(appointments::assisted_book_appointment),
        )
        .route(
            "/appointments/checkout",
            post(appointments::checkout_appointment),
        )
        .route(
            "/appointments/follow-up",
            post(appointments::create_follow_up_appointment),
        )
        .route(
            "/discovery/branches",
            get(discovery::list_discovery_branches),
        )
        .route(
            "/discovery/departments",
            get(discovery::list_discovery_departments),
        )
        .route(
            "/discovery/doctors",
            get(discovery::search_discovery_doctors),
        )
        .route(
            "/discovery/doctors/:doctorId",
            get(discovery::get_discovery_doctor_profile),
        )
        .route(
            "/discovery/doctors/:doctorId/reviews",
            get(discovery::list_doctor_reviews),
        )
        .route(
            "/discovery/doctors/:doctorId/slots",
            get(discovery::get_doctor_available_slots),
        )
        .route(
            "/doctors/:doctorId/schedule-templates",
            get(schedules_rooms::list_doctor_schedule_templates_for_staff)
                .post(schedules_rooms::create_schedule_template),
        )
        .route(
            "/doctors/:doctorId/schedule-templates/:id",
            patch(schedules_rooms::update_schedule_template)
                .delete(schedules_rooms::delete_schedule_template),
        )
        .route(
            "/doctors/me/schedule-overrides",
            get(schedules_rooms::list_schedule_overrides)
                .post(schedules_rooms::create_schedule_override),
        )
        .route(
            "/doctors/me/schedule-overrides/:id",
            delete(schedules_rooms::delete_schedule_override),
        )
        .route("/rooms", get(schedules_rooms::list_rooms))
        .route(
            "/rooms/:roomId/status",
            patch(schedules_rooms::update_room_status),
        )
        .route("/rooms/board", get(schedules_rooms::get_room_board))
        .route(
            "/scheduling/calendar",
            get(schedules_rooms::get_master_calendar),
        )
        .route(
            "/waitlist",
            get(waitlist::list_waitlist_entries).post(waitlist::join_waitlist),
        )
        .route("/waitlist/:id/book", post(waitlist::book_waitlist_offer))
        .route(
            "/waitlist/:id/cancel",
            post(waitlist::cancel_waitlist_entry),
        )
        .route(
            "/waitlist/:id/offer-slot",
            post(waitlist::offer_waitlist_slot),
        )
}
