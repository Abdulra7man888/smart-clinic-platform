# Phase 5: Logical & Physical Database Design Specification (PostgreSQL 16+) — Version 1.1

**Project:** Smart Clinic & Telemedicine Platform  
**Phase:** Phase 5 — Logical & Physical Database Design  
**Status:** **Locked & Approved Baseline** (December 21, 2026)  
**Revision Notes (v1.1 — Principal DB & Security Review Hardening):** Added composite multi-tenant FKs (`(clinic_id, id)`), least-privilege DB roles (`app_runtime` `NOBYPASSRLS` + defense-in-depth `REVOKE`), `SECURITY DEFINER` system integrity triggers (fixing Break-Glass audit verification & cross-clinic rating roll-up under RLS), cross-clinic discovery `SELECT` RLS for `SCR-011`/`SCR-012`, care-relationship PHI RLS on `patients`/`allergies`/`insurance_policies`, ZATCA Phase 2 Credit/Debit Note linking & issued-invoice financial locks, clinical safety guards (non-empty Rx signing, two-party consent verification, verified/unexpired doctor booking, guardian depth-1, follow-up chat limits), bilingual EN+AR `pg_trgm` GIN indexes, single-default partial unique indexes, 17 additional FK indexes, deterministic `trg_01_*`/`trg_50_*`/`trg_99_*` trigger ordering, transaction-consistent `now()` defaults, and a DBA Operational Runbook.  
**Target Engine:** PostgreSQL 16+ (`btree_gist`, `pgcrypto`, `pg_trgm`, `citext`)  
**Baseline Alignment:** 100% aligned with `docs/00-srs.md` (v1.1), `docs/01-playbook.md` (v1.1), `docs/02-glossary.md` (Canonical Naming), `docs/03-phase1-conceptual-model.md` (v1.2 — 7 Bounded Contexts, 45 Canonical Entities, 69 Relationships, 4 State Machines), `docs/04-phase2-user-journeys.md` (v1.1 — Flows 1–6), `docs/05-phase3-ia-screen-inventory.md` (v1.3 — 63 Canonical Screens), and `docs/06-phase4-design-system-hig.md` (v3.2) / `docs/06b-phase4-design-system-m3.md` (v1.0).  
**Companion Deliverables:**
- Physical ERD: [`diagrams/phase5-physical-erd.drawio`](../diagrams/phase5-physical-erd.drawio) (8 pages: 1 Cross-Context Overview + 7 Bounded Context Detail Pages)
- Versioned SQL Migrations: [`db/migrations/`](../db/migrations/) (`0001_extensions_helpers_and_enums.sql` through `0011_row_level_security.sql`)

---

## 1. Locked Architectural Decisions

| # | Decision Area | Locked Choice | Engineering Rationale |
| --- | --- | --- | --- |
| **AD-1** | **Primary Keys** | **RFC 9562 UUIDv7** (`UUID` + `uuid_generate_v7()`) | Time-ordered 128-bit UUIDs eliminate B-Tree page-split fragmentation on high-write tables (`appointments`, `audit_logs`, `notifications`, `chat_messages`), preserve chronological ordering, and keep standard 16-byte `UUID` columns ready for native Postgres 18 `uuidv7()`. |
| **AD-2** | **Multi-Tenancy** | **Explicit `clinic_id` + Composite Tenant FKs + PostgreSQL RLS (`app_runtime` `NOBYPASSRLS`)** | Defense-in-depth tenant isolation enforced inside PostgreSQL via `(clinic_id, id)` composite FKs and transaction-local `SET LOCAL app.*` variables (`app.current_clinic_id`, `app.current_user_id`, `app.current_role`, `app.current_patient_id`, `app.break_glass_patient_id`, `app.is_platform_admin`). Directory catalogs allow active cross-clinic discovery (`SCR-011`/`SCR-012`), Patient/Guardian longitudinal EHR spans clinics, and clinician PHI access enforces care-relationship or active Break-Glass scoping. |
| **AD-3** | **GDPR/PDPL Erasure vs. Retention** | **Cryptographic PII Anonymization + `data_privacy_requests`** | Mutable PII (`patients`, `users`, `insurance_policies` encrypted IDs/cards, `user_sessions`, `auth_verification_tokens`, `saved_payment_methods`) is irreversibly scrubbed via `SECURITY DEFINER` `patient_anonymize_pii()`, while statutory immutable clinical notes, prescriptions, ZATCA invoices, and PHI audit logs remain intact under `retention_until` legal holds (`10 yrs` clinical / `7 yrs` financial). Soft-delete (`deleted_at`) is strictly limited to mutable configuration/catalog tables (`rooms`, `schedule_templates`, `service_pricings`, `clinical_note_templates`, `triage_questionnaires`, `promo_codes`). |
| **AD-4** | **Field-Level PHI/PII Encryption** | **App-Layer AEAD Envelope Encryption (`BYTEA` `*_encrypted` + HMAC `*_hash` + `encryption_key_version`)** | KMS-managed Data Encryption Keys (DEKs) never enter PostgreSQL memory or query logs. Exact-match lookups (e.g., National ID/Iqama/Passport, Insurance Member ID) use keyed HMAC-SHA256 blind indexes (`*_hash`), and `encryption_key_version` enables zero-downtime key rotation (`NFR-2.1`). |
| **AD-5** | **AuditLog Storage** | **Declarative Monthly `RANGE` Partitioning on `audit_logs (created_at)`** | Supports high-volume HIPAA/PDPL PHI read/write trails (`NFR-2.2`) with instant partition archival/detachment. Uses composite PK `(id, created_at)` and exact `1:1` composite FK + `UNIQUE` from `break_glass_events(audit_log_id, audit_log_created_at)`. |
| **AD-6** | **Timestamps & Localization** | **Strict UTC `TIMESTAMPTZ` + Bilingual Columns (`*_ar`)** | Every instant is stored in UTC (`TIMESTAMPTZ`) and rendered in user/branch local timezone (`NFR-4.1`). Clinic/catalog/notification entities include native Arabic (`*_ar`) columns for RTL parity. |

---

## 2. Complete Table Inventory (59 Tables = 45 Canonical + 3 M:N + 11 Supporting)

| Bounded Context | Canonical Tables (45) | Explicit M:N Join Tables (3) | Supporting Tables (11) | Total |
| --- | --- | --- | --- | --- |
| **1. Identity & Tenancy** | `clinics`, `branches`, `departments`, `users`, `patients`, `doctors`, `staff_members`, `consent_records` (8) | `clinic_doctors`, `department_doctors` (2) | `consent_templates`, `user_sessions`, `auth_verification_tokens`, `data_privacy_requests` (4) | **14** |
| **2. Scheduling** | `schedule_templates`, `schedule_overrides`, `rooms`, `appointments`, `waitlist_entries` (5) | — | — | **5** |
| **3. Consultations & Media** | `waiting_room_entries`, `video_sessions`, `session_participants`, `chat_messages`, `async_consultations` (5) | — | `follow_up_messages` *(created in 0005 after `encounters`)* (1) | **6** |
| **4. EHR & Clinical Documentation** | `encounters`, `triage_intakes`, `clinical_notes`, `note_amendments`, `diagnoses`, `allergies`, `medical_attachments`, `referrals`, `care_plans` (9) | — | `clinical_note_templates`, `triage_questionnaires`, `care_plan_tasks` (3) | **12** |
| **5. Prescriptions & Diagnostics** | `formulary_drugs`, `prescriptions`, `prescription_items`, `lab_orders`, `lab_results` (5) | — | — | **5** |
| **6. Billing & Insurance** | `service_pricings`, `subscription_plans`, `invoices`, `invoice_items`, `payments`, `insurance_policies`, `insurance_claims`, `doctor_payouts` (8) | `patient_subscriptions` (1) | `promo_codes`, `saved_payment_methods`, `payment_webhook_events` (3) | **12** |
| **7. Engagement, AI & Compliance** | `notifications`, `reviews`, `ai_transcripts`, `audit_logs` *(partitioned)*, `break_glass_events` (5) | — | — | **5** |
| **TOTAL** | **45 Canonical Entities (Zero Orphans)** | **3 M:N Join Tables** | **11 Supporting Tables** | **59** |

---

## 3. Custom PostgreSQL `ENUM` Types & State Machine Coverage

Defined in [`0001_extensions_helpers_and_enums.sql`](../db/migrations/0001_extensions_helpers_and_enums.sql), enforcing all **4 Core State Machines** plus every **UI-verified operational status**:

| Category | PostgreSQL ENUM Type | Exact Allowed Values | Enforcement Mechanism |
| --- | --- | --- | --- |
| **Core SM #1** | `appointment_status` | `PendingPayment`, `Scheduled`, `CheckedIn`, `InProgress`, `Completed`, `Cancelled`, `NoShow` | Trigger `trg_appointments_state_machine` + GiST exclusion |
| **Core SM #2** | `prescription_status` | `Draft`, `Signed`, `Dispensed`, `Revoked` | Trigger `trg_prescriptions_lifecycle_lock` + `CHECK` constraints |
| **Core SM #3** | `lab_order_status` | `Ordered`, `SampleCollected`, `ResultReceived`, `ReviewedByDoctor`, `Cancelled` | Trigger `trg_lab_orders_state_machine` |
| **Core SM #4** | `invoice_status` | `Draft`, `Issued`, `PartiallyPaid`, `Paid`, `Refunded`, `Voided` | Trigger `trg_invoices_state_machine` |
| **UI Status** | `doctor_verification_status` | `Pending`, `Approved`, `Rejected`, `Expired` | Paired with `license_expires_at` + mandatory rejection reason `CHECK` |
| **UI Status** | `insurance_claim_status` | `Submitted`, `Approved`, `Denied`, `Appealed` | Paired with mandatory denial reason & appeal timestamp `CHECK`s |
| **UI Status** | `async_consultation_status` | `Submitted`, `UnderReview`, `AwaitingPatientInfo`, `Responded`, `Completed`, `Cancelled` | Column type on `async_consultations` |
| **UI Status** | `waitlist_status` | `Active`, `Notified`, `Booked`, `Expired`, `Cancelled` | Column type on `waitlist_entries` |
| **UI Status** | `waiting_room_status` | `Waiting`, `TriageInProgress`, `DeviceIssue`, `ReadyForDoctor`, `Admitted`, `LeftQueue`, `NoShow` | Maps 1:1 to Nurse Kanban (`SCR-041`) & Doctor Queue (`SCR-030`) |
| **UI Status** | `video_session_status` | `Initializing`, `Active`, `Reconnecting`, `AudioOnlyFallback`, `Ended`, `AbortedTechFail` | Maps 1:1 to `SCR-017`, `SCR-031`, Global States 04/06/10 |
| **Compensation** | `compensation_model` | `Salaried`, `Commission`, `Hybrid` | Guarded by `trg_doctor_payouts_hybrid_guard` (`Salaried` = 0 payouts) |
| **Governance** | `break_glass_review_status` | `PendingReview`, `ReviewedApproved`, `FlaggedViolation` | Maps 1:1 to Admin Break-Glass Queue (`SCR-061`) |

