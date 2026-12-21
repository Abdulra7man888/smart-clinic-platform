//! Doctor Discovery, Reviews, Available Slots, Schedule Template & Override DTOs (`SCR-011`, `012`, `029`).

use crate::identity_tenancy::org_models::{BranchView, DepartmentView};
use crate::scheduling::fsm::VisitType;
use crate::shared::error::DomainError;
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorDiscoveryCardView {
    pub id: Uuid,
    pub full_name: String,
    pub full_name_ar: Option<String>,
    pub avatar_url: Option<String>,
    pub license_number: String,
    pub verification_status: String,
    pub years_of_experience: i16,
    pub languages: Vec<String>,
    pub average_rating: f64,
    pub review_count: i32,
    pub starting_fee: Option<f64>,
    pub currency: String,
    pub departments: Vec<DepartmentView>,
    pub branches: Vec<BranchView>,
}

#[derive(Debug, Clone, Default)]
pub struct DoctorDiscoveryFilter {
    pub q: Option<String>,
    pub department_id: Option<Uuid>,
    pub branch_id: Option<Uuid>,
    pub language: Option<String>,
    pub visit_type: Option<VisitType>,
    pub max_fee: Option<f64>,
    pub cursor: Option<Uuid>,
    pub limit: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewView {
    pub id: Uuid,
    pub encounter_id: Uuid,
    pub doctor_id: Uuid,
    pub rating: i16,
    pub comment: Option<String>,
    pub is_anonymous: bool,
    pub is_published: bool,
    pub patient_display_name: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvailableSlotView {
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub buffer_end_at: DateTime<Utc>,
    pub visit_types: Vec<VisitType>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AvailableSlotsResponse {
    pub doctor_id: Uuid,
    pub branch_timezone: String,
    pub slots: Vec<AvailableSlotView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleTemplateView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    pub doctor_id: Uuid,
    pub day_of_week: i16,
    pub start_time_local: String,
    pub end_time_local: String,
    pub slot_duration_minutes: i16,
    pub buffer_minutes: i16,
    pub allowed_visit_types: Vec<VisitType>,
    pub is_active: bool,
    pub effective_from: NaiveDate,
    pub effective_until: Option<NaiveDate>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScheduleTemplateInput {
    pub branch_id: Uuid,
    pub day_of_week: i16,
    pub start_time_local: String,
    pub end_time_local: String,
    pub slot_duration_minutes: i16,
    pub buffer_minutes: i16,
    pub allowed_visit_types: Vec<VisitType>,
    pub effective_from: Option<NaiveDate>,
    pub effective_until: Option<NaiveDate>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

fn default_true() -> bool {
    true
}

impl ScheduleTemplateInput {
    pub fn validate(&self) -> Result<(NaiveTime, NaiveTime), DomainError> {
        if !(0..=6).contains(&self.day_of_week) {
            return Err(DomainError::validation_field(
                "day_of_week",
                "INVALID_DAY_OF_WEEK",
                "day_of_week must be between 0 (Sunday) and 6 (Saturday)",
            ));
        }
        if !(5..=240).contains(&self.slot_duration_minutes) {
            return Err(DomainError::validation_field(
                "slot_duration_minutes",
                "OUT_OF_RANGE",
                "slot_duration_minutes must be between 5 and 240",
            ));
        }
        if !(0..=60).contains(&self.buffer_minutes) {
            return Err(DomainError::validation_field(
                "buffer_minutes",
                "OUT_OF_RANGE",
                "buffer_minutes must be between 0 and 60",
            ));
        }
        if self.allowed_visit_types.is_empty() {
            return Err(DomainError::validation_field(
                "allowed_visit_types",
                "VISIT_TYPES_REQUIRED",
                "At least one allowed visit type is required",
            ));
        }
        let start = parse_local_time(&self.start_time_local, "start_time_local")?;
        let end = parse_local_time(&self.end_time_local, "end_time_local")?;
        if end <= start {
            return Err(DomainError::validation_field(
                "end_time_local",
                "INVALID_TIME_RANGE",
                "end_time_local must be strictly after start_time_local",
            ));
        }
        if let (Some(from), Some(until)) = (self.effective_from, self.effective_until) {
            if until < from {
                return Err(DomainError::validation_field(
                    "effective_until",
                    "INVALID_EFFECTIVE_RANGE",
                    "effective_until must be on or after effective_from",
                ));
            }
        }
        Ok((start, end))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleOverrideView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub branch_id: Option<Uuid>,
    pub doctor_id: Uuid,
    pub override_date: NaiveDate,
    pub start_time_local: Option<String>,
    pub end_time_local: Option<String>,
    pub is_available: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScheduleOverrideInput {
    pub branch_id: Option<Uuid>,
    pub override_date: NaiveDate,
    pub start_time_local: Option<String>,
    pub end_time_local: Option<String>,
    pub is_available: bool,
    pub reason: Option<String>,
}

impl ScheduleOverrideInput {
    pub fn validate(&self) -> Result<(Option<NaiveTime>, Option<NaiveTime>), DomainError> {
        match (&self.start_time_local, &self.end_time_local) {
            (None, None) => Ok((None, None)),
            (Some(s), Some(e)) => {
                let start = parse_local_time(s, "start_time_local")?;
                let end = parse_local_time(e, "end_time_local")?;
                if end <= start {
                    return Err(DomainError::validation_field(
                        "end_time_local",
                        "INVALID_TIME_RANGE",
                        "end_time_local must be strictly after start_time_local",
                    ));
                }
                Ok((Some(start), Some(end)))
            }
            _ => Err(DomainError::validation_field(
                "start_time_local",
                "PARTIAL_TIME_RANGE",
                "Provide both start_time_local and end_time_local, or omit both for a full-day override",
            )),
        }
    }
}

/// Parses `HH:MM` or `HH:MM:SS` into a `NaiveTime`.
pub fn parse_local_time(raw: &str, field: &str) -> Result<NaiveTime, DomainError> {
    let trimmed = raw.trim();
    NaiveTime::parse_from_str(trimmed, "%H:%M:%S")
        .or_else(|_| NaiveTime::parse_from_str(trimmed, "%H:%M"))
        .map_err(|_| {
            DomainError::validation_field(
                field,
                "INVALID_TIME_FORMAT",
                format!("{field} must be formatted as HH:MM or HH:MM:SS"),
            )
        })
}
