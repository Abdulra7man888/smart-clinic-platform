//! Bounded Context 5: Prescriptions & Diagnostics (5 tables)
//! Owns writes to: formulary_drugs, prescriptions, prescription_items, lab_orders, lab_results.

pub mod cds;
pub mod formulary;
pub mod labs;
pub mod prescriptions;