*(All 71 ENUM types including `invoice_type`, `user_role`, `staff_role`, `visit_type`, `room_status`, `triage_severity`, `allergy_severity`, `lab_abnormal_flag`, `vat_category`, `zatca_status`, `payment_type`, `payment_method_type`, `payment_status`, `insurance_eligibility_status`, `payout_status`, `notification_channel`, `notification_category`, `audit_action`, `audit_severity`, etc. are fully defined in `0001_extensions_helpers_and_enums.sql`.)*

---

## 4. Detailed Physical Schema Specification by Bounded Context

### PHI / PII Classification & Encryption Legend
- **`PII-ENC`**: Personally Identifiable Information encrypted via app-layer AEAD (`BYTEA`) + optional HMAC blind index (`*_hash`). Scrubbed on GDPR/PDPL erasure.
- **`PII-PLAIN`**: Operational PII (e.g., name, email, phone) protected by TLS + disk encryption + RLS. Anonymized/scrubbed on GDPR/PDPL erasure.
- **`PHI-ENC`**: Sensitive Protected Health Information encrypted via app-layer AEAD (`BYTEA`).
- **`PHI-IMMUTABLE`**: Clinical/legal PHI retained under statutory healthcare law (`10 yrs` default; immutable once signed).
- **`FIN-IMMUTABLE`**: Tax/accounting financial records retained under ZATCA/statutory law (`7 yrs` default).
- **`SEC-APPEND`**: Security/compliance audit trail (strictly append-only; retained per HIPAA/PDPL).

---

### 4.1 Bounded Context 1 — Identity & Tenancy (`0002_identity_and_tenancy.sql`)

#### `clinics` *(Canonical: `Clinic`)*
- **PK:** `id UUID DEFAULT uuid_generate_v7()`
- **Key Columns:** `name VARCHAR(200) NOT NULL`, `name_ar VARCHAR(200) NOT NULL`, `slug CITEXT UNIQUE NOT NULL`, `logo_url TEXT`, `primary_color VARCHAR(16) DEFAULT '#007A78'`, `tax_registration_number VARCHAR(32)` *(ZATCA TRN)*, `commercial_registration_number VARCHAR(64)`, `default_currency CHAR(3) DEFAULT 'SAR'`, `default_timezone VARCHAR(64) DEFAULT 'Asia/Riyadh'`, `default_locale locale_code DEFAULT 'en'`, `cancellation_free_window_hours SMALLINT DEFAULT 24`, `no_show_grace_minutes SMALLINT DEFAULT 15`, `late_cancel_fee_percent NUMERIC(5,2) DEFAULT 25.00`, `retention_years_clinical SMALLINT DEFAULT 10`, `retention_years_financial SMALLINT DEFAULT 7`, `notification_channels_config JSONB`, `status clinic_status DEFAULT 'Active'`, `created_at/updated_at TIMESTAMPTZ`.
- **Classification:** Tenant Config (non-PHI).

#### `branches` *(Canonical: `Branch`)*
- **PK:** `id UUID` | **FK:** `clinic_id -> clinics(id) ON DELETE RESTRICT`
- **UK:** `(clinic_id, code)`
- **Key Columns:** `name`, `name_ar`, `code VARCHAR(32)`, `branch_type branch_type DEFAULT 'Hybrid'`, `address_line1/2`, `city`, `country_code CHAR(2) DEFAULT 'SA'`, `postal_code`, `timezone VARCHAR(64)`, `phone`, `email CITEXT`, `operating_hours JSONB`, `is_active BOOLEAN DEFAULT TRUE`.

#### `departments` *(Canonical: `Department`)*
- **PK:** `id UUID` | **FKs:** `clinic_id -> clinics(id) RESTRICT`, `branch_id -> branches(id) RESTRICT`
- **UK:** `(branch_id, specialty_code)`
- **Key Columns:** `name`, `name_ar`, `specialty_code VARCHAR(64)`, `description`, `description_ar`, `icon_name`, `is_active BOOLEAN`.

#### `users` *(Canonical: `User`)*
- **PK:** `id UUID`
- **Partial UKs:** `uq_users_active_email (email) WHERE email IS NOT NULL AND account_status <> 'Anonymized'`; `uq_users_active_phone (phone) WHERE phone IS NOT NULL AND account_status <> 'Anonymized'`; `uq_users_sso_identity (sso_provider, sso_subject_id) WHERE sso_subject_id IS NOT NULL`.
- **Key Columns & Classification:**
  - `email CITEXT` (`PII-PLAIN`), `email_verified_at TIMESTAMPTZ`, `phone VARCHAR(32)` (`PII-PLAIN`), `phone_verified_at TIMESTAMPTZ`, `password_hash TEXT` *(Argon2id)*
  - `sso_provider sso_provider DEFAULT 'Local'`, `sso_subject_id VARCHAR(255)`, `role user_role NOT NULL`
  - `full_name VARCHAR(200)` (`PII-PLAIN`), `full_name_ar VARCHAR(200)` (`PII-PLAIN`), `avatar_url TEXT` (`PII-PLAIN`)
  - `preferred_locale locale_code`, `preferred_timezone VARCHAR(64)`, `theme_preference theme_mode`, `notification_preferences JSONB`
  - `mfa_enabled BOOLEAN`, `mfa_secret_encrypted BYTEA` (`PII-ENC`), `mfa_backup_codes_encrypted BYTEA` (`PII-ENC`), `encryption_key_version SMALLINT DEFAULT 1`
  - `failed_login_attempts SMALLINT DEFAULT 0`, `locked_until TIMESTAMPTZ`, `account_status account_status`, `anonymized_at TIMESTAMPTZ`, `last_login_at TIMESTAMPTZ`.

#### `patients` *(Canonical: `Patient` — Primary & Dependent Profiles)*
- **PK:** `id UUID` | **FKs:** `user_id -> users(id) RESTRICT` *(NULL for dependents)*, `guardian_patient_id -> patients(id) RESTRICT` *(self-ref `1:N`)*
- **UKs:** `mrn VARCHAR(32) UNIQUE`; partial `uq_patients_user_id (user_id) WHERE user_id IS NOT NULL`; partial `uq_patients_national_id_hash (national_id_hash) WHERE national_id_hash IS NOT NULL`.
- **CHECKs:** No self-guardian; must have `user_id` OR `guardian_patient_id` OR `anonymized_at`; `guardian_relationship = 'Self'` iff `guardian_patient_id IS NULL`.
- **Key Columns & Classification:**
  - `first_name`, `last_name`, `full_name_ar` (`PII-PLAIN`), `date_of_birth DATE` (`PHI`), `biological_sex`, `blood_type`, `nationality_code CHAR(2)`, `is_vat_exempt_citizen BOOLEAN` *(drives ZATCA 0% vs 15% VAT)*
  - `national_id_type`, `national_id_encrypted BYTEA` (`PII-ENC`), `national_id_hash VARCHAR(64)` *(HMAC blind index)*, `encryption_key_version SMALLINT`
  - `contact_email`, `contact_phone` (`PII-PLAIN`), `address_encrypted BYTEA` (`PII-ENC`), `emergency_contact_name/phone/relation` (`PII-PLAIN`)
  - `chronic_conditions`, `surgical_history`, `family_history`, `immunizations` (`JSONB` — `PHI`), `preferred_pharmacy_name/id`, `retention_until TIMESTAMPTZ`, `anonymized_at TIMESTAMPTZ`.

#### `doctors` *(Canonical: `Doctor`)*
- **PK:** `id UUID` | **FKs:** `user_id -> users(id) RESTRICT UNIQUE`, `primary_clinic_id -> clinics(id) RESTRICT`, `verified_by_user_id -> users(id) RESTRICT`
- **UKs:** `user_id`, `license_number VARCHAR(64)`
- **Key Columns:** `license_issuing_authority DEFAULT 'SCFHS'`, `license_document_storage_key TEXT`, `specialty_certificates JSONB`, `license_expires_at DATE NOT NULL`, `verification_status doctor_verification_status DEFAULT 'Pending'`, `verification_rejection_reason TEXT`, `verified_at TIMESTAMPTZ`, `bio`, `bio_ar`, `years_of_experience SMALLINT`, `languages TEXT[]`, `digital_signature_storage_key TEXT`, `digital_signature_hash VARCHAR(64)`, `compensation_model compensation_model DEFAULT 'Salaried'`, `commission_rate_percent NUMERIC(5,2)` *(CHECK: 0/NULL when `Salaried`; `(0,100]` when `Commission`/`Hybrid`)*, `is_accepting_patients BOOLEAN`, `is_available_now BOOLEAN`, `average_rating NUMERIC(3,2)`, `review_count INTEGER`.

#### `staff_members` *(Canonical: `StaffMember`)*
- **PK:** `id UUID` | **FKs:** `user_id -> users(id) RESTRICT UNIQUE`, `clinic_id -> clinics(id) RESTRICT`, `branch_id -> branches(id) RESTRICT`
- **UK:** `(clinic_id, employee_code)`
- **Key Columns:** `staff_role staff_role NOT NULL` (`Nurse`, `Receptionist`, `BillingSpecialist`, `Admin`), `employee_code`, `job_title`, `nursing_license_number`, `permissions_override JSONB`, `is_active BOOLEAN`, `hired_at DATE`.

