//! Bounded Context 4: EHR & Clinical Documentation (12 tables).
//! Pure domain models, validation policies, clinical red-flag assessment,
//! and explicit attachment quarantine finite state machine (zero SQL/HTTP deps).

pub mod allergies;
pub mod attachments;
pub mod care_plans_referrals;
pub mod catalogs;
pub mod chart;
pub mod notes_encounters;
pub mod triage;
