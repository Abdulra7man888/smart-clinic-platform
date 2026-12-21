//! Explicit Finite State Machines (Appointments, Waitlist, Rooms) and Cancellation Policy Strategy.
//! Mirrors PostgreSQL triggers in `0009_triggers_and_invariants.sql` so invalid transitions fail
//! deterministically in the domain layer before hitting the database.

use crate::scheduling::models::CancellationPolicyPreview;
use crate::shared::error::DomainError;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VisitType {
    Video,
    AudioOnly,
    InPerson,
}

impl VisitType {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Video => "Video",
            Self::AudioOnly => "AudioOnly",
            Self::InPerson => "InPerson",
        }
    }
}

impl FromStr for VisitType {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Video" => Ok(Self::Video),
            "AudioOnly" => Ok(Self::AudioOnly),
            "InPerson" => Ok(Self::InPerson),
            _ => Err(DomainError::validation_field(
                "visit_type",
                "INVALID_VISIT_TYPE",
                "visit_type must be Video, AudioOnly, or InPerson",
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RoomStatus {
    Available,
    Occupied,
    Cleaning,
    Maintenance,
}

impl RoomStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Available => "Available",
            Self::Occupied => "Occupied",
            Self::Cleaning => "Cleaning",
            Self::Maintenance => "Maintenance",
        }
    }
}

impl FromStr for RoomStatus {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Available" => Ok(Self::Available),
            "Occupied" => Ok(Self::Occupied),
            "Cleaning" => Ok(Self::Cleaning),
            "Maintenance" => Ok(Self::Maintenance),
            _ => Err(DomainError::validation_field(
                "operational_status",
                "INVALID_ROOM_STATUS",
                "operational_status must be Available, Occupied, Cleaning, or Maintenance",
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BookingChannel {
    PatientPortal,
    ReceptionistPhone,
    WalkIn,
    DoctorFollowUp,
    WaitlistAutoFill,
}

impl BookingChannel {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::PatientPortal => "PatientPortal",
            Self::ReceptionistPhone => "ReceptionistPhone",
            Self::WalkIn => "WalkIn",
            Self::DoctorFollowUp => "DoctorFollowUp",
            Self::WaitlistAutoFill => "WaitlistAutoFill",
        }
    }
}

impl FromStr for BookingChannel {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "PatientPortal" => Ok(Self::PatientPortal),
            "ReceptionistPhone" => Ok(Self::ReceptionistPhone),
            "WalkIn" => Ok(Self::WalkIn),
            "DoctorFollowUp" => Ok(Self::DoctorFollowUp),
            "WaitlistAutoFill" => Ok(Self::WaitlistAutoFill),
            _ => Err(DomainError::validation_field(
                "booking_channel",
                "INVALID_BOOKING_CHANNEL",
                "Unsupported booking_channel",
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WaitlistStatus {
    Active,
    Notified,
    Booked,
    Expired,
    Cancelled,
}

impl WaitlistStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Notified => "Notified",
            Self::Booked => "Booked",
            Self::Expired => "Expired",
            Self::Cancelled => "Cancelled",
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        if self == next {
            return true;
        }
        matches!(
            (self, next),
            (
                Self::Active,
                Self::Notified | Self::Cancelled | Self::Expired
            ) | (
                Self::Notified,
                Self::Booked | Self::Expired | Self::Cancelled | Self::Active
            )
        )
    }

    pub fn transition_to(self, next: Self) -> Result<Self, DomainError> {
        if self.can_transition_to(next) {
            return Ok(next);
        }
        Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Cannot transition waitlist entry from {} to {}",
                self.as_pg_str(),
                next.as_pg_str()
            ),
            internal_detail: format!("waitlist fsm: {} -> {}", self.as_pg_str(), next.as_pg_str()),
        })
    }
}

impl FromStr for WaitlistStatus {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Active" => Ok(Self::Active),
            "Notified" => Ok(Self::Notified),
            "Booked" => Ok(Self::Booked),
            "Expired" => Ok(Self::Expired),
            "Cancelled" => Ok(Self::Cancelled),
            _ => Err(DomainError::validation_field(
                "status",
                "INVALID_WAITLIST_STATUS",
                "status must be Active, Notified, Booked, Expired, or Cancelled",
            )),
        }
    }
}