#### `clinic_doctors` *(Explicit M:N: `Clinic M:N Doctor`)*
- **PK:** `id UUID` | **FKs:** `clinic_id -> clinics(id) RESTRICT`, `branch_id -> branches(id) RESTRICT` *(NULL = clinic-wide)*, `doctor_id -> doctors(id) RESTRICT`
- **UK:** `UNIQUE NULLS NOT DISTINCT (clinic_id, branch_id, doctor_id)` | **Columns:** `is_primary_branch`, `is_active`, `assigned_at`.

#### `department_doctors` *(Explicit M:N: `Department M:N Doctor`)*
- **Composite PK:** `(department_id, doctor_id)` | **FKs:** `department_id -> departments(id) RESTRICT`, `doctor_id -> doctors(id) RESTRICT` | **Columns:** `is_primary_specialty`, `created_at`.

#### `consent_templates` *(Supporting — `SCR-004`, `SCR-062`)*
- **PK:** `id UUID` | **FKs:** `clinic_id -> clinics(id) RESTRICT` *(NULL = platform-wide)*, `created_by_user_id -> users(id) RESTRICT`
- **UK:** `UNIQUE NULLS NOT DISTINCT (clinic_id, consent_type, version)`
- **Key Columns:** `consent_type`, `version VARCHAR(32)`, `title`, `title_ar`, `body_markdown`, `body_markdown_ar`, `document_hash VARCHAR(64)`, `is_active`, `is_mandatory`, `effective_from TIMESTAMPTZ`.

#### `consent_records` *(Canonical: `ConsentRecord` — Append-Only Legal Proof)*
- **PK:** `id UUID` | **FKs:** `clinic_id -> clinics(id) RESTRICT`, `patient_id -> patients(id) RESTRICT`, `signed_by_user_id -> users(id) RESTRICT`, `consent_template_id -> consent_templates(id) RESTRICT`
- **Key Columns:** `consent_type`, `policy_version VARCHAR(32)`, `accepted BOOLEAN`, `signed_at TIMESTAMPTZ`, `revoked_at TIMESTAMPTZ`, `ip_address INET`, `user_agent TEXT`, `document_hash VARCHAR(64)`.
- **Retention:** `SEC-APPEND` (trigger blocks `DELETE` and prevents mutating signed fields; only one-time `revoked_at` update permitted).

#### `user_sessions`, `auth_verification_tokens`, `data_privacy_requests` *(Supporting — `SCR-002`, `SCR-003`, `SCR-008`)*
- **`user_sessions`**: `id`, `user_id (CASCADE)`, `refresh_token_hash UNIQUE`, `device_name`, `device_os`, `device_type`, `ip_address INET`, `user_agent`, `last_active_at`, `expires_at`, `revoked_at`.
- **`auth_verification_tokens`**: `id`, `user_id (CASCADE)`, `target_contact_hash VARCHAR(64)`, `channel`, `purpose`, `code_hash VARCHAR(64)`, `attempts`, `max_attempts`, `expires_at`, `consumed_at`.
- **`data_privacy_requests`**: `id`, `user_id (RESTRICT)`, `patient_id (RESTRICT)`, `request_type` (`DataExport` | `RightToErasure`), `status` (`Requested` .. `PartiallyRetained`), `export_file_storage_key`, `export_expires_at`, `statutory_retention_note`, `requested_at`, `completed_at`, `processed_by_user_id`.

---

### 4.2 Bounded Context 2 — Scheduling (`0003_scheduling.sql`)

#### `schedule_templates` *(Canonical: `ScheduleTemplate`)*
- **PK:** `id UUID` | **FKs:** `clinic_id`, `branch_id`, `doctor_id` (all `RESTRICT`)
- **Key Columns:** `day_of_week SMALLINT (0..6)`, `start_time_local TIME`, `end_time_local TIME`, `slot_duration_minutes SMALLINT (5..240)`, `buffer_minutes SMALLINT (0..60)`, `allowed_visit_types visit_type[]`, `is_active`, `effective_from DATE`, `effective_until DATE`, `deleted_at TIMESTAMPTZ`.

#### `schedule_overrides` *(Canonical: `ScheduleOverride`)*
- **PK:** `id UUID` | **FKs:** `clinic_id`, `branch_id` *(nullable)*, `doctor_id` (all `RESTRICT`)
- **Key Columns:** `override_date DATE`, `start_time_local TIME`, `end_time_local TIME`, `is_available BOOLEAN` (`FALSE` = holiday/leave; `TRUE` = extra shift), `reason VARCHAR(255)`.

#### `rooms` *(Canonical: `Room`)*
- **PK:** `id UUID` | **FKs:** `clinic_id (RESTRICT)`, `branch_id (RESTRICT)`, `department_id (RESTRICT — composite tenant FK)`
- **Partial UK:** `(branch_id, room_number) WHERE deleted_at IS NULL`
- **Key Columns:** `room_number VARCHAR(32)`, `name`, `name_ar`, `floor`, `room_type`, `equipment_tags TEXT[]`, `operational_status room_status`, `is_active`, `deleted_at`.

#### `appointments` *(Canonical: `Appointment` — GiST Double-Booking Guarded)*
- **PK:** `id UUID` | **UK:** `appointment_number VARCHAR(32)`
- **FKs:** `clinic_id`, `branch_id`, `department_id (RESTRICT — composite tenant FK)`, `patient_id`, `doctor_id`, `room_id (RESTRICT)`, `parent_appointment_id -> appointments(id) (SET NULL)`, `booked_by_user_id`, `cancelled_by_user_id`
- **Key Columns:** `visit_type`, `status appointment_status DEFAULT 'PendingPayment'`, `scheduled_start_at TIMESTAMPTZ`, `scheduled_end_at TIMESTAMPTZ`, `buffer_end_at TIMESTAMPTZ`, `occupied_range TSTZRANGE NOT NULL` *(CHECK synced to `tstzrange(scheduled_start_at, buffer_end_at, '[)')`)*, `payment_hold_expires_at`, `checked_in_at`, `checked_out_room_at` *(`SCR-046` Receptionist check-out & free room)*, `admitted_at`, `completed_at`, `cancelled_at`, `cancellation_reason`, `is_late_cancellation BOOLEAN`, `no_show_marked_at`, `booking_channel`, `patient_notes`.
- **Mandatory GiST Constraints (`NFR-3.1`):**
  - `excl_appointments_doctor_no_overlap`: `EXCLUDE USING gist (doctor_id WITH =, occupied_range WITH &&) WHERE (status IN ('PendingPayment', 'Scheduled', 'CheckedIn', 'InProgress'))`
  - `excl_appointments_room_no_overlap`: `EXCLUDE USING gist (room_id WITH =, occupied_range WITH &&) WHERE (room_id IS NOT NULL AND checked_out_room_at IS NULL AND status IN ('PendingPayment', 'Scheduled', 'CheckedIn', 'InProgress'))`

#### `waitlist_entries` *(Canonical: `WaitlistEntry`)*
- **PK:** `id UUID` | **FKs:** `clinic_id`, `branch_id`, `patient_id`, `doctor_id` (`RESTRICT`), `booked_appointment_id -> appointments(id) (SET NULL)`
- **Key Columns:** `preferred_visit_type`, `preferred_date_from/to DATE`, `preferred_time_window`, `status waitlist_status`, `priority SMALLINT`, `notified_at`, `offer_expires_at`, `offered_slot_start_at`.

---

### 4.3 Bounded Context 3 — Consultations & Media (`0004_consultations_and_media.sql` + `follow_up_messages` in `0005`)

#### `waiting_room_entries` *(Canonical: `WaitingRoomEntry` — `Appointment 1:0..1`)*
- **PK:** `id UUID` | **UK:** `appointment_id` | **FKs:** `clinic_id`, `branch_id`, `appointment_id`, `patient_id`, `doctor_id`, `triage_ready_by_staff_id -> staff_members(id) (SET NULL)`
- **Key Columns:** `status waiting_room_status`, `queue_position INTEGER`, `estimated_wait_minutes SMALLINT`, `device_check_passed BOOLEAN`, `device_check_details JSONB`, `triage_ready_at`, `joined_at`, `admitted_at`, `left_at`.

#### `video_sessions` *(Canonical: `VideoSession` — `Appointment 1:0..1`)*
- **PK:** `id UUID` | **UKs:** `appointment_id`, `livekit_room_name VARCHAR(128)`
- **FKs:** `clinic_id`, `appointment_id`, `patient_recording_consent_id -> consent_records(id)`, `doctor_recording_consent_id -> consent_records(id)`
- **CHECK (`FR-3.5`):** `NOT recording_enabled OR (patient_recording_consent_id IS NOT NULL AND doctor_recording_consent_id IS NOT NULL)` (enforces strict two-party recording consent!).
- **Key Columns:** `livekit_room_sid`, `status video_session_status`, `recording_enabled`, `recording_storage_key TEXT` (`PHI`), `ai_scribe_enabled`, `started_at`, `ended_at`, `duration_seconds`, `abort_reason`, `network_quality_summary JSONB`.

#### `session_participants` *(Canonical: `SessionParticipant`)*
- **PK:** `id UUID` | **UK:** `(video_session_id, livekit_identity)` + partial UK `(invite_token_hash)`
- **FKs:** `clinic_id`, `video_session_id`, `user_id` *(NULL allowed for external guests on `SCR-006`)*, `invited_by_user_id`
- **Key Columns:** `participant_role`, `display_name`, `invite_token_hash VARCHAR(64)`, `invite_expires_at`, `guest_privacy_consent_accepted_at`, `livekit_identity`, `connection_mode` (`Video` | `AudioOnly`), `joined_at`, `left_at`.

#### `chat_messages` *(Canonical: `ChatMessage` — In-Call Text & File Share)*
- **PK:** `id UUID` | **FKs:** `clinic_id`, `video_session_id`, `sender_user_id`, `sender_participant_id (SET NULL)`
- **Key Columns:** `message_type`, `body_encrypted BYTEA` (`PHI-ENC`), `encryption_key_version SMALLINT`, `attachment_storage_key`, `attachment_filename`, `attachment_mime_type`, `attachment_size_bytes BIGINT`, `sent_at`.

