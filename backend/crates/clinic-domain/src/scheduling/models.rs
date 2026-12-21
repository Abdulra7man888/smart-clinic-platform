//! Appointments, Room Board, Master Calendar, and Waitlist DTOs aligned 1:1 with `api/openapi.yaml`.

pub use crate::scheduling::checkout_models::*;
pub use crate::scheduling::discovery_models::*;

use crate::identity_tenancy::org_models::RoomView;
use crate::scheduling::fsm::{
    AppointmentStatus, BookingChannel, RoomStatus, VisitType, WaitlistStatus,
};
use crate::shared::error::DomainError;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CancellationPolicyPreview {
    pub is_free_cancellation: bool,
    pub free_cancel_deadline_at: DateTime<Utc>,
    pub late_cancel_fee_percent: f64,
    pub estimated_late_fee: f64,
    pub estimated_refund: f64,
    pub currency: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppointmentView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    pub department_id: Option<Uuid>,
    pub patient_id: Uuid,
    pub doctor_id: Uuid,
    pub room_id: Option<Uuid>,
    pub parent_appointment_id: Option<Uuid>,
    pub appointment_number: String,
    pub visit_type: VisitType,
    pub status: AppointmentStatus,
    pub scheduled_start_at: DateTime<Utc>,
    pub scheduled_end_at: DateTime<Utc>,
    pub buffer_end_at: DateTime<Utc>,
    pub payment_hold_expires_at: Option<DateTime<Utc>>,
    pub checked_in_at: Option<DateTime<Utc>>,
    pub checked_out_room_at: Option<DateTime<Utc>>,
    pub admitted_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub cancelled_at: Option<DateTime<Utc>>,
    pub cancellation_reason: Option<String>,
    pub is_late_cancellation: bool,
    pub no_show_marked_at: Option<DateTime<Utc>>,
    pub booking_channel: BookingChannel,
    pub patient_notes: Option<String>,
    pub cancellation_policy_preview: Option<CancellationPolicyPreview>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AppointmentCheckoutRequest {
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    pub department_id: Option<Uuid>,
    pub doctor_id: Uuid,
    pub visit_type: VisitType,
    pub scheduled_start_at: DateTime<Utc>,
    pub room_id: Option<Uuid>,
    pub parent_appointment_id: Option<Uuid>,
    pub insurance_policy_id: Option<Uuid>,
    pub patient_subscription_id: Option<Uuid>,
    pub promo_code: Option<String>,
    pub patient_notes: Option<String>,
}

impl AppointmentCheckoutRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.visit_type != VisitType::InPerson && self.room_id.is_some() {
            return Err(DomainError::validation_field(
                "room_id",
                "VIRTUAL_NO_ROOM",
                "Physical room_id is only allowed for InPerson appointments",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssistedBookingRequest {
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    pub department_id: Option<Uuid>,
    pub doctor_id: Uuid,
    pub visit_type: VisitType,
    pub scheduled_start_at: DateTime<Utc>,
    pub room_id: Option<Uuid>,
    pub parent_appointment_id: Option<Uuid>,
    pub insurance_policy_id: Option<Uuid>,
    pub patient_subscription_id: Option<Uuid>,
    pub promo_code: Option<String>,
    pub patient_notes: Option<String>,
    pub patient_id: Uuid,
    pub booking_channel: BookingChannel,
}

impl AssistedBookingRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if !matches!(
            self.booking_channel,
            BookingChannel::ReceptionistPhone | BookingChannel::WalkIn
        ) {
            return Err(DomainError::validation_field(
                "booking_channel",
                "INVALID_BOOKING_CHANNEL",
                "Assisted bookings must use ReceptionistPhone or WalkIn channel",
            ));
        }
        if self.visit_type != VisitType::InPerson && self.room_id.is_some() {
            return Err(DomainError::validation_field(
                "room_id",
                "VIRTUAL_NO_ROOM",
                "Physical room_id is only allowed for InPerson appointments",
            ));
        }
        Ok(())
    }

    pub fn as_checkout_request(&self) -> AppointmentCheckoutRequest {
        AppointmentCheckoutRequest {
            clinic_id: self.clinic_id,
            branch_id: self.branch_id,
            department_id: self.department_id,
            doctor_id: self.doctor_id,
            visit_type: self.visit_type,
            scheduled_start_at: self.scheduled_start_at,
            room_id: self.room_id,
            parent_appointment_id: self.parent_appointment_id,
            insurance_policy_id: self.insurance_policy_id,
            patient_subscription_id: self.patient_subscription_id,
            promo_code: self.promo_code.clone(),
            patient_notes: self.patient_notes.clone(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct FollowUpBookingRequest {
    pub parent_appointment_id: Uuid,
    pub branch_id: Uuid,
    pub visit_type: VisitType,
    pub scheduled_start_at: DateTime<Utc>,
    pub room_id: Option<Uuid>,
}

impl FollowUpBookingRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.visit_type != VisitType::InPerson && self.room_id.is_some() {
            return Err(DomainError::validation_field(
                "room_id",
                "VIRTUAL_NO_ROOM",
                "Physical room_id is only allowed for InPerson follow-up appointments",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppointmentCheckoutResponse {
    pub appointment: AppointmentView,
    pub invoice: InvoiceView,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RescheduleAppointmentRequest {
    pub new_scheduled_start_at: DateTime<Utc>,
    pub new_room_id: Option<Uuid>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CancelAppointmentRequest {
    pub cancellation_reason: String,
}

impl CancelAppointmentRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.cancellation_reason.trim().len() < 3 {
            return Err(DomainError::validation_field(
                "cancellation_reason",
                "REASON_TOO_SHORT",
                "Cancellation reason must be at least 3 characters",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppointmentCancellationResult {
    pub appointment: AppointmentView,
    pub is_late_cancellation: bool,
    pub late_fee_amount: f64,
    pub refund_amount: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CheckInRequest {
    #[serde(default = "default_true")]
    pub device_check_passed: bool,
    #[serde(default)]
    pub device_check_details: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaitingRoomEntryView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    pub appointment_id: Uuid,
    pub patient_id: Uuid,
    pub doctor_id: Uuid,
    pub status: String,
    pub queue_position: Option<i32>,
    pub estimated_wait_minutes: Option<i16>,
    pub device_check_passed: bool,
    pub device_check_details: Value,
    pub triage_ready_at: Option<DateTime<Utc>>,
    pub joined_at: DateTime<Utc>,
    pub admitted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct MarkNoShowRequest {
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssignRoomRequest {
    pub room_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomBoardCardView {
    pub room: RoomView,
    pub current_appointment: Option<AppointmentView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomBoardResponse {
    pub rooms: Vec<RoomBoardCardView>,
    pub checked_in_appointments: Vec<AppointmentView>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateRoomStatusRequest {
    pub operational_status: RoomStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MasterCalendarResponse {
    pub appointments: Vec<AppointmentView>,
    pub rooms: Vec<RoomView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaitlistEntryView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    pub patient_id: Uuid,
    pub doctor_id: Uuid,
    pub preferred_visit_type: VisitType,
    pub preferred_date_from: NaiveDate,
    pub preferred_date_to: NaiveDate,
    pub preferred_time_window: String,
    pub status: WaitlistStatus,
    pub priority: i16,
    pub notified_at: Option<DateTime<Utc>>,
    pub offer_expires_at: Option<DateTime<Utc>>,
    pub offered_slot_start_at: Option<DateTime<Utc>>,
    pub booked_appointment_id: Option<Uuid>,
    #[serde(skip_serializing)]
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateWaitlistRequest {
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    pub doctor_id: Uuid,
    pub preferred_visit_type: VisitType,
    pub preferred_date_from: NaiveDate,
    pub preferred_date_to: NaiveDate,
    #[serde(default = "default_time_window")]
    pub preferred_time_window: String,
}

fn default_time_window() -> String {
    "Any".to_string()
}

impl CreateWaitlistRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.preferred_date_to < self.preferred_date_from {
            return Err(DomainError::validation_field(
                "preferred_date_to",
                "INVALID_DATE_RANGE",
                "preferred_date_to must be on or after preferred_date_from",
            ));
        }
        if !matches!(
            self.preferred_time_window.as_str(),
            "Morning" | "Afternoon" | "Evening" | "Any"
        ) {
            return Err(DomainError::validation_field(
                "preferred_time_window",
                "INVALID_TIME_WINDOW",
                "preferred_time_window must be Morning, Afternoon, Evening, or Any",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct OfferWaitlistSlotRequest {
    pub offered_slot_start_at: DateTime<Utc>,
    #[serde(default = "default_offer_ttl")]
    pub offer_ttl_minutes: i64,
}

fn default_offer_ttl() -> i64 {
    30
}

impl OfferWaitlistSlotRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if !(10..=120).contains(&self.offer_ttl_minutes) {
            return Err(DomainError::validation_field(
                "offer_ttl_minutes",
                "OUT_OF_RANGE",
                "offer_ttl_minutes must be between 10 and 120",
            ));
        }
        Ok(())
    }
}
