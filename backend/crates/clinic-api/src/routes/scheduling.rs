//! Route skeleton for `scheduling` — generated 1:1 from `api/openapi.yaml`.
//! Every OpenAPI operation is pre-registered so no endpoint is missed across Milestones 1–4.

use crate::{error::ApiError, state::AppState};
use axum::{
    routing::{delete, get, patch, post},
    Router,
};
use clinic_domain::shared::error::DomainError;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/appointments", get(list_appointments))
        .route("/appointments/:id", get(get_appointment))
        .route("/appointments/:id/admit", post(admit_appointment))
        .route(
            "/appointments/:id/assign-room",
            post(assign_appointment_room),
        )
        .route("/appointments/:id/cancel", post(cancel_appointment))
        .route("/appointments/:id/check-in", post(check_in_appointment))
        .route(
            "/appointments/:id/checkout-room",
            post(checkout_appointment_room),
        )
        .route("/appointments/:id/no-show", post(mark_appointment_no_show))
        .route("/appointments/:id/reschedule", post(reschedule_appointment))
        .route(
            "/appointments/assisted-book",
            post(assisted_book_appointment),
        )
        .route("/appointments/checkout", post(checkout_appointment))
        .route(
            "/appointments/follow-up",
            post(create_follow_up_appointment),
        )
        .route("/discovery/branches", get(list_discovery_branches))
        .route("/discovery/departments", get(list_discovery_departments))
        .route("/discovery/doctors", get(search_discovery_doctors))
        .route(
            "/discovery/doctors/:doctorId",
            get(get_discovery_doctor_profile),
        )
        .route(
            "/discovery/doctors/:doctorId/reviews",
            get(list_doctor_reviews),
        )
        .route(
            "/discovery/doctors/:doctorId/slots",
            get(get_doctor_available_slots),
        )
        .route(
            "/doctors/:doctorId/schedule-templates",
            get(list_doctor_schedule_templates_for_staff).post(create_schedule_template),
        )
        .route(
            "/doctors/:doctorId/schedule-templates/:id",
            patch(update_schedule_template).delete(delete_schedule_template),
        )
        .route(
            "/doctors/me/schedule-overrides",
            get(list_schedule_overrides).post(create_schedule_override),
        )
        .route(
            "/doctors/me/schedule-overrides/:id",
            delete(delete_schedule_override),
        )
        .route("/rooms", get(list_rooms))
        .route("/rooms/:roomId/status", patch(update_room_status))
        .route("/rooms/board", get(get_room_board))
        .route("/scheduling/calendar", get(get_master_calendar))
        .route("/waitlist", get(list_waitlist_entries).post(join_waitlist))
        .route("/waitlist/:id/book", post(book_waitlist_offer))
        .route("/waitlist/:id/cancel", post(cancel_waitlist_entry))
        .route("/waitlist/:id/offer-slot", post(offer_waitlist_slot))
}