#### `async_consultations` *(Canonical: `AsyncConsultation`)*
- **PK:** `id UUID` | **UK:** `consultation_number VARCHAR(32)` | **FKs:** `clinic_id`, `branch_id`, `department_id (RESTRICT — composite tenant FK)`, `patient_id`, `doctor_id`
- **Key Columns:** `status async_consultation_status`, `chief_complaint TEXT` (`PHI`), `symptom_description TEXT` (`PHI`), `symptom_duration`, `severity triage_severity`, `doctor_response TEXT` (`PHI`), `responded_at`, `sla_due_at`, `submitted_at`, `completed_at`.

#### `follow_up_messages` *(Supporting — `SCR-019`, `SCR-038`, `FR-7.2`)*
- **PK:** `id UUID` | **FKs:** `clinic_id`, `encounter_id -> encounters(id)`, `patient_id`, `sender_user_id`
- **Key Columns:** `sender_role user_role`, `body_encrypted BYTEA` (`PHI-ENC`), `encryption_key_version SMALLINT`, `attachment_storage_key`, `read_at`, `sent_at`.

---

### 4.4 Bounded Context 4 — EHR & Clinical Documentation (`0005_ehr_clinical.sql`)

#### `encounters` *(Canonical: `Encounter`)*
- **PK:** `id UUID` | **UK:** `encounter_number VARCHAR(32)` + partial UKs on `appointment_id` and `async_consultation_id`
- **CHECK:** `(appointment_id IS NOT NULL)::INT + (async_consultation_id IS NOT NULL)::INT = 1` *(strictly 1 origin: Appointment XOR AsyncConsultation)*.
- **FKs:** `clinic_id`, `branch_id`, `patient_id`, `doctor_id`, `appointment_id`, `async_consultation_id` (all `RESTRICT`)
- **Key Columns:** `encounter_type`, `status encounter_status`, `started_at`, `ended_at`, `follow_up_chat_expires_at`, `follow_up_message_limit SMALLINT DEFAULT 10`, `retention_until TIMESTAMPTZ DEFAULT +10 yrs` (`PHI-IMMUTABLE`).

#### `triage_intakes` *(Canonical: `TriageIntake`)*
- **PK:** `id UUID` | **UK:** `appointment_id` + partial UK `encounter_id`
- **FKs:** `clinic_id`, `appointment_id`, `encounter_id`, `patient_id`, `reviewed_by_staff_id -> staff_members(id)`, `questionnaire_id -> triage_questionnaires(id) (SET NULL)`
- **Key Columns:** `chief_complaint TEXT`, `symptom_severity triage_severity`, `questionnaire_responses JSONB`, `ai_intake_summary TEXT`, `bp_systolic`, `bp_diastolic`, `heart_rate_bpm`, `temperature_c NUMERIC(4,1)`, `respiratory_rate`, `spo2_percent`, `weight_kg NUMERIC(5,2)`, `height_cm NUMERIC(5,1)`, `vitals_source` (`PatientSelfReported` | `NurseVerified`), `urgent_flag BOOLEAN`, `urgent_notes`, `submitted_at`, `reviewed_at` (`PHI`).

#### `clinical_notes` *(Canonical: `ClinicalNote` — Immutable Once Signed)*
- **PK:** `id UUID` | **Partial UK:** `ai_transcript_id WHERE ai_transcript_id IS NOT NULL` (`AITranscript 1:0..1 ClinicalNote`)
- **FKs:** `clinic_id`, `encounter_id`, `patient_id`, `author_doctor_id`, `template_id -> clinical_note_templates(id) (SET NULL)`, `ai_transcript_id -> ai_transcripts(id) (RESTRICT — attached in 0008)`, `signed_by_doctor_id -> doctors(id)`
- **Key Columns:** `note_type VARCHAR(40) DEFAULT 'SOAP'`, `subjective`, `objective`, `assessment`, `plan`, `structured_fields JSONB`, `ai_draft_applied BOOLEAN`, `signed_at TIMESTAMPTZ`, `signature_hash VARCHAR(64)`, `content_sha256 VARCHAR(64)`, `retention_until TIMESTAMPTZ` (`PHI-IMMUTABLE`).

#### `note_amendments` *(Canonical: `NoteAmendment` — Strictly Append-Only)*
- **PK:** `id UUID` | **UK:** `(clinical_note_id, amendment_sequence)`
- **FKs:** `clinic_id`, `clinical_note_id -> clinical_notes(id) RESTRICT`, `author_doctor_id -> doctors(id) RESTRICT`
- **Key Columns:** `amendment_sequence INTEGER`, `section_amended`, `reason TEXT NOT NULL`, `amendment_text TEXT NOT NULL`, `signature_hash VARCHAR(64) NOT NULL`, `signed_at TIMESTAMPTZ` (`PHI-IMMUTABLE`).

#### `diagnoses`, `allergies`, `medical_attachments`, `referrals`, `care_plans` *(Canonical)*
- **`diagnoses`**: `id`, `clinic_id`, `encounter_id`, `patient_id`, `doctor_id`, `icd10_code VARCHAR(16)`, `icd10_description TEXT`, `diagnosis_type`, `clinical_status`, `onset_date`, `notes` (`PHI`).
- **`allergies`**: `id`, `patient_id`, `recorded_by_user_id`, `allergen_name`, `allergen_type`, `rxnorm_or_atc_code VARCHAR(32)` *(CDS matching)*, `reaction`, `severity`, `status`, `onset_date`, `verified_by_doctor_id` (`PHI` — cross-clinic safety baseline).
- **`medical_attachments`**: `id`, `clinic_id (nullable)`, `patient_id`, `encounter_id (nullable)`, `async_consultation_id (nullable)`, `triage_intake_id (nullable)`, `uploaded_by_user_id`, `category`, `file_name`, `mime_type`, `file_size_bytes BIGINT`, `storage_key TEXT` *(private S3)*, `sha256_checksum`, `ocr_status`, `ocr_extracted_data JSONB`, `retention_until` (`PHI`).
- **`referrals`**: `id`, `clinic_id`, `encounter_id`, `patient_id`, `referring_doctor_id`, `referral_type` (`Internal` | `External`), `target_department_id`, `target_doctor_id`, `external_specialist_name/facility_name/contact_info`, `urgency`, `clinical_summary`, `reason_for_referral`, `status` (CHECK enforces target consistency).
- **`care_plans`**: `id`, `clinic_id`, `encounter_id UNIQUE`, `patient_id`, `doctor_id`, `assigned_nurse_staff_id`, `title`, `goals JSONB`, `lifestyle_instructions`, `medication_adherence_schedule JSONB`, `education_handouts JSONB`, `follow_up_due_date DATE`, `status`.

#### `clinical_note_templates`, `triage_questionnaires`, `care_plan_tasks` *(Supporting — `SCR-059`, `SCR-043`, `SCR-021`)*
- **`clinical_note_templates`**: `id`, `clinic_id (nullable)`, `department_id`, `name`, `name_ar`, `specialty_code`, `template_schema JSONB`, `default_soap_sections JSONB`, `is_active`, `deleted_at`, `created_by_user_id`.
- **`triage_questionnaires`**: `id`, `clinic_id (nullable)`, `department_id`, `name`, `name_ar`, `version`, `questions_schema JSONB`, `is_active`, `deleted_at`.
- **`care_plan_tasks`**: `id`, `clinic_id`, `care_plan_id (CASCADE)`, `patient_id`, `assigned_staff_id (SET NULL)`, `task_type`, `title`, `instructions`, `due_at TIMESTAMPTZ`, `status`, `completed_at`, `outcome_notes`.

---

### 4.5 Bounded Context 5 — Prescriptions & Diagnostics (`0006_prescriptions_and_diagnostics.sql`)

#### `formulary_drugs` *(Canonical: `FormularyDrug`)*
- **PK:** `id UUID` | **FK:** `clinic_id -> clinics(id) RESTRICT` *(NULL = global platform formulary)*
- **Key Columns:** `generic_name`, `brand_name`, `brand_name_ar`, `active_ingredients TEXT[]`, `rxnorm_code`, `atc_code`, `sfda_code`, `strength`, `dosage_form`, `route`, `drug_class`, `allergy_cross_reactivity_classes TEXT[]`, `interaction_codes JSONB`, `is_controlled_substance BOOLEAN`, `is_active`.

#### `prescriptions` *(Canonical: `Prescription`)*
- **PK:** `id UUID` | **UKs:** `prescription_number VARCHAR(32)`, partial `qr_verification_hash VARCHAR(64)`
- **FKs:** `clinic_id`, `encounter_id`, `patient_id`, `doctor_id`, `replaces_prescription_id -> prescriptions(id)`, `revoked_by_doctor_id -> doctors(id)`
- **Key Columns:** `status prescription_status DEFAULT 'Draft'`, `qr_verification_hash`, `pdf_storage_key`, `digital_signature_hash`, `signed_at`, `expires_at DATE`, `selected_pharmacy_name/external_id`, `dispensed_at`, `dispensed_by_pharmacy_ref`, `revoked_at`, `revocation_reason`, `cds_override_logged`, `cds_override_reason`, `retention_until` (`PHI-IMMUTABLE`).

#### `prescription_items` *(Canonical: `PrescriptionItem`)*
- **PK:** `id UUID` | **FKs:** `clinic_id`, `prescription_id (CASCADE — blocked once not Draft)`, `formulary_drug_id (RESTRICT)`
- **Key Columns:** `drug_name_snapshot`, `strength_snapshot`, `dosage_form_snapshot`, `dosage_instruction`, `frequency`, `duration_days SMALLINT`, `quantity NUMERIC(8,2)`, `refills_allowed SMALLINT`, `special_instructions`, `cds_alerts_detected JSONB`, `cds_override_reason`.

#### `lab_orders` & `lab_results` *(Canonical: `LabOrder`, `LabResult`)*
- **`lab_orders`**: `id`, `clinic_id`, `encounter_id`, `patient_id`, `doctor_id`, `order_number UNIQUE`, `order_category`, `test_code`, `test_name`, `priority`, `status lab_order_status`, `clinical_indication`, `fasting_required`, `external_lab_name/order_ref`, `sample_collected_at`, `result_received_at`, `reviewed_at`, `reviewed_by_doctor_id`, `cancelled_at`, `cancellation_reason`.
- **`lab_results`**: `id`, `clinic_id`, `lab_order_id`, `patient_id`, `attachment_id -> medical_attachments(id) (SET NULL)`, `biomarker_code`, `biomarker_name`, `value_numeric NUMERIC(14,4)`, `value_text`, `unit`, `reference_range_low/high NUMERIC(14,4)`, `reference_range_text`, `abnormal_flag lab_abnormal_flag`, `is_abnormal BOOLEAN` *(CHECK-synced with `abnormal_flag`)*, `extracted_by_ai_ocr`, `ocr_confidence NUMERIC(4,3)`, `observed_at`.

