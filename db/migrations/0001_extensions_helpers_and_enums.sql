-- =============================================================================
-- Migration 0001: Extensions, Core Helpers & Domain Enums
-- Project: Smart Clinic & Telemedicine Platform (PostgreSQL 16+)
-- Baseline: SRS v1.1 | Glossary v1.0 | Domain Model v1.2 | User Journeys v1.1 | Screen Inventory v1.3
-- =============================================================================

BEGIN;

-- -----------------------------------------------------------------------------
-- 1. Required PostgreSQL Extensions
-- -----------------------------------------------------------------------------
CREATE EXTENSION IF NOT EXISTS btree_gist;  -- GiST exclusion constraints (NFR-3.1)
CREATE EXTENSION IF NOT EXISTS pgcrypto;    -- gen_random_bytes for RFC 9562 UUIDv7
CREATE EXTENSION IF NOT EXISTS pg_trgm;     -- Fast trigram search (Doctor/Patient/Formulary)
CREATE EXTENSION IF NOT EXISTS citext;      -- Case-insensitive email/code matching

-- -----------------------------------------------------------------------------
-- 2. RFC 9562 Time-Ordered UUIDv7 Generator (PostgreSQL 16+ Compatible)
--    Standard 16-byte UUID column type; prevents B-Tree index fragmentation.
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION uuid_generate_v7()
RETURNS UUID
AS $$
DECLARE
    unix_ts_ms BIGINT;
    uuid_bytes BYTEA;
BEGIN
    unix_ts_ms := (EXTRACT(EPOCH FROM clock_timestamp()) * 1000)::BIGINT;
    uuid_bytes := substring(int8send(unix_ts_ms) FROM 3 FOR 6) || gen_random_bytes(10);
    -- Version 7 (0111xxxx) at byte 6
    uuid_bytes := set_byte(uuid_bytes, 6, (get_byte(uuid_bytes, 6) & 15) | 112);
    -- Variant RFC 9562 (10xxxxxx) at byte 8
    uuid_bytes := set_byte(uuid_bytes, 8, (get_byte(uuid_bytes, 8) & 63) | 128);
    RETURN encode(uuid_bytes, 'hex')::UUID;
END;
$$ LANGUAGE plpgsql VOLATILE PARALLEL SAFE;

-- -----------------------------------------------------------------------------
-- 3. Generic updated_at Maintenance Trigger Function (uses transaction now())
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION set_updated_at()
RETURNS TRIGGER
AS $$
BEGIN
    NEW.updated_at := now();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql SET search_path = pg_catalog, public;

-- -----------------------------------------------------------------------------
-- 4. Row-Level Security (RLS) Session Context Helper Functions
--    Axum middleware sets transaction-local vars via SET LOCAL app.*
--    Safe under PgBouncer transaction pooling.
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION app_current_clinic_id()
RETURNS UUID
AS $$
    SELECT NULLIF(current_setting('app.current_clinic_id', true), '')::UUID;
$$ LANGUAGE sql STABLE PARALLEL SAFE SET search_path = pg_catalog, public;

CREATE OR REPLACE FUNCTION app_current_user_id()
RETURNS UUID
AS $$
    SELECT NULLIF(current_setting('app.current_user_id', true), '')::UUID;
$$ LANGUAGE sql STABLE PARALLEL SAFE SET search_path = pg_catalog, public;

CREATE OR REPLACE FUNCTION app_current_role()
RETURNS TEXT
AS $$
    SELECT NULLIF(current_setting('app.current_role', true), '');
$$ LANGUAGE sql STABLE PARALLEL SAFE SET search_path = pg_catalog, public;

CREATE OR REPLACE FUNCTION app_current_patient_id()
RETURNS UUID
AS $$
    SELECT NULLIF(current_setting('app.current_patient_id', true), '')::UUID;
$$ LANGUAGE sql STABLE PARALLEL SAFE SET search_path = pg_catalog, public;