/// Canonical Appointment FSM mirrored 1:1 with `enforce_appointment_state_machine()` in migration `0009`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AppointmentStatus {
    PendingPayment,
    Scheduled,
    CheckedIn,
    InProgress,
    Completed,
    Cancelled,
    NoShow,
}

impl AppointmentStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::PendingPayment => "PendingPayment",
            Self::Scheduled => "Scheduled",
            Self::CheckedIn => "CheckedIn",
            Self::InProgress => "InProgress",
            Self::Completed => "Completed",
            Self::Cancelled => "Cancelled",
            Self::NoShow => "NoShow",
        }
    }

    /// Active statuses guarded by PostgreSQL GiST exclusion constraints (`NFR-3.1`).
    pub fn occupies_slot(self) -> bool {
        matches!(
            self,
            Self::PendingPayment | Self::Scheduled | Self::CheckedIn | Self::InProgress
        )
    }

    /// Returns true if transitioning from `self` to `next` is permitted by the lifecycle FSM.
    pub fn can_transition_to(self, next: Self) -> bool {
        if self == next {
            return true;
        }
        matches!(
            (self, next),
            (Self::PendingPayment, Self::Scheduled | Self::Cancelled)
                | (
                    Self::Scheduled,
                    Self::CheckedIn | Self::Cancelled | Self::NoShow
                )
                | (
                    Self::CheckedIn,
                    Self::InProgress | Self::Cancelled | Self::NoShow
                )
                | (Self::InProgress, Self::Completed | Self::Cancelled)
        )
    }

    pub fn transition_to(self, next: Self) -> Result<Self, DomainError> {
        if self.can_transition_to(next) {
            return Ok(next);
        }
        Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Illegal appointment status transition: {} -> {}",
                self.as_pg_str(),
                next.as_pg_str()
            ),
            internal_detail: format!(
                "appointment fsm rejected {} -> {}",
                self.as_pg_str(),
                next.as_pg_str()
            ),
        })
    }

    pub fn can_reschedule(self) -> bool {
        matches!(self, Self::PendingPayment | Self::Scheduled)
    }
}

impl FromStr for AppointmentStatus {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "PendingPayment" => Ok(Self::PendingPayment),
            "Scheduled" => Ok(Self::Scheduled),
            "CheckedIn" => Ok(Self::CheckedIn),
            "InProgress" => Ok(Self::InProgress),
            "Completed" => Ok(Self::Completed),
            "Cancelled" => Ok(Self::Cancelled),
            "NoShow" => Ok(Self::NoShow),
            _ => Err(DomainError::validation_field(
                "status",
                "INVALID_APPOINTMENT_STATUS",
                "Unsupported appointment status",
            )),
        }
    }
}

/// Strategy encapsulating per-clinic cancellation free-window, late fee, and no-show grace rules.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CancellationPolicy {
    pub free_window_hours: i16,
    pub late_cancel_fee_percent: f64,
    pub no_show_grace_minutes: i16,
}

impl CancellationPolicy {
    pub fn new(
        free_window_hours: i16,
        late_cancel_fee_percent: f64,
        no_show_grace_minutes: i16,
    ) -> Self {
        Self {
            free_window_hours: free_window_hours.max(0),
            late_cancel_fee_percent: late_cancel_fee_percent.clamp(0.0, 100.0),
            no_show_grace_minutes: no_show_grace_minutes.max(0),
        }
    }

    /// Evaluates whether a cancellation at `now` is within the free cancellation window and computes
    /// the exact late fee and refund amounts against `paid_amount` (rounded to 2 decimal places).
    pub fn evaluate_cancellation(
        &self,
        scheduled_start_at: DateTime<Utc>,
        now: DateTime<Utc>,
        paid_amount: f64,
        currency: impl Into<String>,
    ) -> CancellationPolicyPreview {
        let free_cancel_deadline_at =
            scheduled_start_at - Duration::hours(i64::from(self.free_window_hours));
        let is_free_cancellation = now <= free_cancel_deadline_at;
        let basis = paid_amount.max(0.0);

        let estimated_late_fee = if is_free_cancellation || basis == 0.0 {
            0.0
        } else {
            round2(basis * (self.late_cancel_fee_percent / 100.0))
        };
        let estimated_refund = round2((basis - estimated_late_fee).max(0.0));

        CancellationPolicyPreview {
            is_free_cancellation,
            free_cancel_deadline_at,
            late_cancel_fee_percent: self.late_cancel_fee_percent,
            estimated_late_fee,
            estimated_refund,
            currency: currency.into(),
        }
    }