---

### 4.6 Bounded Context 6 — Billing & Insurance (`0007_billing_and_insurance.sql`)

#### `service_pricings`, `subscription_plans`, `patient_subscriptions` *(M:N)*, `promo_codes`, `saved_payment_methods`
- **`service_pricings`**: `id`, `clinic_id`, `branch_id`, `department_id`, `doctor_id`, `service_code`, `service_name/_ar`, `visit_type`, `unit_price NUMERIC(12,2)`, `currency`, `vat_category`, `default_vat_rate NUMERIC(5,2) IN (0.00, 15.00)`, `is_active`, `effective_from/until`, `deleted_at`.
- **`subscription_plans`**: `id`, `clinic_id`, `code` (`UK (clinic_id, code)`), `name/_ar`, `description/_ar`, `plan_type`, `price NUMERIC(12,2)`, `currency`, `billing_interval_days`, `included_visits_count`, `included_visit_types visit_type[]`, `vat_rate`, `is_active`.
- **`patient_subscriptions` *(Explicit M:N)***: `id`, `clinic_id`, `patient_id`, `subscription_plan_id`, `status`, `remaining_visits`, `current_period_start/end`, `auto_renew`, `cancelled_at`.
- **`promo_codes`**: `id`, `clinic_id`, `code CITEXT` *(partial UK)*, `discount_type`, `discount_value`, `max_uses`, `current_uses`, `valid_from/until`, `is_active`, `deleted_at`.
- **`saved_payment_methods`**: `id`, `patient_id`, `gateway_provider`, `gateway_token_encrypted BYTEA` (`PII-ENC`), `encryption_key_version`, `method_type`, `card_brand`, `last4 CHAR(4)`, `exp_month/year`, `cardholder_name`, `is_default`, `is_active`.

#### `invoices` & `invoice_items` *(Canonical: `Invoice`, `InvoiceItem` — ZATCA Phase 2 + Idempotent)*
- **`invoices`**: `id`, `clinic_id`, `branch_id`, `patient_id`, `appointment_id` *(partial UK for tax invoices)*, `async_consultation_id` *(partial UK for tax invoices)*, `subscription_plan_id`, `patient_subscription_id`, `promo_code_id`, `credit_note_for_invoice_id -> invoices(id) (RESTRICT)` *(ZATCA Credit/Debit Note link)*, `invoice_type` (`TaxInvoice` | `SimplifiedTaxInvoice` | `CreditNote` | `DebitNote`), `invoice_number UNIQUE`, `idempotency_key VARCHAR(128) UNIQUE NOT NULL`, `status invoice_status`, `currency`, `subtotal_amount`, `discount_amount` *(CHECK `<= subtotal_amount`)*, `taxable_amount` *(CHECK `= ROUND(subtotal_amount - discount_amount, 2)`)*, `vat_rate_applied NUMERIC(5,2)` *(`0.00` | `15.00` | `NULL` for mixed-rate)*, `vat_amount`, `total_amount` *(CHECK `= ROUND(taxable_amount + vat_amount, 2)`)*, `insurance_covered_amount`, `patient_responsibility_amount` *(CHECK sum `= total_amount` once issued)*, `amount_paid`, `amount_refunded` *(CHECK `<= amount_paid`)*, `zatca_invoice_uuid UNIQUE`, `zatca_invoice_hash`, `zatca_qr_tlv_base64`, `zatca_clearance_status`, `zatca_reported_at`, `pdf_storage_key`, `issued_at`, `due_at`, `paid_at`, `voided_at`, `void_reason`, `retention_until (+7 yrs)` (`FIN-IMMUTABLE`; locked once `status <> 'Draft'`).
- **`invoice_items`**: `id`, `clinic_id`, `invoice_id (CASCADE — blocked once parent Invoice <> 'Draft')`, `service_pricing_id (SET NULL)`, `item_type`, `cpt_code`, `description/_ar`, `quantity NUMERIC(10,2)`, `unit_price NUMERIC(12,2)`, `vat_rate IN (0.00, 15.00)`, `vat_amount`, `line_total` *(CHECK `= ROUND((quantity * unit_price) + vat_amount, 2)`)*, composite FK `(clinic_id, invoice_id)`.

#### `payments` & `payment_webhook_events` *(Idempotent Gateway Ledger)*
- **`payments`**: `id`, `clinic_id`, `invoice_id`, `patient_id`, `saved_payment_method_id`, `parent_payment_id` *(required for `Refund`)*, `idempotency_key VARCHAR(128) UNIQUE NOT NULL`, `payment_type`, `payment_method`, `gateway_provider`, `gateway_transaction_id` *(partial UK)*, `amount NUMERIC(12,2) > 0`, `currency`, `status`, `failure_code/message`, `refund_reason`, `processed_at`.
- **`payment_webhook_events`**: `id`, `clinic_id`, `gateway_provider`, `gateway_event_id` *(UK `(gateway_provider, gateway_event_id)`)*, `idempotency_key UNIQUE`, `event_type`, `payload JSONB`, `processing_status`, `related_payment_id`, `error_message`, `received_at`, `processed_at`.

#### `insurance_policies`, `insurance_claims` & `doctor_payouts`
- **`insurance_policies`**: `id`, `patient_id`, `insurer_name`, `insurer_code`, `policy_number_encrypted BYTEA` (`PII-ENC`), `policy_number_hash`, `member_id_encrypted BYTEA` (`PII-ENC`), `member_id_hash`, `encryption_key_version`, `plan_tier`, `copay_amount`, `copay_percent`, `annual_deductible`, `deductible_met`, `coverage_start/end_date`, `eligibility_status`, `eligibility_verified_at/by_staff_id`, `card_front/back_storage_key`, `is_primary`, `is_active`.
- **`insurance_claims`**: `id`, `clinic_id`, `invoice_id UNIQUE`, `insurance_policy_id`, `patient_id`, `submitted_by_staff_id`, `claim_number UNIQUE`, `external_claim_ref`, `cpt_codes TEXT[]`, `icd10_codes TEXT[]`, `claimed_amount`, `approved_amount`, `patient_balance_transferred`, `status insurance_claim_status` (`Submitted` | `Approved` | `Denied` | `Appealed`), `denial_reason_code/text`, `appeal_notes`, `appealed_at`, `eob_document_storage_key`, `submitted_at`, `adjudicated_at`.
- **`doctor_payouts`** *(Hybrid `1 : 0..N`)*: `id`, `clinic_id`, `doctor_id`, `payout_batch_number UNIQUE`, `period_start/end_date` *(UK `(clinic_id, doctor_id, period_start_date, period_end_date)`)*, `completed_encounters_count`, `gross_consultation_revenue`, `commission_rate_percent (0,100]`, `clinic_share_amount`, `doctor_net_payout` *(CHECK `clinic_share + doctor_net = gross`)*, `currency`, `status payout_status`, `approved_by_staff_id`, `approved_at`, `transferred_at`, `bank_transfer_reference`, `statement_pdf_storage_key`.

---

### 4.7 Bounded Context 7 — Engagement, AI & Compliance (`0008_engagement_ai_and_compliance.sql`)

#### `notifications`, `reviews`, `ai_transcripts`
- **`notifications`**: `id`, `clinic_id (nullable)`, `user_id`, `channel`, `category`, `priority`, `title/_ar`, `body/_ar`, `deep_link_path`, `reference_entity_type/id`, `delivery_status`, `provider_message_id`, `scheduled_for`, `sent_at`, `read_at`.
- **`reviews`**: `id`, `clinic_id`, `encounter_id UNIQUE`, `patient_id`, `doctor_id`, `rating SMALLINT (1..5)`, `comment`, `is_anonymous`, `is_published` *(triggers live doctor average rating roll-up)*.
- **`ai_transcripts`**: `id`, `clinic_id`, `video_session_id UNIQUE`, `patient_consent_id NOT NULL`, `doctor_consent_id NOT NULL`, `language_detected`, `transcript_encrypted BYTEA` (`PHI-ENC`), `encryption_key_version`, `draft_soap_json JSONB`, `status ai_transcript_status`, `model_version`, `retention_until (+10 yrs)`.

#### `audit_logs` *(Canonical: `AuditLog` — Monthly Declarative Partitioned & Strictly Append-Only)*
- **Partitioning:** `PARTITION BY RANGE (created_at)` with `ensure_audit_log_partition(DATE)` helper + initial monthly partitions (`2026_12`–`2027_12`) + `audit_logs_default`.
- **Composite PK:** `(id, created_at)`
- **Key Columns:** `clinic_id`, `actor_user_id`, `actor_role VARCHAR(40)`, `action audit_action`, `severity audit_severity`, `target_entity_type`, `target_entity_id UUID`, `patient_id UUID` *(no `CASCADE` FK so HIPAA/PDPL accounting of disclosures survives anonymization)*, `ip_address INET`, `user_agent`, `request_id UUID`, `http_method`, `http_path`, `outcome`, `metadata JSONB`.
- **Immutability:** `trg_audit_logs_append_only` (`BEFORE UPDATE OR DELETE`) automatically propagated to every child partition (`SEC-APPEND`).

#### `break_glass_events` *(Canonical: `BreakGlassEvent` — `1:1` Mandatory Critical Audit)*
- **PK:** `id UUID` | **FKs:** `clinic_id`, `clinician_user_id -> users(id)`, `patient_id -> patients(id)`, `(audit_log_id, audit_log_created_at) -> audit_logs(id, created_at) RESTRICT`
- **UK:** `UNIQUE (audit_log_id, audit_log_created_at)` *(enforces exact `1:1` cardinality)*
- **Key Columns:** `clinical_justification TEXT CHECK (length(trim(...)) >= 15)`, `granted_at`, `expires_at` *(CHECK `> granted_at` — drives `SCR-037B` red countdown banner)*, `revoked_early_at`, `admin_review_status`, `reviewed_by_admin_user_id`, `reviewed_at`, `admin_review_notes`.

