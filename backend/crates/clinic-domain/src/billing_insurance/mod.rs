//! Bounded Context 6: Billing & Insurance (12 tables)
//! Owns writes to: service_pricings, subscription_plans, patient_subscriptions, promo_codes,
//! saved_payment_methods, invoices, invoice_items, payments, payment_webhook_events,
//! insurance_policies, insurance_claims, doctor_payouts.

pub mod catalog;
pub mod insurance;
pub mod ledger;
pub mod reports_payouts;
