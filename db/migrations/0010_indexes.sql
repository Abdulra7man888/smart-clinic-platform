-- =============================================================================
-- Migration 0010: Production Indexing Strategy (Flows 1–6 Query-Mapped)
-- Includes:
--   - Bilingual EN + Arabic (full_name_ar / brand_name_ar) pg_trgm GIN indexes
--   - Single-default / single-primary partial unique indexes
--   - Full FK coverage on high-traffic operational & RLS join columns
--   - GiST exclusion indexes already created in 0003 on appointments
-- =============================================================================

BEGIN;

-- =============================================================================
-- FLOW 1: Patient Onboarding, Dependents, Auth, Sessions & Consent
-- =============================================================================
CREATE INDEX idx_branches_clinic_active
    ON branches (clinic_id) WHERE is_active = TRUE;

CREATE INDEX idx_departments_clinic_branch_active
    ON departments (clinic_id, branch_id) WHERE is_active = TRUE;

CREATE INDEX idx_staff_members_clinic_branch
    ON staff_members (clinic_id, branch_id) WHERE is_active = TRUE;

CREATE INDEX idx_patients_guardian
    ON patients (guardian_patient_id) WHERE guardian_patient_id IS NOT NULL;

-- Bilingual EN + Arabic trigram patient search (SCR-037, SCR-048, NFR-4.1)
CREATE INDEX idx_patients_name_trgm
    ON patients USING gin ((first_name || ' ' || last_name || ' ' || COALESCE(full_name_ar, '')) gin_trgm_ops);

CREATE INDEX idx_user_sessions_user_active
    ON user_sessions (user_id, last_active_at DESC) WHERE revoked_at IS NULL;

CREATE INDEX idx_auth_tokens_lookup
    ON auth_verification_tokens (target_contact_hash, purpose, expires_at DESC)
    WHERE consumed_at IS NULL;

CREATE INDEX idx_auth_tokens_user
    ON auth_verification_tokens (user_id) WHERE user_id IS NOT NULL;

CREATE INDEX idx_consent_records_patient_type_latest
    ON consent_records (patient_id, consent_type, signed_at DESC)
    WHERE revoked_at IS NULL;

CREATE INDEX idx_data_privacy_requests_user_status
    ON data_privacy_requests (user_id, status, requested_at DESC);

-- =============================================================================
-- FLOW 2: Doctor Discovery, Hybrid Booking, Waitlists & Master Calendar
-- =============================================================================
CREATE INDEX idx_doctors_discovery
    ON doctors (verification_status, is_accepting_patients, average_rating DESC)
    WHERE verification_status = 'Approved' AND is_accepting_patients = TRUE;

CREATE INDEX idx_doctors_languages_gin
    ON doctors USING gin (languages);

CREATE INDEX idx_doctors_license_expiry
    ON doctors (license_expires_at)
    WHERE verification_status = 'Approved';

CREATE INDEX idx_clinic_doctors_doctor
    ON clinic_doctors (doctor_id, clinic_id) WHERE is_active = TRUE;

CREATE INDEX idx_clinic_doctors_clinic_branch
    ON clinic_doctors (clinic_id, branch_id) WHERE is_active = TRUE;

CREATE INDEX idx_department_doctors_doctor
    ON department_doctors (doctor_id);

CREATE INDEX idx_schedule_templates_doctor_branch_day
    ON schedule_templates (doctor_id, branch_id, day_of_week)
    WHERE is_active = TRUE AND deleted_at IS NULL;

CREATE INDEX idx_schedule_overrides_doctor_date
    ON schedule_overrides (doctor_id, override_date);

CREATE INDEX idx_rooms_branch_status
    ON rooms (branch_id, operational_status)
    WHERE is_active = TRUE AND deleted_at IS NULL;

CREATE INDEX idx_appointments_doctor_start
    ON appointments (doctor_id, scheduled_start_at)
    WHERE status IN ('PendingPayment', 'Scheduled', 'CheckedIn', 'InProgress');