---

## 5. Mandatory PostgreSQL Invariants & Security Matrix (`0009` & `0011`)

| Requirement | Enforced Object | Database-Level Guarantee |
| --- | --- | --- |
| **NFR-3.1 Double-Booking Prevention** | `excl_appointments_doctor_no_overlap` & `excl_appointments_room_no_overlap` | PostgreSQL `btree_gist` exclusion constraints atomically reject overlapping `TSTZRANGE` `[scheduled_start_at, buffer_end_at)` intervals per `doctor_id` AND per physical `room_id` (when assigned and not checked out) across active statuses (`PendingPayment`, `Scheduled`, `CheckedIn`, `InProgress`). |
| **FR-4.3 Immutable Clinical Notes** | `trg_01_clinical_notes_immutable`, `trg_01_note_amendments_append_only` | Blocks `UPDATE`/`DELETE` once `clinical_notes.signed_at IS NOT NULL`; requires `signed_by_doctor_id`, `signature_hash`, `content_sha256` on sign-off; enforces strictly append-only `note_amendments` linked only to signed notes + `REVOKE UPDATE, DELETE` from `app_runtime`. |
| **FR-5.1–5.2 Signed eRx Lock & QR** | `trg_01_prescriptions_lifecycle_lock`, `trg_01_prescription_items_lock` | Blocks signing empty prescriptions (`< 1` item); locks clinical/signature fields and blocks all `prescription_items` writes once `status <> 'Draft'`; allows only `Draft -> Signed -> Dispensed | Revoked` with mandatory `revocation_reason` and unique `qr_verification_hash`. `verify_prescription_by_qr()` exposes minimal-PHI verification for `SCR-005`. |
| **NFR-2.2 & NFR-1.3 Audit & Break-Glass** | `trg_01_audit_logs_append_only`, `trg_01_break_glass_invariants` (`SECURITY DEFINER`) | `audit_logs` rejects all `UPDATE`/`DELETE` across all partitions + `REVOKE UPDATE, DELETE` from `app_runtime`. `break_glass_events` blocks non-clinician roles (Doctor/Nurse only), verifies `1:1` Critical `BreakGlassOverride` audit row cleanly under RLS, and locks incident evidence against tampering. |
| **FR-6.5 & NFR-3.2 Billing, ZATCA & Hybrid Payouts** | `UNIQUE idempotency_key`, `trg_01_invoices_lifecycle_and_lock`, `trg_01_invoice_items_lock`, `trg_01_payments_ledger_lock`, `trg_01_doctor_payouts_hybrid_guard` | Guarantees idempotent invoice/payment/webhook processing; locks issued invoices, items & captured payments (requiring linked `CreditNote` for post-clearance adjustments); enforces ZATCA `0%`/`15%`/mixed VAT math; blocks `doctor_payouts` inserts whenever `doctors.compensation_model = 'Salaried'`. |
| **FR-1.3, FR-2.7, FR-3.5, FR-7.2 Clinical & Identity Guards** | `trg_01_appointments_doctor_eligibility`, `trg_01_video_sessions_recording_consent`, `trg_01_ai_transcripts_consent`, `trg_01_patients_guardian_depth`, `trg_01_doctors_role_sync`, `trg_01_staff_members_role_sync`, `trg_01_follow_up_messages_limits` | Prevents booking unverified/expired-license doctors; verifies two distinct, active, accepted `SessionRecording`/`AIScribe` consents; enforces max dependent depth 1, user-role profile sync, and post-visit follow-up chat time/message limits. |
| **AD-2 Multi-Tenant RLS & Roles** | `0011_row_level_security.sql` (`app_runtime` `NOBYPASSRLS` + composite FKs) | `ENABLE ROW LEVEL SECURITY` on all tenant & PHI tables; composite `(clinic_id, id)` FKs prevent cross-tenant FK mixing; catalog discovery open for `SCR-011`/`SCR-012`; PHI tables (`patients`, `allergies`, `insurance_policies`) strictly care-relationship or Break-Glass scoped; `SECURITY DEFINER` triggers pinned to `pg_catalog, public`. |
| **NFR-2.3 GDPR/PDPL Anonymization** | `patient_anonymize_pii()` (`SECURITY DEFINER`) | Irreversibly scrubs `patients`, `users`, and `insurance_policies` PII/cards, deletes `saved_payment_methods`, `user_sessions`, and `auth_verification_tokens`, marks `data_privacy_requests = 'PartiallyRetained'`, and writes an immutable `ErasureCompleted` audit entry while keeping statutory signed EHR, ZATCA invoices, and audit logs intact. |

---

## 6. Query-Mapped Indexing Strategy (`0010_indexes.sql`)

| Flow | Hot Query Pattern | Index Name & Type |
| --- | --- | --- |
| **Flow 1** | Active device revocation (`SCR-008`), OTP verification (`SCR-002`), latest active consent (`SCR-004`), patient search (`SCR-037`/`SCR-048`) | `idx_user_sessions_user_active` *(Partial B-Tree)*, `idx_auth_tokens_lookup` *(Partial B-Tree)*, `idx_consent_records_patient_type_latest` *(Partial B-Tree)*, `idx_patients_name_trgm` *(GIN `pg_trgm`)* |
| **Flow 2** | Verified doctor discovery by rating/language (`SCR-011`), slot computation (`SCR-012`), master calendar (`SCR-044`), payment-hold timeout sweeper, waitlist backfill (`SCR-047`) | `idx_doctors_discovery` *(Partial Composite)*, `idx_doctors_languages_gin` *(GIN Array)*, `idx_schedule_templates_doctor_branch_day` *(Partial)*, `idx_appointments_branch_calendar`, `idx_appointments_pending_payment_timeout` *(Partial)*, `idx_waitlist_active_match` *(Partial)*, plus `excl_appointments_*` *(GiST)* |
| **Flow 3** | Nurse 3-column triage Kanban (`SCR-041`), Doctor waiting room queue (`SCR-030`), in-call chat timeline (`SCR-017`/`SCR-031`), Async SLA queue (`SCR-035`) | `idx_waiting_room_branch_active` *(Partial)*, `idx_waiting_room_doctor_active` *(Partial)*, `idx_chat_messages_session_timeline`, `idx_async_consultations_doctor_queue` *(Partial)*, `idx_follow_up_messages_encounter_time` |
| **Flow 4** | ReBAC care-relationship check (`NFR-1.2`), patient longitudinal timeline (`SCR-020`/`SCR-037B`), active drug-allergy CDS (`FR-4.5`), formulary autocomplete (`SCR-033`), urgent abnormal lab inbox (`SCR-028`/`SCR-034`) | `idx_encounters_doctor_patient_rebac`, `idx_appointments_doctor_patient_rebac`, `idx_encounters_patient_timeline`, `idx_allergies_patient_active` *(Partial)*, `idx_formulary_drugs_name_trgm` *(GIN `pg_trgm`)*, `idx_formulary_drugs_allergy_classes_gin` *(GIN Array)*, `idx_lab_orders_doctor_pending_review` *(Partial)*, `idx_lab_results_patient_abnormal` *(Partial)* |
| **Flow 5** | Dynamic fee resolution (`SCR-013`/`SCR-054`), billing ledger & ZATCA clearance queue (`SCR-049`/`SCR-053`), insurance claim workflow (`SCR-052`), consultant payout batches (`SCR-039`/`SCR-053`) | `idx_service_pricings_lookup` *(Partial)*, `idx_invoices_clinic_status_issued`, `idx_invoices_zatca_pending` *(Partial)*, `idx_insurance_claims_clinic_status`, `idx_doctor_payouts_clinic_status` |
| **Flow 6** | License expiry daily auto-suspend (`SCR-057`), unread notification feed (`SCR-009`), Admin PHI AuditLog explorer (`SCR-060`), Break-Glass review queue (`SCR-061`) | `idx_doctors_license_expiry` *(Partial)*, `idx_notifications_user_unread` *(Partial)*, `idx_audit_logs_clinic_created`, `idx_audit_logs_patient_created`, `idx_audit_logs_metadata_gin` *(GIN `jsonb_path_ops`)*, `idx_break_glass_clinic_pending_review` |

---

## 7. Complete 63-Screen Traceability Matrix (`SCR-001`–`SCR-062` + `SCR-037B`)

Every UI field, status badge, and operational modal across Phases 3 & 4 is verified against concrete PostgreSQL tables and columns:

| Screen ID | Screen Name | Backing Tables & Verified Columns |
| --- | --- | --- |
| `SCR-001` | Sign In & SSO | `users` (`email`, `phone`, `password_hash`, `sso_provider`, `sso_subject_id`, `failed_login_attempts`, `locked_until`, `account_status`), `user_sessions` |
| `SCR-002` | Sign Up, OTP & MFA | `users` (`mfa_enabled`, `mfa_secret_encrypted`, `mfa_backup_codes_encrypted`), `auth_verification_tokens` (`code_hash`, `attempts`, `max_attempts`, `expires_at`) |
| `SCR-003` | Password Reset | `auth_verification_tokens` (`purpose='PasswordReset'`, `expires_at`, `consumed_at`), `users` (`password_hash`) |
| `SCR-004` | Digital Consent Gate | `consent_templates` (`consent_type`, `version`, `title/_ar`, `body_markdown/_ar`, `is_mandatory`), `consent_records` (`policy_version`, `accepted`, `signed_at`, `document_hash`) |
| `SCR-005` | Public eRx QR Verification | `verify_prescription_by_qr()` -> `prescriptions` (`qr_verification_hash`, `status`, `signed_at`, `dispensed_at`, `revoked_at`, `revocation_reason`), `doctors`, `clinics` |
| `SCR-006` | Guest / Multi-Party Join | `session_participants` (`invite_token_hash`, `invite_expires_at`, `participant_role`, `display_name`, `guest_privacy_consent_accepted_at`, `connection_mode`), `video_sessions` |
| `SCR-007` | 403 Forbidden & Break-Glass | `audit_logs` (`action='ReBACDenied403' | 'BreakGlassOverride'`, `severity='Critical'`), `break_glass_events` (`clinician_user_id`, `patient_id`, `clinical_justification`, `expires_at`) |
| `SCR-008` | Account Settings, MFA & Privacy | `users` (`preferred_locale`, `preferred_timezone`, `theme_preference`, `notification_preferences`, `mfa_enabled`), `user_sessions` (`device_name/os`, `last_active_at`, `revoked_at`), `consent_records`, `data_privacy_requests` (`request_type`, `status`, `export_file_storage_key`) |
| `SCR-009` | Global Notification Center | `notifications` (`channel`, `category`, `priority`, `title/_ar`, `body/_ar`, `deep_link_path`, `delivery_status`, `read_at`) |
| `SCR-010` | Patient Dashboard | `appointments` (`status`, `scheduled_start_at`, `visit_type`), `triage_intakes`, `invoices` (`status`, `total_amount`), `prescriptions`, `notifications` |
| `SCR-011` | Doctor Discovery & Search | `doctors` (`verification_status='Approved'`, `languages`, `average_rating`, `review_count`), `departments`, `branches`, `clinic_doctors`, `department_doctors`, `service_pricings` |
| `SCR-012` | Doctor Profile & Slot Picker | `doctors` (`bio/_ar`, `years_of_experience`), `reviews`, `schedule_templates`, `schedule_overrides`, `appointments` (`occupied_range`), `waitlist_entries` |
| `SCR-013` | Booking Checkout & Payment | `appointments` (`PendingPayment`, `payment_hold_expires_at`), `service_pricings`, `promo_codes`, `patient_subscriptions`, `insurance_policies`, `saved_payment_methods`, `invoices` (`vat_rate_applied`, `vat_amount`), `payments` |
| `SCR-014` | My Appointments & Policies | `appointments` (`status`, `scheduled_start_at`, `is_late_cancellation`, `cancellation_reason`), `clinics` (`cancellation_free_window_hours`, `late_cancel_fee_percent`), `branches`, `rooms` |
| `SCR-015` | Pre-Visit Triage & Device Check | `triage_questionnaires`, `triage_intakes` (`chief_complaint`, `symptom_severity`, `questionnaire_responses`, vitals), `medical_attachments`, `waiting_room_entries` (`device_check_passed`, `device_check_details`) |
| `SCR-016` | Virtual Waiting Room | `waiting_room_entries` (`status`, `queue_position`, `estimated_wait_minutes`, `triage_ready_at`, `left_at`), `appointments` |
| `SCR-017` | Live Video Room — Patient | `video_sessions` (`livekit_room_name`, `status`, `recording_enabled`, `patient_recording_consent_id`, `abort_reason`), `session_participants`, `chat_messages`, `consent_records` |
| `SCR-018` | Async E-Visit Submission | `async_consultations` (`status`, `chief_complaint`, `symptom_description`, `severity`, `doctor_response`, `responded_at`), `medical_attachments` |
| `SCR-019` | Post-Visit Follow-Up & Review | `encounters` (`follow_up_chat_expires_at`, `follow_up_message_limit`), `follow_up_messages`, `reviews` (`rating`, `comment`, `is_anonymous`) |
| `SCR-020` | Longitudinal EHR Timeline | `encounters`, `clinical_notes` (`signed_at`), `note_amendments`, `diagnoses` (`icd10_code`), `allergies`, `referrals`, `medical_attachments` |
| `SCR-021` | CarePlan, Reminders & Handouts | `care_plans` (`goals`, `lifestyle_instructions`, `medication_adherence_schedule`, `education_handouts`, `follow_up_due_date`), `care_plan_tasks` |
| `SCR-022` | E-Prescriptions & PDF/QR | `prescriptions` (`prescription_number`, `status`, `qr_verification_hash`, `pdf_storage_key`, `selected_pharmacy_name`), `prescription_items` |
| `SCR-023` | Lab Orders, Results & Upload | `lab_orders` (`order_number`, `status`, `fasting_required`), `lab_results` (`biomarker_name`, `value_numeric`, `reference_range_low/high`, `abnormal_flag`), `medical_attachments` (`ocr_status`, `ocr_extracted_data`) |
| `SCR-024` | Billing, Invoices & VAT Receipts | `invoices` (`invoice_number`, `status`, `vat_rate_applied`, `vat_amount`, `zatca_qr_tlv_base64`, `pdf_storage_key`), `invoice_items`, `payments`, `insurance_claims` (`eob_document_storage_key`) |
| `SCR-025` | Insurance, Cards & Subscriptions | `insurance_policies` (`insurer_name`, `policy_number_encrypted`, `copay_amount`, `eligibility_status`), `saved_payment_methods` (`card_brand`, `last4`, `is_default`), `patient_subscriptions`, `subscription_plans` |
| `SCR-026` | Health Profile & Baseline | `patients` (`date_of_birth`, `biological_sex`, `blood_type`, `national_id_encrypted`, `address_encrypted`, `emergency_contact_*`, `chronic_conditions`, `surgical_history`, `family_history`, `immunizations`), `allergies`, `users` |
| `SCR-027` | Family & Dependent Profiles | `patients` (`guardian_patient_id`, `guardian_relationship`), `allergies`, `consent_records` (`GuardianConsent`), `insurance_policies` |
| `SCR-028` | Doctor Dashboard & Queue | `appointments`, `waiting_room_entries`, `lab_results` (`is_abnormal`), `doctors` (`license_expires_at`, `verification_status`) |
| `SCR-029` | Schedule Templates & Overrides | `schedule_templates` (`day_of_week`, `start/end_time_local`, `slot_duration_minutes`, `buffer_minutes`, `allowed_visit_types`), `schedule_overrides` |
| `SCR-030` | Waiting Room & Admit Drawer | `waiting_room_entries`, `triage_intakes` (`ai_intake_summary`, `urgent_flag`, vitals), `appointments` (`CheckedIn -> InProgress | NoShow`), `video_sessions` |
| `SCR-031` | Live Consultation Split-Workspace | `video_sessions`, `session_participants` *(Multi-Party Invite)*, `chat_messages`, `ai_transcripts` (`draft_soap_json`, `status`), `clinical_notes`, `diagnoses`, `allergies`, `encounters` |
| `SCR-032` | ClinicalNote Sign-Off & Amend | `clinical_notes` (`signed_at`, `signed_by_doctor_id`, `signature_hash`, `content_sha256`), `note_amendments` (`amendment_sequence`, `section_amended`, `reason`, `amendment_text`) |
| `SCR-033` | E-Prescription Authoring & CDS | `formulary_drugs` (`allergy_cross_reactivity_classes`, `interaction_codes`), `allergies`, `prescriptions` (`cds_override_logged/reason`, `revocation_reason`, `replaces_prescription_id`), `prescription_items` |
| `SCR-034` | LabOrder & LabResult Review | `lab_orders` (`status`, `priority`, `reviewed_by_doctor_id`), `lab_results` (`abnormal_flag`, `extracted_by_ai_ocr`, `ocr_confidence`) |
| `SCR-035` | Async E-Visit Review Queue | `async_consultations` (`status`, `sla_due_at`, `doctor_response`), `encounters`, `medical_attachments` |
| `SCR-036` | CarePlan & Referral Drawer | `care_plans`, `care_plan_tasks`, `referrals` (`referral_type`, `target_department_id`, `external_facility_name`, `urgency`), `appointments` (`parent_appointment_id`) |
| `SCR-037` | Patient Directory (ReBAC) | `patients`, `encounters` (`doctor_id, patient_id`), `appointments` (`doctor_id, patient_id`), `break_glass_events` |
| `SCR-037B` | Patient Longitudinal Chart | `patients`, `encounters`, `clinical_notes`, `note_amendments`, `allergies`, `prescriptions`, `prescription_items`, `lab_orders`, `lab_results`, `medical_attachments`, `break_glass_events` (`expires_at` red banner) |
| `SCR-038` | Post-Visit Follow-Up Inbox | `encounters` (`follow_up_chat_expires_at`), `follow_up_messages` (`read_at`, `body_encrypted`) |
| `SCR-039` | Activity & Payout Statements | `doctors` (`compensation_model`, `commission_rate_percent`), `encounters` *(monthly volume)*, `doctor_payouts` (`period_*`, `gross_consultation_revenue`, `doctor_net_payout`, `statement_pdf_storage_key`) |
| `SCR-040` | Doctor Profile & Credentials | `doctors` (`license_number`, `license_document_storage_key`, `specialty_certificates`, `license_expires_at`, `verification_status`, `digital_signature_storage_key`, `is_available_now`), `users` |
| `SCR-041` | Nurse Triage Readiness Board | `waiting_room_entries` (`status` -> Kanban tabs), `triage_intakes` (`ai_intake_summary`, `urgent_flag`) |
| `SCR-042` | TriageIntake & Vitals Editor | `triage_intakes` (`bp_systolic/diastolic`, `heart_rate_bpm`, `temperature_c`, `respiratory_rate`, `spo2_percent`, `weight_kg`, `height_cm`, `vitals_source='NurseVerified'`, `reviewed_by_staff_id`), `allergies`, `waiting_room_entries` |
| `SCR-043` | CarePlan Follow-Up Tasks | `care_plan_tasks` (`assigned_staff_id`, `task_type`, `due_at`, `status`, `outcome_notes`), `care_plans` |
| `SCR-044` | Multi-Doctor Master Calendar | `appointments` (`branch_id`, `doctor_id`, `room_id`, `occupied_range`), `schedule_templates`, `schedule_overrides`, `rooms` |
| `SCR-045` | Phone / Walk-In Booking | `patients`, `appointments` (`booking_channel='ReceptionistPhone'|'WalkIn'`), `invoices`, `notifications` |
| `SCR-046` | In-Clinic Check-In & Room Board | `rooms` (`operational_status`, `room_number`), `appointments` (`room_id`, `checked_in_at`, `checked_out_room_at`, `no_show_marked_at`), `waiting_room_entries` |
| `SCR-047` | Waitlist & Cancellation Manager | `waitlist_entries` (`status`, `priority`, `offered_slot_start_at`, `offer_expires_at`, `booked_appointment_id`), `appointments` |
| `SCR-048` | Quick Patient Registration | `patients` (`mrn`, demographics, `national_id_encrypted`), `consent_records` |
| `SCR-049` | Invoices & Payment Ledger | `invoices` (`status`, `idempotency_key`, `total_amount`, `amount_paid`), `invoice_items`, `payments` (`idempotency_key`, `gateway_transaction_id`, `status`) |
| `SCR-050` | Payment Failure, Refund & Void | `payments` (`payment_type='Refund'`, `parent_payment_id`, `failure_code/message`, `refund_reason`), `payment_webhook_events`, `invoices` (`voided_at`, `void_reason`), `invoice_items` (`LateCancelFee`/`NoShowFee`) |
| `SCR-051` | Insurance Eligibility Check | `insurance_policies` (`eligibility_status`, `eligibility_verified_at/by_staff_id`, `copay_amount/percent`, `annual_deductible`, `deductible_met`) |
| `SCR-052` | InsuranceClaim Queue | `insurance_claims` (`claim_number`, `cpt_codes`, `icd10_codes`, `claimed_amount`, `approved_amount`, `patient_balance_transferred`, `status`, `denial_reason_text`, `appeal_notes`, `eob_document_storage_key`) |
| `SCR-053` | Financial Reports, VAT & Payouts | `invoices` (`vat_rate_applied`, `vat_amount`, `zatca_clearance_status`), `doctors` (`compensation_model`), `doctor_payouts` (`status`, `approved_by_staff_id`, `bank_transfer_reference`) |
| `SCR-054` | ServicePricing & Subscriptions | `service_pricings`, `subscription_plans`, `promo_codes` |
| `SCR-055` | Clinic Operations & KPIs | Aggregates over `appointments`, `encounters`, `waiting_room_entries`, `invoices`, `clinics`, `branches` |
| `SCR-056` | Multi-Clinic, Branch & Room Setup | `clinics` (`logo_url`, `primary_color`, `tax_registration_number`), `branches`, `departments`, `rooms` |
| `SCR-057` | Doctor Verification & License Queue | `doctors` (`verification_status`, `license_expires_at`, `verification_rejection_reason`, `verified_by_user_id`, `verified_at`), `notifications` |
| `SCR-058` | StaffMember & RBAC Management | `staff_members` (`staff_role`, `branch_id`, `permissions_override`, `is_active`), `users` (`role`, `account_status`), `clinic_doctors` |
| `SCR-059` | Formulary & Clinical Templates | `formulary_drugs`, `clinical_note_templates`, `triage_questionnaires` |
| `SCR-060` | Immutable PHI AuditLog Explorer | `audit_logs` (`action`, `severity`, `actor_user_id`, `actor_role`, `patient_id`, `target_entity_type`, `ip_address`, `outcome`, `metadata`) |
| `SCR-061` | Break-Glass Review Queue | `break_glass_events` (`clinical_justification`, `granted_at`, `expires_at`, `admin_review_status`, `reviewed_by_admin_user_id`, `admin_review_notes`), `audit_logs` (`1:1`) |
| `SCR-062` | System Settings & Compliance | `clinics` (`cancellation_free_window_hours`, `no_show_grace_minutes`, `late_cancel_fee_percent`, `retention_years_*`, `notification_channels_config`, `default_locale`), `consent_templates` |