/// GET /appointments [Milestone 1] — List appointments for Patient/Dependent, Doctor, or Clinic Staff (SCR-010, SCR-014, SCR-028)
async fn list_appointments() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /appointments",
    }))
}
/// GET /appointments/{id} [Milestone 1] — Get appointment details with clinic cancellation/no-show policy rules (SCR-014)
async fn get_appointment() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /appointments/{id}",
    }))
}
/// POST /appointments/{id}/admit [Milestone 1] — Doctor admits CheckedIn patient -> InProgress, spawns Encounter + VideoSession + LiveKit token (SCR-030)
async fn admit_appointment() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /appointments/{id}/admit",
    }))
}
/// POST /appointments/{id}/assign-room [Milestone 1] — Assign or reassign physical room for InPerson appointment (GiST room lock enforced) (SCR-046)
async fn assign_appointment_room() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /appointments/{id}/assign-room",
    }))
}
/// POST /appointments/{id}/cancel [Milestone 1] — Cancel appointment applying free-window vs late-cancel fee policy and triggering waitlist backfill (SCR-014)
async fn cancel_appointment() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /appointments/{id}/cancel",
    }))
}
/// POST /appointments/{id}/check-in [Milestone 1] — Transition Scheduled -> CheckedIn and create WaitingRoomEntry (SCR-015, SCR-046)
async fn check_in_appointment() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /appointments/{id}/check-in",
    }))
}
/// POST /appointments/{id}/checkout-room [Milestone 1] — Receptionist administrative room check-out freeing physical room immediately (clinical completion remains Doctor's) (SCR-046)
async fn checkout_appointment_room() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /appointments/{id}/checkout-room",
    }))
}
/// POST /appointments/{id}/no-show [Milestone 1] — Mark Scheduled/CheckedIn appointment as NoShow and apply clinic no-show policy (SCR-030, SCR-046)
async fn mark_appointment_no_show() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /appointments/{id}/no-show",
    }))
}
/// POST /appointments/{id}/reschedule [Milestone 1] — Atomically move appointment to a new GiST-verified slot (SCR-014, SCR-044)
async fn reschedule_appointment() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /appointments/{id}/reschedule",
    }))
}
/// POST /appointments/assisted-book [Milestone 1] — Receptionist phone/walk-in booking with GiST protection and optional payment link (SCR-045)
async fn assisted_book_appointment() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /appointments/assisted-book",
    }))
}
/// POST /appointments/checkout [Milestone 1] — Atomically lock slot via GiST exclusion (PendingPayment) & create idempotent Draft/Issued Invoice (SCR-013)
async fn checkout_appointment() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /appointments/checkout",
    }))
}
/// POST /appointments/follow-up [Milestone 1] — Doctor direct follow-up appointment linked via parent_appointment_id (SCR-036)
async fn create_follow_up_appointment() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /appointments/follow-up",
    }))
}
/// GET /discovery/branches [Milestone 1] — Cross-clinic active branches for Doctor Discovery (SCR-011)
async fn list_discovery_branches() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /discovery/branches",
    }))
}
/// GET /discovery/departments [Milestone 1] — Cross-clinic active specialties/departments (SCR-011)
async fn list_discovery_departments() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /discovery/departments",
    }))
}
/// GET /discovery/doctors [Milestone 1] — Search verified, unexpired doctors by specialty, branch, language, visit type, and fee (SCR-011)
async fn search_discovery_doctors() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /discovery/doctors",
    }))
}
/// GET /discovery/doctors/{doctorId} [Milestone 1] — Public doctor profile with bio, branches, specialties, and pricing (SCR-012)
async fn get_discovery_doctor_profile() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /discovery/doctors/{doctorId}",
    }))
}
/// GET /discovery/doctors/{doctorId}/reviews [Milestone 1] — Published patient reviews for a doctor (SCR-012)
async fn list_doctor_reviews() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /discovery/doctors/{doctorId}/reviews",
    }))
}
/// GET /discovery/doctors/{doctorId}/slots [Milestone 1] — Compute bookable UTC slots from ScheduleTemplates, ScheduleOverrides, buffers, and active Appointments (SCR-012, SCR-045)
async fn get_doctor_available_slots() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /discovery/doctors/{doctorId}/slots",
    }))
}
/// GET /doctors/{doctorId}/schedule-templates [Milestone 1] — List doctor's recurring weekly availability templates (`doctorId` accepts UUID or `me`) (SCR-029, SCR-044)
async fn list_doctor_schedule_templates_for_staff() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /doctors/{doctorId}/schedule-templates",
    }))
}
/// POST /doctors/{doctorId}/schedule-templates [Milestone 1] — Create recurring weekly availability template with slot duration & buffer (SCR-029)
async fn create_schedule_template() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /doctors/{doctorId}/schedule-templates",
    }))
}
/// PATCH /doctors/{doctorId}/schedule-templates/{id} [Milestone 1] — Update recurring availability template (SCR-029)
async fn update_schedule_template() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "PATCH /doctors/{doctorId}/schedule-templates/{id}",
    }))
}
/// DELETE /doctors/{doctorId}/schedule-templates/{id} [Milestone 1] — Soft-delete schedule template (SCR-029)
async fn delete_schedule_template() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "DELETE /doctors/{doctorId}/schedule-templates/{id}",
    }))
}
/// GET /doctors/me/schedule-overrides [Milestone 1] — List date-specific leave/holiday blocks and extra shifts (SCR-029)
async fn list_schedule_overrides() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /doctors/me/schedule-overrides",
    }))
}
/// POST /doctors/me/schedule-overrides [Milestone 1] — Add a date-specific schedule exception (SCR-029)
async fn create_schedule_override() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /doctors/me/schedule-overrides",
    }))
}
/// DELETE /doctors/me/schedule-overrides/{id} [Milestone 1] — Remove a date-specific schedule override (SCR-029)
async fn delete_schedule_override() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "DELETE /doctors/me/schedule-overrides/{id}",
    }))
}
/// GET /rooms [Milestone 1] — List active physical rooms for a branch (SCR-044, SCR-046)
async fn list_rooms() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /rooms",
    }))
}
/// PATCH /rooms/{roomId}/status [Milestone 1] — Update physical room operational status (Available/Occupied/Cleaning/Maintenance) (SCR-046)
async fn update_room_status() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "PATCH /rooms/{roomId}/status",
    }))
}
/// GET /rooms/board [Milestone 1] — Live in-clinic check-in and room assignment board (SCR-046)
async fn get_room_board() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /rooms/board",
    }))
}
/// GET /scheduling/calendar [Milestone 1] — Multi-doctor & physical room Day/Week master calendar (SCR-044)
async fn get_master_calendar() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /scheduling/calendar",
    }))
}
/// GET /waitlist [Milestone 1] — List waitlist queue for Patient or Receptionist (SCR-047)
async fn list_waitlist_entries() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "GET /waitlist",
    }))
}
/// POST /waitlist [Milestone 1] — Enroll Patient in doctor's waitlist (SCR-012 Join Waitlist Sheet, SCR-047)
async fn join_waitlist() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /waitlist",
    }))
}
/// POST /waitlist/{id}/book [Milestone 1] — Convert notified waitlist offer into an atomic Appointment (SCR-047)
async fn book_waitlist_offer() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /waitlist/{id}/book",
    }))
}
/// POST /waitlist/{id}/cancel [Milestone 1] — Cancel a waitlist entry (SCR-047)
async fn cancel_waitlist_entry() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /waitlist/{id}/cancel",
    }))
}
/// POST /waitlist/{id}/offer-slot [Milestone 1] — Receptionist manually offers an open slot to a waitlisted patient (SCR-047)
async fn offer_waitlist_slot() -> Result<(), ApiError> {
    Err(ApiError::from(DomainError::NotImplemented {
        milestone: 1,
        endpoint: "POST /waitlist/{id}/offer-slot",
    }))
}