CREATE INDEX idx_appointments_branch_calendar
    ON appointments (branch_id, scheduled_start_at, doctor_id)
    WHERE status <> 'Cancelled';

CREATE INDEX idx_appointments_patient_history
    ON appointments (patient_id, scheduled_start_at DESC);

-- RLS clinic-patient care relationship lookup
CREATE INDEX idx_appointments_clinic_patient
    ON appointments (clinic_id, patient_id);

CREATE INDEX idx_appointments_parent
    ON appointments (parent_appointment_id) WHERE parent_appointment_id IS NOT NULL;

CREATE INDEX idx_appointments_pending_payment_timeout
    ON appointments (payment_hold_expires_at)
    WHERE status = 'PendingPayment';

CREATE INDEX idx_waitlist_active_match
    ON waitlist_entries (doctor_id, preferred_date_from, preferred_date_to, priority DESC, created_at ASC)
    WHERE status = 'Active';

CREATE INDEX idx_waitlist_patient_status
    ON waitlist_entries (patient_id, status);

-- =============================================================================
-- FLOW 3: Pre-Visit Triage, Waiting Room, LiveKit Video & Async E-Visits
-- =============================================================================
CREATE INDEX idx_waiting_room_branch_active
    ON waiting_room_entries (branch_id, status, joined_at ASC)
    WHERE status IN ('Waiting', 'TriageInProgress', 'DeviceIssue', 'ReadyForDoctor');

CREATE INDEX idx_waiting_room_doctor_active
    ON waiting_room_entries (doctor_id, status, joined_at ASC)
    WHERE status IN ('Waiting', 'TriageInProgress', 'DeviceIssue', 'ReadyForDoctor');

CREATE INDEX idx_session_participants_session
    ON session_participants (video_session_id, joined_at);

CREATE INDEX idx_session_participants_user
    ON session_participants (user_id) WHERE user_id IS NOT NULL;

CREATE INDEX idx_chat_messages_session_timeline
    ON chat_messages (video_session_id, sent_at ASC);

CREATE INDEX idx_async_consultations_doctor_queue
    ON async_consultations (doctor_id, status, sla_due_at ASC)
    WHERE status IN ('Submitted', 'UnderReview', 'AwaitingPatientInfo');

CREATE INDEX idx_async_consultations_patient
    ON async_consultations (patient_id, submitted_at DESC);

CREATE INDEX idx_follow_up_messages_encounter_time
    ON follow_up_messages (encounter_id, sent_at ASC);

-- =============================================================================
-- FLOW 4: EHR Timeline, ReBAC Care Relationship, Prescriptions & Diagnostics
-- =============================================================================
CREATE INDEX idx_encounters_doctor_patient_rebac
    ON encounters (doctor_id, patient_id);

CREATE INDEX idx_encounters_clinic_patient
    ON encounters (clinic_id, patient_id);

CREATE INDEX idx_appointments_doctor_patient_rebac
    ON appointments (doctor_id, patient_id);

CREATE INDEX idx_encounters_patient_timeline
    ON encounters (patient_id, started_at DESC);

CREATE INDEX idx_triage_intakes_patient
    ON triage_intakes (patient_id, submitted_at DESC);

CREATE INDEX idx_triage_intakes_staff
    ON triage_intakes (reviewed_by_staff_id) WHERE reviewed_by_staff_id IS NOT NULL;

CREATE INDEX idx_clinical_notes_encounter
    ON clinical_notes (encounter_id, created_at DESC);

CREATE INDEX idx_clinical_notes_author_doctor
    ON clinical_notes (author_doctor_id, created_at DESC);

CREATE INDEX idx_clinical_notes_patient_signed
    ON clinical_notes (patient_id, signed_at DESC) WHERE signed_at IS NOT NULL;

CREATE INDEX idx_note_amendments_note
    ON note_amendments (clinical_note_id, amendment_sequence ASC);

CREATE INDEX idx_diagnoses_patient_code
    ON diagnoses (patient_id, icd10_code, created_at DESC);

