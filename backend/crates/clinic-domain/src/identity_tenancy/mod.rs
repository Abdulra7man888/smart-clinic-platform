//! Bounded Context 1: Identity & Tenancy (14 tables)
//! Owns writes to: clinics, branches, departments, users, patients, doctors, staff_members,
//! clinic_doctors, department_doctors, consent_templates, consent_records, user_sessions,
//! auth_verification_tokens, data_privacy_requests.

pub mod auth_models;
pub mod consent_models;
pub mod doctor_staff_models;
pub mod org_models;
pub mod patient_models;
