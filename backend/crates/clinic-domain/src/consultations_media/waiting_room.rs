//! Virtual Waiting Room FSM, Deterministic Queue Ranking & Admission Domain Models
//! (`SCR-016`, `SCR-030`, `SCR-041`, `SCR-042`).

use crate::ehr_clinical::triage::{TriageIntakeView, TriageSeverity};
use crate::identity_tenancy::patient_models::PatientSummaryView;
use crate::scheduling::{
    fsm::VisitType,
    models::{AppointmentView, WaitingRoomEntryView},
};
use crate::shared::error::DomainError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::str::FromStr;
use uuid::Uuid;

/// Default estimated consultation duration per queued patient ahead in minutes.
pub const DEFAULT_MINUTES_PER_QUEUED_PATIENT: i16 = 10;

/// Canonical WaitingRoomStatus FSM aligned 1:1 with PostgreSQL `waiting_room_status` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WaitingRoomStatus {
    Waiting,
    TriageInProgress,
    DeviceIssue,
    ReadyForDoctor,
    Admitted,
    LeftQueue,
    NoShow,
}

impl WaitingRoomStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Waiting => "Waiting",
            Self::TriageInProgress => "TriageInProgress",
            Self::DeviceIssue => "DeviceIssue",
            Self::ReadyForDoctor => "ReadyForDoctor",
            Self::Admitted => "Admitted",
            Self::LeftQueue => "LeftQueue",
            Self::NoShow => "NoShow",
        }
    }

    pub fn is_active(self) -> bool {
        matches!(
            self,
            Self::Waiting | Self::TriageInProgress | Self::DeviceIssue | Self::ReadyForDoctor
        )
    }

    pub fn is_terminal(self) -> bool {
        !self.is_active()
    }

    /// Returns true if transitioning from `self` to `next` is valid under the Waiting Room FSM.
    pub fn can_transition_to(self, next: Self) -> bool {
        if self == next {
            return true;
        }
        // Active entries can move across nurse readiness columns or terminate (Admitted/LeftQueue/NoShow).
        // Terminal entries (`Admitted`, `LeftQueue`, `NoShow`) cannot transition to another state.
        self.is_active()
    }

    pub fn transition_to(self, next: Self) -> Result<Self, DomainError> {
        if self.can_transition_to(next) {
            return Ok(next);
        }
        Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Cannot transition waiting room entry from {} to {}",
                self.as_pg_str(),
                next.as_pg_str()
            ),
            internal_detail: format!(
                "waiting_room fsm rejected {} -> {}",
                self.as_pg_str(),
                next.as_pg_str()
            ),
        })
    }

    /// Nurse Kanban column status updates via `PATCH /waiting-room/{entryId}/status`
    /// only allow the 4 active readiness columns; terminal transitions (`Admitted`, `LeftQueue`, `NoShow`)
    /// must go through their atomic appointment endpoints to keep Appointment + WaitingRoomEntry in sync.
    pub fn allowed_via_nurse_patch(self) -> bool {
        self.is_active()
    }
}

impl FromStr for WaitingRoomStatus {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Waiting" => Ok(Self::Waiting),
            "TriageInProgress" => Ok(Self::TriageInProgress),
            "DeviceIssue" => Ok(Self::DeviceIssue),
            "ReadyForDoctor" => Ok(Self::ReadyForDoctor),
            "Admitted" => Ok(Self::Admitted),
            "LeftQueue" => Ok(Self::LeftQueue),
            "NoShow" => Ok(Self::NoShow),
            _ => Err(DomainError::validation_field(
                "status",
                "INVALID_WAITING_ROOM_STATUS",
                "status must be Waiting, TriageInProgress, DeviceIssue, ReadyForDoctor, Admitted, LeftQueue, or NoShow",
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum WaitingRoomViewKind {
    #[serde(rename = "doctor_queue")]
    DoctorQueue,
    #[serde(rename = "nurse_board")]
    NurseBoard,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateWaitingRoomStatusRequest {
    pub status: WaitingRoomStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaitingRoomQueueItemView {
    pub entry: WaitingRoomEntryView,
    pub patient: PatientSummaryView,
    pub appointment: AppointmentView,
    pub triage: Option<TriageIntakeView>,
}

/// Canonical `encounter_type` enum aligned 1:1 with PostgreSQL `0001_extensions_helpers_and_enums.sql`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EncounterType {
    LiveVideo,
    AudioOnly,
    InPerson,
    AsyncEVisit,
}

impl EncounterType {
    pub fn from_visit_type(vt: VisitType) -> Self {
        match vt {
            VisitType::Video => Self::LiveVideo,
            VisitType::AudioOnly => Self::AudioOnly,
            VisitType::InPerson => Self::InPerson,
        }
    }

    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::LiveVideo => "LiveVideo",
            Self::AudioOnly => "AudioOnly",
            Self::InPerson => "InPerson",
            Self::AsyncEVisit => "AsyncEVisit",
        }
    }
}

impl FromStr for EncounterType {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "LiveVideo" => Ok(Self::LiveVideo),
            "AudioOnly" => Ok(Self::AudioOnly),
            "InPerson" => Ok(Self::InPerson),
            "AsyncEVisit" => Ok(Self::AsyncEVisit),
            other => Err(DomainError::Internal(format!(
                "invalid encounter_type from database: {other}"
            ))),
        }
    }
}