CREATE INDEX idx_diagnoses_encounter
    ON diagnoses (encounter_id);

CREATE INDEX idx_allergies_patient_active
    ON allergies (patient_id, allergen_type) WHERE status = 'Active';

CREATE INDEX idx_medical_attachments_patient_timeline
    ON medical_attachments (patient_id, created_at DESC);

CREATE INDEX idx_medical_attachments_encounter
    ON medical_attachments (encounter_id) WHERE encounter_id IS NOT NULL;

CREATE INDEX idx_medical_attachments_async
    ON medical_attachments (async_consultation_id) WHERE async_consultation_id IS NOT NULL;

CREATE INDEX idx_medical_attachments_triage
    ON medical_attachments (triage_intake_id) WHERE triage_intake_id IS NOT NULL;

CREATE INDEX idx_referrals_patient
    ON referrals (patient_id, created_at DESC);

CREATE INDEX idx_referrals_encounter
    ON referrals (encounter_id);

CREATE INDEX idx_referrals_target_department
    ON referrals (target_department_id) WHERE target_department_id IS NOT NULL;

CREATE INDEX idx_care_plans_patient_active
    ON care_plans (patient_id, status) WHERE status = 'Active';

CREATE INDEX idx_care_plan_tasks_nurse_queue
    ON care_plan_tasks (assigned_staff_id, status, due_at ASC)
    WHERE status IN ('Pending', 'InProgress');

-- Bilingual EN + Arabic Formulary Drug Search (SCR-033, SCR-059)
CREATE INDEX idx_formulary_drugs_name_trgm
    ON formulary_drugs USING gin (
        (generic_name || ' ' || COALESCE(brand_name, '') || ' ' || COALESCE(brand_name_ar, '')) gin_trgm_ops
    );

CREATE INDEX idx_formulary_drugs_codes
    ON formulary_drugs (rxnorm_code, atc_code) WHERE is_active = TRUE;

CREATE INDEX idx_formulary_drugs_allergy_classes_gin
    ON formulary_drugs USING gin (allergy_cross_reactivity_classes);

CREATE INDEX idx_prescriptions_patient_status
    ON prescriptions (patient_id, status, created_at DESC);

CREATE INDEX idx_prescriptions_encounter
    ON prescriptions (encounter_id);

CREATE INDEX idx_prescription_items_prescription
    ON prescription_items (prescription_id);

CREATE INDEX idx_prescription_items_drug
    ON prescription_items (formulary_drug_id);

CREATE INDEX idx_lab_orders_doctor_pending_review
    ON lab_orders (doctor_id, status, priority, result_received_at DESC)
    WHERE status IN ('Ordered', 'SampleCollected', 'ResultReceived');

CREATE INDEX idx_lab_orders_patient_timeline
    ON lab_orders (patient_id, created_at DESC);

CREATE INDEX idx_lab_results_order
    ON lab_results (lab_order_id);

CREATE INDEX idx_lab_results_patient_abnormal
    ON lab_results (patient_id, observed_at DESC) WHERE is_abnormal = TRUE;

-- =============================================================================
-- FLOW 5: Billing, Payments, Insurance Claims, VAT & Consultant Payouts
-- =============================================================================
CREATE INDEX idx_service_pricings_lookup
    ON service_pricings (clinic_id, doctor_id, department_id, visit_type)
    WHERE is_active = TRUE AND deleted_at IS NULL;

CREATE INDEX idx_patient_subscriptions_active
    ON patient_subscriptions (patient_id, clinic_id, status)
    WHERE status = 'Active';

-- Single default saved payment method per patient (SCR-025)
CREATE UNIQUE INDEX uq_saved_payment_methods_single_default
    ON saved_payment_methods (patient_id)
    WHERE is_default = TRUE AND is_active = TRUE;

CREATE INDEX idx_saved_payment_methods_patient
    ON saved_payment_methods (patient_id) WHERE is_active = TRUE;