---

## 8. Migration Execution Order (`db/migrations/`)

Run sequentially on PostgreSQL 16+ inside a migration runner (`sqlx migrate run` / `psql`):

| Order | File | Scope |
| --- | --- | --- |
| `0001` | [`0001_extensions_helpers_and_enums.sql`](../db/migrations/0001_extensions_helpers_and_enums.sql) | Extensions (`btree_gist`, `pgcrypto`, `pg_trgm`, `citext`), `uuid_generate_v7()`, `set_updated_at()`, RLS session helpers (incl. `app_is_platform_admin()`), 71 domain ENUM types |
| `0002` | [`0002_identity_and_tenancy.sql`](../db/migrations/0002_identity_and_tenancy.sql) | Context 1: 14 tables (`clinics` through `data_privacy_requests`) |
| `0003` | [`0003_scheduling.sql`](../db/migrations/0003_scheduling.sql) | Context 2: 5 tables + GiST double-booking exclusion constraints (`doctor_id` & `room_id`) |
| `0004` | [`0004_consultations_and_media.sql`](../db/migrations/0004_consultations_and_media.sql) | Context 3: 5 tables + two-party recording consent `CHECK` |
| `0005` | [`0005_ehr_clinical.sql`](../db/migrations/0005_ehr_clinical.sql) | Context 4: 13 tables (incl. `follow_up_messages`, `clinical_note_templates`, `triage_questionnaires`, `care_plan_tasks`) |
| `0006` | [`0006_prescriptions_and_diagnostics.sql`](../db/migrations/0006_prescriptions_and_diagnostics.sql) | Context 5: 5 tables (`formulary_drugs`, `prescriptions`, `prescription_items`, `lab_orders`, `lab_results`) |
| `0007` | [`0007_billing_and_insurance.sql`](../db/migrations/0007_billing_and_insurance.sql) | Context 6: 12 tables (idempotent invoices/payments/webhooks, ZATCA VAT, insurance claims, hybrid `doctor_payouts`) |
| `0008` | [`0008_engagement_ai_and_compliance.sql`](../db/migrations/0008_engagement_ai_and_compliance.sql) | Context 7: 5 tables (monthly partitioned `audit_logs` + `break_glass_events` `1:1` FK + deferred `clinical_notes.ai_transcript_id` FK) |
| `0009` | [`0009_triggers_and_invariants.sql`](../db/migrations/0009_triggers_and_invariants.sql) | All immutability locks, state machine guards, hybrid payout guard, rating roll-up, `updated_at` triggers |
| `0010` | [`0010_indexes.sql`](../db/migrations/0010_indexes.sql) | Query-mapped B-Tree, Partial, Composite, GIN (`pg_trgm`/Array/JSONB), and GiST indexes across Flows 1–6 |
| `0011` | [`0011_row_level_security.sql`](../db/migrations/0011_row_level_security.sql) | `ENABLE ROW LEVEL SECURITY` (without `FORCE` so `SECURITY DEFINER` integrity triggers execute cleanly for `app_runtime` `NOBYPASSRLS`), `verify_prescription_by_qr()`, and GDPR/PDPL `patient_anonymize_pii()` |
| `0012` | [`0012_phase6_runtime_additions.sql`](../db/migrations/0012_phase6_runtime_additions.sql) | Additive Phase 6 runtime additions (`outbox_events` + `LISTEN/NOTIFY`, `break_glass_ttl_minutes`, `attachment_scan_status`, walk-in `registered_clinic_id` + claim helper, `app_worker` least-privilege role) and Pre-Phase 7 RLS/trigger hardening |

---

## 9. Production DBA & Backend Operational Runbook

1. **Database Roles & Connection Pooling (PgBouncer Transaction Mode):**
   - **Never connect Axum as a superuser (`postgres`).** Run migrations as the schema owner (`app_owner`), and connect the Axum runtime pool as a login role inheriting `app_runtime` (`NOBYPASSRLS`).
   - Every HTTP/WebSocket request transaction must execute `SET LOCAL app.current_clinic_id`, `SET LOCAL app.current_user_id`, `SET LOCAL app.current_role`, `SET LOCAL app.current_patient_id` (for Patients), and `SET LOCAL app.break_glass_patient_id` (only after verifying an active, unexpired `break_glass_events` row). Because `SET LOCAL` resets automatically at `COMMIT`/`ROLLBACK`, it is 100% safe under PgBouncer transaction pooling.
2. **Monthly `audit_logs` Partition Maintenance (`audit_logs_default` Safety):**
   - Run a monthly scheduled job invoking `SELECT ensure_audit_log_partition((date_trunc('month', now()) + INTERVAL '3 months')::DATE);` so future partitions always exist 3 months ahead.
   - Alert immediately if `SELECT COUNT(*) FROM audit_logs_default` is ever `> 0` (rows in `audit_logs_default` block creating overlapping future partitions until migrated out).
   - Archiving old partitions (`ALTER TABLE audit_logs DETACH PARTITION audit_logs_YYYY_MM CONCURRENTLY`) is automatically guarded by PostgreSQL's incoming FK from `break_glass_events`, preventing premature detachment of regulated Break-Glass evidence.
3. **Background Sweepers & Concurrency:**
   - **Payment Hold Sweeper (every 1 min):** Queries `idx_appointments_pending_payment_timeout` (`WHERE status = 'PendingPayment' AND payment_hold_expires_at < now()`) to transition expired holds to `Cancelled` (releasing GiST doctor/room locks) and void draft/issued unpaid invoices.
   - **License Expiry Daily Sweeper (00:05 UTC):** Queries `idx_doctors_license_expiry` (`WHERE verification_status = 'Approved' AND license_expires_at < CURRENT_DATE`) to transition `verification_status -> 'Expired'` and notify Admin + Doctor (`trg_01_appointments_doctor_eligibility` simultaneously blocks new bookings immediately at midnight even before the sweeper runs).

---

## 10. Phase 5 Exit Gate Checklist (**Locked & Approved**)

- [x] All **45/45 canonical entities** from Phase 1 v1.2 mapped to normalized PostgreSQL tables (zero orphans).
- [x] All **69/69 conceptual relationships** backed by explicit Foreign Keys or M:N join tables (`clinic_doctors`, `department_doctors`, `patient_subscriptions`).
- [x] All **11 supporting tables** included to back 100% of Phase 3/4 screens and flows (`SCR-001`–`SCR-062` + `SCR-037B`).
- [x] All **4 core state machines** + all **UI-verified statuses** enforced via PostgreSQL ENUMs, `CHECK` constraints, and transition triggers.
- [x] Double-booking prevention (`btree_gist` `EXCLUDE USING gist` on `doctor_id` and `room_id`), immutable signed `clinical_notes`, append-only `note_amendments` & partitioned `audit_logs`, locked signed `prescriptions`, idempotent billing + ZATCA 0%/15% VAT, hybrid `doctor_payouts` (`1:0..N`), RLS, and GDPR/PDPL anonymization enforced at the database layer.
- [x] **User Review & Lock Approval Completed** — Phase 5 locked on December 21, 2026; ready to advance to Phase 6 (System Architecture, RBAC/ReBAC Matrix & OpenAPI/WebSocket Contract).
