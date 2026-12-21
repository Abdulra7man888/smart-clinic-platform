//! Bounded Context 2: Scheduling (5 tables)
//! Owns writes to: schedule_templates, schedule_overrides, rooms, appointments, waitlist_entries.

pub mod checkout_models;
pub mod discovery_models;
pub mod fsm;
pub mod models;
pub mod pricing;
pub mod slot_engine;