CREATE OR REPLACE FUNCTION app_break_glass_patient_id()
RETURNS UUID
AS $$
    SELECT NULLIF(current_setting('app.break_glass_patient_id', true), '')::UUID;
$$ LANGUAGE sql STABLE PARALLEL SAFE SET search_path = pg_catalog, public;

CREATE OR REPLACE FUNCTION app_is_platform_admin()
RETURNS BOOLEAN
AS $$
    SELECT COALESCE(NULLIF(current_setting('app.is_platform_admin', true), ''), 'false')::BOOLEAN;
$$ LANGUAGE sql STABLE PARALLEL SAFE SET search_path = pg_catalog, public;

-- -----------------------------------------------------------------------------
-- 5. Domain ENUM Types (100% Aligned with Domain State Machines & UI Specification)
-- -----------------------------------------------------------------------------

-- Context 1: Identity & Tenancy
CREATE TYPE locale_code AS ENUM ('en', 'ar');
CREATE TYPE theme_mode AS ENUM ('System', 'Light', 'Dark');
CREATE TYPE clinic_status AS ENUM ('Active', 'Suspended', 'Onboarding', 'Archived');
CREATE TYPE branch_type AS ENUM ('Physical', 'Virtual', 'Hybrid');
CREATE TYPE sso_provider AS ENUM ('Local', 'Apple', 'Google', 'Microsoft', 'ClinicSSO');
CREATE TYPE user_role AS ENUM (
    'Patient',
    'Doctor',
    'Nurse',
    'Receptionist',
    'BillingSpecialist',
    'Admin'
);
CREATE TYPE staff_role AS ENUM ('Nurse', 'Receptionist', 'BillingSpecialist', 'Admin');
CREATE TYPE account_status AS ENUM ('PendingVerification', 'Active', 'Suspended', 'Anonymized');
CREATE TYPE biological_sex AS ENUM ('Male', 'Female', 'Other', 'Unknown');
CREATE TYPE national_id_type AS ENUM ('NationalID', 'Iqama', 'Passport');
CREATE TYPE guardian_relationship AS ENUM (
    'Self',
    'Child',
    'Spouse',
    'Parent',
    'ElderlyDependent',
    'LegalWard'
);
CREATE TYPE doctor_verification_status AS ENUM ('Pending', 'Approved', 'Rejected', 'Expired');
CREATE TYPE compensation_model AS ENUM ('Salaried', 'Commission', 'Hybrid');
CREATE TYPE consent_type AS ENUM (
    'Telemedicine',
    'PrivacyPolicy',
    'SessionRecording',
    'AIScribe',
    'DataProcessing',
    'GuardianConsent'
);
CREATE TYPE verification_purpose AS ENUM (
    'SignupOTP',
    'LoginMFA',
    'PasswordReset',
    'EmailChange',
    'PhoneChange'
);
CREATE TYPE privacy_request_type AS ENUM ('DataExport', 'RightToErasure');
CREATE TYPE privacy_request_status AS ENUM (
    'Requested',
    'Verifying',
    'Processing',
    'Completed',
    'PartiallyRetained',
    'Rejected'
);

-- Context 2: Scheduling
CREATE TYPE visit_type AS ENUM ('Video', 'AudioOnly', 'InPerson');
CREATE TYPE room_status AS ENUM ('Available', 'Occupied', 'Cleaning', 'Maintenance');
CREATE TYPE appointment_status AS ENUM (
    'PendingPayment',
    'Scheduled',
    'CheckedIn',
    'InProgress',
    'Completed',
    'Cancelled',
    'NoShow'
);
CREATE TYPE booking_channel AS ENUM (
    'PatientPortal',
    'ReceptionistPhone',
    'WalkIn',
    'DoctorFollowUp',
    'WaitlistAutoFill'
);
CREATE TYPE waitlist_status AS ENUM ('Active', 'Notified', 'Booked', 'Expired', 'Cancelled');

