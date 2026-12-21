use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Canonical platform roles aligned with PostgreSQL `user_role` + `Guest` (SCR-006).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActorRole {
    Patient,
    Doctor,
    Nurse,
    Receptionist,
    BillingSpecialist,
    Admin,
    Guest,
}

impl ActorRole {
    pub fn as_pg_str(self) -> &'static str {
        match self {
            Self::Patient => "Patient",
            Self::Doctor => "Doctor",
            Self::Nurse => "Nurse",
            Self::Receptionist => "Receptionist",
            Self::BillingSpecialist => "BillingSpecialist",
            Self::Admin => "Admin",
            Self::Guest => "Guest",
        }
    }

    pub fn is_clinician(self) -> bool {
        matches!(self, Self::Doctor | Self::Nurse)
    }
}

/// Request-scoped RLS & audit context bound to every PostgreSQL transaction via `SET LOCAL app.*`.
#[derive(Debug, Clone, Default)]
pub struct RequestContext {
    pub request_id: Uuid,
    pub clinic_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    pub role: Option<ActorRole>,
    pub patient_id: Option<Uuid>,
    pub break_glass_patient_id: Option<Uuid>,
    pub video_session_id: Option<Uuid>,
    pub is_platform_admin: bool,
    pub locale: Locale,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    #[default]
    En,
    Ar,
}