    /// Returns the timestamp after which an unarrived appointment crosses the clinic's no-show grace period.
    pub fn no_show_eligible_at(&self, scheduled_start_at: DateTime<Utc>) -> DateTime<Utc> {
        scheduled_start_at + Duration::minutes(i64::from(self.no_show_grace_minutes))
    }

    pub fn is_past_no_show_grace(
        &self,
        scheduled_start_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> bool {
        now >= self.no_show_eligible_at(scheduled_start_at)
    }
}

pub fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn appointment_fsm_allows_canonical_transitions_and_blocks_illegal_ones() {
        use AppointmentStatus::*;

        assert!(PendingPayment.transition_to(Scheduled).is_ok());
        assert!(PendingPayment.transition_to(Cancelled).is_ok());
        assert!(PendingPayment.transition_to(CheckedIn).is_err());
        assert!(PendingPayment.transition_to(Completed).is_err());

        assert!(Scheduled.transition_to(CheckedIn).is_ok());
        assert!(Scheduled.transition_to(Cancelled).is_ok());
        assert!(Scheduled.transition_to(NoShow).is_ok());
        assert!(Scheduled.transition_to(InProgress).is_err());
        assert!(Scheduled.transition_to(Completed).is_err());

        assert!(CheckedIn.transition_to(InProgress).is_ok());
        assert!(CheckedIn.transition_to(Cancelled).is_ok());
        assert!(CheckedIn.transition_to(NoShow).is_ok());
        assert!(CheckedIn.transition_to(Completed).is_err());

        assert!(InProgress.transition_to(Completed).is_ok());
        assert!(InProgress.transition_to(Cancelled).is_ok());
        assert!(InProgress.transition_to(NoShow).is_err());

        // Terminal states reject all outbound transitions
        for terminal in [Completed, Cancelled, NoShow] {
            for target in [
                PendingPayment,
                Scheduled,
                CheckedIn,
                InProgress,
                Completed,
                Cancelled,
                NoShow,
            ] {
                if terminal == target {
                    assert!(terminal.transition_to(target).is_ok());
                } else {
                    assert!(terminal.transition_to(target).is_err());
                }
            }
        }
    }

    #[test]
    fn cancellation_policy_computes_free_and_late_windows_accurately() {
        let policy = CancellationPolicy::new(24, 25.0, 15);
        let start = Utc.with_ymd_and_hms(2026, 6, 10, 14, 0, 0).unwrap();

        // Exactly at the 24h boundary -> free cancellation
        let at_boundary = Utc.with_ymd_and_hms(2026, 6, 9, 14, 0, 0).unwrap();
        let preview_free = policy.evaluate_cancellation(start, at_boundary, 200.0, "SAR");
        assert!(preview_free.is_free_cancellation);
        assert_eq!(preview_free.estimated_late_fee, 0.0);
        assert_eq!(preview_free.estimated_refund, 200.0);

        // 1 second inside the late window -> 25% fee
        let inside_late = at_boundary + Duration::seconds(1);
        let preview_late = policy.evaluate_cancellation(start, inside_late, 200.0, "SAR");
        assert!(!preview_late.is_free_cancellation);
        assert_eq!(preview_late.estimated_late_fee, 50.0);
        assert_eq!(preview_late.estimated_refund, 150.0);

        // Unpaid booking (PendingPayment) -> 0 fee, 0 refund even inside late window
        let unpaid_late = policy.evaluate_cancellation(start, inside_late, 0.0, "SAR");
        assert!(!unpaid_late.is_free_cancellation);
        assert_eq!(unpaid_late.estimated_late_fee, 0.0);
        assert_eq!(unpaid_late.estimated_refund, 0.0);
    }

    #[test]
    fn no_show_grace_window_enforces_exact_minutes() {
        let policy = CancellationPolicy::new(24, 25.0, 15);
        let start = Utc.with_ymd_and_hms(2026, 6, 10, 14, 0, 0).unwrap();

        assert!(!policy.is_past_no_show_grace(start, start + Duration::minutes(14)));
        assert!(policy.is_past_no_show_grace(start, start + Duration::minutes(15)));
        assert!(policy.is_past_no_show_grace(start, start + Duration::minutes(30)));
    }
}