-- Context 3: Consultations & Media
CREATE TYPE waiting_room_status AS ENUM (
    'Waiting',
    'TriageInProgress',
    'DeviceIssue',
    'ReadyForDoctor',
    'Admitted',
    'LeftQueue',
    'NoShow'
);
CREATE TYPE video_session_status AS ENUM (
    'Initializing',
    'Active',
    'Reconnecting',
    'AudioOnlyFallback',
    'Ended',
    'AbortedTechFail'
);
CREATE TYPE participant_role AS ENUM (
    'Patient',
    'Doctor',
    'Specialist',
    'Interpreter',
    'Caregiver'
);
CREATE TYPE chat_message_type AS ENUM ('Text', 'File', 'System');
CREATE TYPE async_consultation_status AS ENUM (
    'Submitted',
    'UnderReview',
    'AwaitingPatientInfo',
    'Responded',
    'Completed',
    'Cancelled'
);

-- Context 4: EHR & Clinical Documentation
CREATE TYPE encounter_type AS ENUM ('LiveVideo', 'AudioOnly', 'InPerson', 'AsyncEVisit');
CREATE TYPE encounter_status AS ENUM ('Open', 'Finalized', 'Cancelled');
CREATE TYPE triage_severity AS ENUM ('Mild', 'Moderate', 'Severe', 'Critical');
CREATE TYPE vitals_source AS ENUM ('PatientSelfReported', 'NurseVerified');
CREATE TYPE diagnosis_type AS ENUM ('Primary', 'Secondary', 'Differential', 'RuleOut');
CREATE TYPE clinical_condition_status AS ENUM ('Active', 'Resolved', 'Chronic');
CREATE TYPE allergen_type AS ENUM ('Drug', 'Food', 'Environmental', 'Latex', 'Other');
CREATE TYPE allergy_severity AS ENUM ('Mild', 'Moderate', 'Severe', 'LifeThreatening');
CREATE TYPE allergy_status AS ENUM ('Active', 'Inactive', 'Refuted');
CREATE TYPE attachment_category AS ENUM (
    'LabReportPDF',
    'ImagingDICOM',
    'SymptomPhoto',
    'ReferralLetter',
    'Handout',
    'ExternalRecord',
    'Other'
);
CREATE TYPE ocr_status AS ENUM ('NotApplicable', 'Pending', 'Completed', 'Failed');
CREATE TYPE referral_type AS ENUM ('Internal', 'External');
CREATE TYPE referral_urgency AS ENUM ('Routine', 'Urgent', 'Emergency');
CREATE TYPE referral_status AS ENUM ('Issued', 'Scheduled', 'Completed', 'Cancelled');
CREATE TYPE care_plan_status AS ENUM ('Active', 'Completed', 'Discontinued');
CREATE TYPE care_plan_task_type AS ENUM (
    'NurseOutreach',
    'MedicationReminder',
    'VitalCheck',
    'FollowUpBooking'
);
CREATE TYPE care_plan_task_status AS ENUM ('Pending', 'InProgress', 'Completed', 'Skipped');

-- Context 5: Prescriptions & Diagnostics
CREATE TYPE prescription_status AS ENUM ('Draft', 'Signed', 'Dispensed', 'Revoked');
CREATE TYPE lab_order_category AS ENUM ('Laboratory', 'Imaging', 'Pathology');
CREATE TYPE lab_order_status AS ENUM (
    'Ordered',
    'SampleCollected',
    'ResultReceived',
    'ReviewedByDoctor',
    'Cancelled'
);
CREATE TYPE lab_abnormal_flag AS ENUM (
    'Normal',
    'Low',
    'High',
    'CriticalLow',
    'CriticalHigh',
    'Abnormal'
);