/// Canonical `encounter_status` enum aligned 1:1 with PostgreSQL & OpenAPI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EncounterStatus {
    Open,
    Finalized,
    Cancelled,
}

impl EncounterStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Finalized => "Finalized",
            Self::Cancelled => "Cancelled",
        }
    }
}

impl FromStr for EncounterStatus {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Open" => Ok(Self::Open),
            "Finalized" => Ok(Self::Finalized),
            "Cancelled" => Ok(Self::Cancelled),
            other => Err(DomainError::Internal(format!(
                "invalid encounter_status from database: {other}"
            ))),
        }
    }
}

/// Canonical `video_session_status` enum aligned 1:1 with PostgreSQL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoSessionStatus {
    Initializing,
    Active,
    Reconnecting,
    AudioOnlyFallback,
    Ended,
    AbortedTechFail,
}

impl VideoSessionStatus {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Initializing => "Initializing",
            Self::Active => "Active",
            Self::Reconnecting => "Reconnecting",
            Self::AudioOnlyFallback => "AudioOnlyFallback",
            Self::Ended => "Ended",
            Self::AbortedTechFail => "AbortedTechFail",
        }
    }
}

impl FromStr for VideoSessionStatus {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Initializing" => Ok(Self::Initializing),
            "Active" => Ok(Self::Active),
            "Reconnecting" => Ok(Self::Reconnecting),
            "AudioOnlyFallback" => Ok(Self::AudioOnlyFallback),
            "Ended" => Ok(Self::Ended),
            "AbortedTechFail" => Ok(Self::AbortedTechFail),
            other => Err(DomainError::Internal(format!(
                "invalid video_session_status from database: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncounterDetailView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    pub patient_id: Uuid,
    pub doctor_id: Uuid,
    pub appointment_id: Option<Uuid>,
    pub async_consultation_id: Option<Uuid>,
    pub encounter_number: String,
    pub encounter_type: EncounterType,
    pub status: EncounterStatus,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    pub follow_up_chat_expires_at: Option<DateTime<Utc>>,
    pub follow_up_message_limit: i16,
    pub triage: Option<TriageIntakeView>,
    pub clinical_notes: Vec<Value>,
    pub diagnoses: Vec<Value>,
    pub prescriptions: Vec<Value>,
    pub lab_orders: Vec<Value>,
    pub referrals: Vec<Value>,
    pub care_plan: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoSessionView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub appointment_id: Uuid,
    pub livekit_room_name: String,
    pub status: VideoSessionStatus,
    pub recording_enabled: bool,
    pub patient_recording_consent_id: Option<Uuid>,
    pub doctor_recording_consent_id: Option<Uuid>,
    pub ai_scribe_enabled: bool,
    pub started_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
    pub duration_seconds: Option<i32>,
    pub abort_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveKitJoinCredentialsView {
    pub video_session_id: Uuid,
    pub livekit_url: String,
    pub livekit_room_name: String,
    pub livekit_token: String,
    pub guest_ws_token: Option<String>,
    pub token_expires_at: DateTime<Utc>,
    pub participant_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdmissionResponseView {
    pub appointment: AppointmentView,
    pub encounter: EncounterDetailView,
    pub video_session: Option<VideoSessionView>,
    pub livekit: Option<LiveKitJoinCredentialsView>,
}

fn severity_priority(sev: TriageSeverity) -> u8 {
    match sev {
        TriageSeverity::Critical => 4,
        TriageSeverity::Severe => 3,
        TriageSeverity::Moderate => 2,
        TriageSeverity::Mild => 1,
    }
}

/// Deterministic clinical priority sorting for waiting room feeds (`doctor_queue` vs `nurse_board`).
/// Complexity: O(N log N) time, O(1) auxiliary space (in-place unstable/timsort).
/// Trade-off: Urgent red-flag patients always surface first; within equal clinical urgency,
/// `doctor_queue` prioritizes `ReadyForDoctor` entries, then highest symptom severity, then FIFO `joined_at`.
pub fn rank_waiting_room_queue(items: &mut [WaitingRoomQueueItemView], view: WaitingRoomViewKind) {
    items.sort_by(|a, b| {
        let urg_a = a.triage.as_ref().is_some_and(|t| t.urgent_flag);
        let urg_b = b.triage.as_ref().is_some_and(|t| t.urgent_flag);
        let ready_a = a.entry.status == WaitingRoomStatus::ReadyForDoctor.as_pg_str();
        let ready_b = b.entry.status == WaitingRoomStatus::ReadyForDoctor.as_pg_str();
        let sev_a = a
            .triage
            .as_ref()
            .map(|t| severity_priority(t.symptom_severity))
            .unwrap_or(0);
        let sev_b = b
            .triage
            .as_ref()
            .map(|t| severity_priority(t.symptom_severity))
            .unwrap_or(0);

        match view {
            WaitingRoomViewKind::DoctorQueue => urg_b
                .cmp(&urg_a)
                .then_with(|| ready_b.cmp(&ready_a))
                .then_with(|| sev_b.cmp(&sev_a))
                .then_with(|| a.entry.joined_at.cmp(&b.entry.joined_at))
                .then_with(|| a.entry.id.cmp(&b.entry.id)),
            WaitingRoomViewKind::NurseBoard => urg_b
                .cmp(&urg_a)
                .then_with(|| sev_b.cmp(&sev_a))
                .then_with(|| a.entry.joined_at.cmp(&b.entry.joined_at))
                .then_with(|| a.entry.id.cmp(&b.entry.id)),
        }
    });
}

/// Computes estimated wait time in minutes from 1-based `queue_position`.
/// Complexity: O(1) time, O(1) space.
pub fn estimate_wait_minutes(queue_position: i32) -> i16 {
    let ahead = queue_position.saturating_sub(1);
    (ahead.saturating_mul(i32::from(DEFAULT_MINUTES_PER_QUEUED_PATIENT))).min(i32::from(i16::MAX))
        as i16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ehr_clinical::triage::VitalsSource;
    use crate::scheduling::fsm::{AppointmentStatus, BookingChannel};
    use chrono::{Duration, NaiveDate};
    use serde_json::json;

    #[test]
    fn waiting_room_fsm_allows_active_transitions_and_locks_terminal_states() {
        use WaitingRoomStatus::*;

        assert!(Waiting.transition_to(TriageInProgress).is_ok());
        assert!(TriageInProgress.transition_to(DeviceIssue).is_ok());
        assert!(DeviceIssue.transition_to(ReadyForDoctor).is_ok());
        assert!(ReadyForDoctor.transition_to(Admitted).is_ok());
        assert!(Waiting.transition_to(LeftQueue).is_ok());
        assert!(ReadyForDoctor.transition_to(NoShow).is_ok());

        for terminal in [Admitted, LeftQueue, NoShow] {
            assert!(terminal.is_terminal());
            assert!(terminal.transition_to(terminal).is_ok());
            assert!(terminal.transition_to(Waiting).is_err());
            assert!(terminal.transition_to(ReadyForDoctor).is_err());
        }
        assert!(!Admitted.allowed_via_nurse_patch());
        assert!(!LeftQueue.allowed_via_nurse_patch());
        assert!(!NoShow.allowed_via_nurse_patch());
        assert!(ReadyForDoctor.allowed_via_nurse_patch());
    }

    #[test]
    fn queue_ranking_surfaces_urgent_and_ready_patients_deterministically() {
        let now = Utc::now();
        let make_item = |status: WaitingRoomStatus,
                         urgent: bool,
                         sev: TriageSeverity,
                         joined_offset_mins: i64| {
            let id = Uuid::now_v7();
            WaitingRoomQueueItemView {
                entry: WaitingRoomEntryView {
                    id,
                    clinic_id: Uuid::now_v7(),
                    branch_id: Uuid::now_v7(),
                    appointment_id: id,
                    patient_id: id,
                    doctor_id: Uuid::now_v7(),
                    status: status.as_pg_str().to_string(),
                    queue_position: Some(1),
                    estimated_wait_minutes: Some(0),
                    device_check_passed: true,
                    device_check_details: json!({}),
                    triage_ready_at: None,
                    joined_at: now + Duration::minutes(joined_offset_mins),
                    admitted_at: None,
                },
                patient: PatientSummaryView {
                    id,
                    mrn: "MRN-1".to_string(),
                    first_name: "Test".to_string(),
                    last_name: "Patient".to_string(),
                    full_name_ar: None,
                    date_of_birth: NaiveDate::from_ymd_opt(1990, 1, 1).unwrap(),
                    biological_sex: "Female".to_string(),
                    guardian_patient_id: None,
                    guardian_relationship: "Self".to_string(),
                },
                appointment: AppointmentView {
                    id,
                    clinic_id: Uuid::now_v7(),
                    branch_id: Uuid::now_v7(),
                    department_id: None,
                    patient_id: id,
                    doctor_id: Uuid::now_v7(),
                    room_id: None,
                    parent_appointment_id: None,
                    appointment_number: "APT-1".to_string(),
                    visit_type: VisitType::Video,
                    status: AppointmentStatus::CheckedIn,
                    scheduled_start_at: now,
                    scheduled_end_at: now + Duration::minutes(30),
                    buffer_end_at: now + Duration::minutes(35),
                    payment_hold_expires_at: None,
                    checked_in_at: Some(now),
                    checked_out_room_at: None,
                    admitted_at: None,
                    completed_at: None,
                    cancelled_at: None,
                    cancellation_reason: None,
                    is_late_cancellation: false,
                    no_show_marked_at: None,
                    booking_channel: BookingChannel::PatientPortal,
                    patient_notes: None,
                    cancellation_policy_preview: None,
                },
                triage: Some(TriageIntakeView {
                    id,
                    appointment_id: id,
                    encounter_id: None,
                    patient_id: id,
                    reviewed_by_staff_id: None,
                    chief_complaint: "Complaint".to_string(),
                    symptom_severity: sev,
                    questionnaire_responses: json!({}),
                    ai_intake_summary: None,
                    bp_systolic: None,
                    bp_diastolic: None,
                    heart_rate_bpm: None,
                    temperature_c: None,
                    respiratory_rate: None,
                    spo2_percent: None,
                    weight_kg: None,
                    height_cm: None,
                    vitals_source: VitalsSource::NurseVerified,
                    urgent_flag: urgent,
                    urgent_notes: None,
                    submitted_at: now,
                    reviewed_at: None,
                    updated_at: now,
                }),
            }
        };

        let mut items = vec![
            make_item(WaitingRoomStatus::Waiting, false, TriageSeverity::Mild, 0),
            make_item(
                WaitingRoomStatus::ReadyForDoctor,
                false,
                TriageSeverity::Moderate,
                5,
            ),
            make_item(
                WaitingRoomStatus::Waiting,
                true,
                TriageSeverity::Critical,
                10,
            ),
        ];

        rank_waiting_room_queue(&mut items, WaitingRoomViewKind::DoctorQueue);
        assert!(items[0].triage.as_ref().unwrap().urgent_flag);
        assert_eq!(items[1].entry.status, "ReadyForDoctor");
        assert_eq!(items[2].entry.status, "Waiting");
        assert_eq!(estimate_wait_minutes(1), 0);
        assert_eq!(estimate_wait_minutes(3), 20);
    }
}