-- Single primary active insurance policy per patient (SCR-025)
CREATE UNIQUE INDEX uq_insurance_policies_single_primary
    ON insurance_policies (patient_id)
    WHERE is_primary = TRUE AND is_active = TRUE;

CREATE INDEX idx_invoices_clinic_status_issued
    ON invoices (clinic_id, status, issued_at DESC);

CREATE INDEX idx_invoices_patient_history
    ON invoices (patient_id, created_at DESC);

CREATE INDEX idx_invoices_credit_note_parent
    ON invoices (credit_note_for_invoice_id) WHERE credit_note_for_invoice_id IS NOT NULL;

CREATE INDEX idx_invoices_zatca_pending
    ON invoices (clinic_id, zatca_clearance_status)
    WHERE zatca_clearance_status IN ('Pending', 'Rejected');

CREATE INDEX idx_invoice_items_invoice
    ON invoice_items (invoice_id);

CREATE INDEX idx_payments_invoice
    ON payments (invoice_id, created_at DESC);

CREATE INDEX idx_payments_patient
    ON payments (patient_id, created_at DESC);

CREATE INDEX idx_payments_parent
    ON payments (parent_payment_id) WHERE parent_payment_id IS NOT NULL;

CREATE INDEX idx_payments_clinic_status
    ON payments (clinic_id, status, created_at DESC);

CREATE INDEX idx_webhook_events_payment
    ON payment_webhook_events (related_payment_id) WHERE related_payment_id IS NOT NULL;

CREATE INDEX idx_webhook_events_status_received
    ON payment_webhook_events (processing_status, received_at DESC);

CREATE INDEX idx_insurance_policies_patient_active
    ON insurance_policies (patient_id) WHERE is_active = TRUE;

CREATE INDEX idx_insurance_claims_clinic_status
    ON insurance_claims (clinic_id, status, submitted_at DESC);

CREATE INDEX idx_insurance_claims_policy
    ON insurance_claims (insurance_policy_id);

CREATE INDEX idx_insurance_claims_patient
    ON insurance_claims (patient_id, submitted_at DESC);

CREATE INDEX idx_doctor_payouts_doctor_period
    ON doctor_payouts (doctor_id, period_start_date DESC);

CREATE INDEX idx_doctor_payouts_clinic_status
    ON doctor_payouts (clinic_id, status, period_start_date DESC);

-- =============================================================================
-- FLOW 6: Notifications, Reviews, Immutable AuditLog Explorer & Break-Glass
-- =============================================================================
CREATE INDEX idx_notifications_user_unread
    ON notifications (user_id, created_at DESC)
    WHERE read_at IS NULL;

CREATE INDEX idx_notifications_dispatch_queue
    ON notifications (delivery_status, scheduled_for ASC)
    WHERE delivery_status = 'Queued';

CREATE INDEX idx_reviews_doctor_published
    ON reviews (doctor_id, created_at DESC) WHERE is_published = TRUE;

CREATE INDEX idx_reviews_patient
    ON reviews (patient_id, created_at DESC);

CREATE INDEX idx_audit_logs_clinic_created
    ON audit_logs (clinic_id, created_at DESC);

CREATE INDEX idx_audit_logs_patient_created
    ON audit_logs (patient_id, created_at DESC) WHERE patient_id IS NOT NULL;

CREATE INDEX idx_audit_logs_actor_created
    ON audit_logs (actor_user_id, created_at DESC) WHERE actor_user_id IS NOT NULL;

CREATE INDEX idx_audit_logs_action_severity
    ON audit_logs (action, severity, created_at DESC);

CREATE INDEX idx_audit_logs_metadata_gin
    ON audit_logs USING gin (metadata jsonb_path_ops);

CREATE INDEX idx_break_glass_clinic_pending_review
    ON break_glass_events (clinic_id, admin_review_status, granted_at DESC);

CREATE INDEX idx_break_glass_clinician_active
    ON break_glass_events (clinician_user_id, patient_id, expires_at DESC)
    WHERE revoked_early_at IS NULL;

COMMIT;