-- Context 6: Billing & Insurance
CREATE TYPE vat_category AS ENUM ('ExemptHealthcareCitizen', 'Standard15', 'ZeroRated');
CREATE TYPE subscription_plan_type AS ENUM ('MonthlyMembership', 'MultiVisitPackage');
CREATE TYPE patient_subscription_status AS ENUM (
    'Active',
    'PastDue',
    'Paused',
    'Cancelled',
    'Expired',
    'Exhausted'
);
CREATE TYPE discount_type AS ENUM ('Percentage', 'FixedAmount');
CREATE TYPE invoice_type AS ENUM (
    'TaxInvoice',
    'SimplifiedTaxInvoice',
    'CreditNote',
    'DebitNote'
);
CREATE TYPE invoice_status AS ENUM (
    'Draft',
    'Issued',
    'PartiallyPaid',
    'Paid',
    'Refunded',
    'Voided'
);
CREATE TYPE zatca_status AS ENUM ('Pending', 'Reported', 'Cleared', 'Rejected');
CREATE TYPE invoice_item_type AS ENUM (
    'ConsultationFee',
    'LabFee',
    'LateCancelFee',
    'NoShowFee',
    'SubscriptionFee',
    'Discount',
    'VATAdjustment',
    'CreditNote'
);
CREATE TYPE payment_type AS ENUM ('Capture', 'PreAuthHold', 'Refund', 'InsuranceRemittance');
CREATE TYPE payment_method_type AS ENUM (
    'Card',
    'ApplePay',
    'Mada',
    'STCPay',
    'Insurance',
    'Cash',
    'BankTransfer',
    'SubscriptionCredit'
);
CREATE TYPE payment_status AS ENUM (
    'Pending',
    'Authorized',
    'Captured',
    'Failed',
    'Voided',
    'Refunded'
);
CREATE TYPE webhook_processing_status AS ENUM (
    'Received',
    'Processed',
    'DuplicateIgnored',
    'Failed'
);
CREATE TYPE insurance_eligibility_status AS ENUM (
    'Unverified',
    'Eligible',
    'Ineligible',
    'Expired'
);
CREATE TYPE insurance_claim_status AS ENUM ('Submitted', 'Approved', 'Denied', 'Appealed');
CREATE TYPE payout_status AS ENUM (
    'Draft',
    'PendingApproval',
    'Approved',
    'Transferred',
    'Failed'
);

-- Context 7: Engagement, AI & Compliance
CREATE TYPE notification_channel AS ENUM ('InApp', 'Email', 'SMS', 'Push', 'WhatsApp');
CREATE TYPE notification_category AS ENUM (
    'BookingConfirmation',
    'Reminder24h',
    'Reminder15m',
    'WaitingRoom',
    'PrescriptionReady',
    'LabResultAbnormal',
    'LabResultReady',
    'InvoiceReceipt',
    'WaitlistOffer',
    'LicenseExpiry',
    'BreakGlassAlert',
    'FollowUpMessage',
    'SecurityAlert',
    'System'
);
CREATE TYPE notification_priority AS ENUM ('Normal', 'High', 'Urgent');
CREATE TYPE notification_delivery_status AS ENUM (
    'Queued',
    'Sent',
    'Delivered',
    'Failed',
    'Read'
);
CREATE TYPE ai_transcript_status AS ENUM (
    'Transcribing',
    'DraftReady',
    'AppliedToNote',
    'Discarded',
    'Failed'
);
CREATE TYPE audit_action AS ENUM (
    'PHIRead',
    'PHICreate',
    'PHIUpdate',
    'PHIExport',
    'AuthLogin',
    'AuthFailed',
    'AuthLogout',
    'ReBACDenied403',
    'BreakGlassOverride',
    'AllergyAlertOverride',
    'NoteSigned',
    'NoteAmended',
    'PrescriptionSigned',
    'PrescriptionRevoked',
    'InvoiceIssued',
    'PaymentProcessed',
    'RefundIssued',
    'ConsentSigned',
    'ErasureRequested',
    'ErasureCompleted',
    'DoctorVerified',
    'LicenseSuspended',
    'SystemConfigChanged'
);
CREATE TYPE audit_severity AS ENUM ('Info', 'Warning', 'High', 'Critical');
CREATE TYPE break_glass_review_status AS ENUM (
    'PendingReview',
    'ReviewedApproved',
    'FlaggedViolation'
);

COMMIT;
