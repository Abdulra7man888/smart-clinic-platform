-- =============================================================================
-- Automated PostgreSQL 16 Verification Suite: Migrations 0001..0012
-- Verifies EVERY P0 & P1 RLS policy, trigger, constraint, GiST exclusion,
-- walk-in claim, Draft CASCADE delete, async Rx PDF, Guest/Doctor attachment,
-- Break-Glass 1:1 audit, privacy tenant scoping, and app_worker separation.
-- Runs inside a rolled-back transaction (BEGIN ... ROLLBACK) so DB stays clean!
-- =============================================================================

\set ON_ERROR_STOP on

BEGIN;

DO $$
DECLARE
    -- Fixtures
    v_clinic_a          UUID;
    v_clinic_b          UUID;
    v_branch_a          UUID;
    v_branch_b          UUID;
    v_dept_a            UUID;
    v_room_a            UUID;

    v_u_doc_comm        UUID;
    v_u_doc_sal         UUID;
    v_u_doc_exp         UUID;
    v_u_recep_a         UUID;
    v_u_admin_a         UUID;
    v_u_admin_b         UUID;
    v_u_pat1            UUID;
    v_u_pat2            UUID;
    v_u_walkin_claim    UUID;

    v_doc_comm          UUID;
    v_doc_sal           UUID;
    v_doc_exp           UUID;
    v_staff_recep_a     UUID;
    v_staff_admin_a     UUID;
    v_staff_admin_b     UUID;
    v_pat1              UUID;
    v_pat1_dep          UUID;
    v_pat2              UUID;
    v_pat_walkin        UUID;

    v_appt1             UUID;
    v_appt2             UUID;
    v_enc1              UUID;
    v_enc2              UUID;
    v_vs1               UUID;
    v_vs2               UUID;
    v_guest_part1       UUID;
    v_drug1             UUID;
    v_rx_draft          UUID;
    v_rx_signed         UUID;
    v_inv_draft         UUID;
    v_inv_voidable      UUID;
    v_inv_reissued      UUID;
    v_note1             UUID;
    v_consent_pat_rec   UUID;
    v_consent_doc_rec   UUID;
    v_consent_pat_ai    UUID;
    v_consent_doc_ai    UUID;
    v_ai_tx             UUID;
    v_audit_bg_id       UUID;
    v_audit_bg_ts       TIMESTAMPTZ;
    v_priv_req_a        UUID;

    v_cnt               INTEGER;
    v_claimed_id        UUID;
    v_tmp_id            UUID;
    v_blocked           BOOLEAN;
BEGIN
    -- =========================================================================
    -- 0. SEED BASELINE FIXTURES (as schema owner)
    -- =========================================================================
    INSERT INTO clinics (name, name_ar, slug, break_glass_ttl_minutes)
    VALUES ('Al-Shifa Riyadh', 'عيادة الشفاء الرياض', 'alshifa-riyadh', 30)
    RETURNING id INTO v_clinic_a;

    INSERT INTO clinics (name, name_ar, slug, break_glass_ttl_minutes)
    VALUES ('Al-Noor Jeddah', 'عيادة النور جدة', 'alnoor-jeddah', 45)
    RETURNING id INTO v_clinic_b;

    INSERT INTO branches (clinic_id, name, name_ar, code)
    VALUES (v_clinic_a, 'Riyadh Main', 'الفرع الرئيسي', 'RUH-01')
    RETURNING id INTO v_branch_a;

    INSERT INTO branches (clinic_id, name, name_ar, code)
    VALUES (v_clinic_b, 'Jeddah Main', 'فرع جدة', 'JED-01')
    RETURNING id INTO v_branch_b;

    INSERT INTO departments (clinic_id, branch_id, name, name_ar, specialty_code)
    VALUES (v_clinic_a, v_branch_a, 'Internal Medicine', 'الباطنية', 'INT-MED')
    RETURNING id INTO v_dept_a;

    INSERT INTO rooms (clinic_id, branch_id, department_id, room_number, name)
    VALUES (v_clinic_a, v_branch_a, v_dept_a, '101', 'Exam Room 101')
    RETURNING id INTO v_room_a;

    -- Users
    INSERT INTO users (email, role, full_name, account_status) VALUES ('dr.omar@test.local', 'Doctor', 'Dr. Omar Hassan', 'Active') RETURNING id INTO v_u_doc_comm;
    INSERT INTO users (email, role, full_name, account_status) VALUES ('dr.sal@test.local', 'Doctor', 'Dr. Salaried Staff', 'Active') RETURNING id INTO v_u_doc_sal;
    INSERT INTO users (email, role, full_name, account_status) VALUES ('dr.exp@test.local', 'Doctor', 'Dr. Expired License', 'Active') RETURNING id INTO v_u_doc_exp;
    INSERT INTO users (email, role, full_name, account_status) VALUES ('recep.a@test.local', 'Receptionist', 'Recep A', 'Active') RETURNING id INTO v_u_recep_a;
    INSERT INTO users (email, role, full_name, account_status) VALUES ('admin.a@test.local', 'Admin', 'Admin A', 'Active') RETURNING id INTO v_u_admin_a;
    INSERT INTO users (email, role, full_name, account_status) VALUES ('admin.b@test.local', 'Admin', 'Admin B', 'Active') RETURNING id INTO v_u_admin_b;
    INSERT INTO users (email, role, full_name, account_status) VALUES ('pat1@test.local', 'Patient', 'Sara Al-Mansour', 'Active') RETURNING id INTO v_u_pat1;
    INSERT INTO users (email, role, full_name, account_status) VALUES ('pat2@test.local', 'Patient', 'Khalid Other', 'Active') RETURNING id INTO v_u_pat2;
    INSERT INTO users (email, phone, role, full_name, account_status) VALUES ('walkin.later@test.local', '+966509998877', 'Patient', 'Walkin Claimed', 'Active') RETURNING id INTO v_u_walkin_claim;

    -- Doctors
    INSERT INTO doctors (user_id, primary_clinic_id, license_number, license_expires_at, verification_status, compensation_model, commission_rate_percent)
    VALUES (v_u_doc_comm, v_clinic_a, 'SCFHS-1001', CURRENT_DATE + 365, 'Approved', 'Commission', 30.00)
    RETURNING id INTO v_doc_comm;

    INSERT INTO doctors (user_id, primary_clinic_id, license_number, license_expires_at, verification_status, compensation_model, commission_rate_percent)
    VALUES (v_u_doc_sal, v_clinic_a, 'SCFHS-1002', CURRENT_DATE + 365, 'Approved', 'Salaried', 0.00)
    RETURNING id INTO v_doc_sal;

    INSERT INTO doctors (user_id, primary_clinic_id, license_number, license_expires_at, verification_status, compensation_model, commission_rate_percent)
    VALUES (v_u_doc_exp, v_clinic_a, 'SCFHS-1003', CURRENT_DATE - 5, 'Approved', 'Salaried', NULL)
    RETURNING id INTO v_doc_exp;

    -- Staff
    INSERT INTO staff_members (user_id, clinic_id, branch_id, staff_role, employee_code)
    VALUES (v_u_recep_a, v_clinic_a, v_branch_a, 'Receptionist', 'EMP-R1') RETURNING id INTO v_staff_recep_a;
    INSERT INTO staff_members (user_id, clinic_id, branch_id, staff_role, employee_code)
    VALUES (v_u_admin_a, v_clinic_a, v_branch_a, 'Admin', 'EMP-A1') RETURNING id INTO v_staff_admin_a;
    INSERT INTO staff_members (user_id, clinic_id, branch_id, staff_role, employee_code)
    VALUES (v_u_admin_b, v_clinic_b, v_branch_b, 'Admin', 'EMP-B1') RETURNING id INTO v_staff_admin_b;

    -- Patients + Dependent
    INSERT INTO patients (user_id, mrn, first_name, last_name, date_of_birth, biological_sex, contact_phone)
    VALUES (v_u_pat1, 'MRN-0001', 'Sara', 'Al-Mansour', DATE '1992-05-10', 'Female', '+966501112233') RETURNING id INTO v_pat1;

    INSERT INTO patients (guardian_patient_id, guardian_relationship, mrn, first_name, last_name, date_of_birth, biological_sex)
    VALUES (v_pat1, 'Child', 'MRN-0001-DEP', 'Lina', 'Al-Mansour', DATE '2018-03-15', 'Female') RETURNING id INTO v_pat1_dep;

    INSERT INTO patients (user_id, mrn, first_name, last_name, date_of_birth, biological_sex, contact_phone)
    VALUES (v_u_pat2, 'MRN-0002', 'Khalid', 'Al-Harbi', DATE '1988-09-20', 'Male', '+966504445566') RETURNING id INTO v_pat2;

    -- Appointments & Encounters for Patient 1 and Patient 2 in Clinic A
    INSERT INTO appointments (
        clinic_id, branch_id, department_id, patient_id, doctor_id, booked_by_user_id,
        appointment_number, visit_type, status, scheduled_start_at, scheduled_end_at, buffer_end_at, occupied_range
    ) VALUES (
        v_clinic_a, v_branch_a, v_dept_a, v_pat1, v_doc_comm, v_u_pat1,
        'APT-1001', 'Video', 'InProgress',
        TIMESTAMPTZ '2026-12-22 10:00:00+00', TIMESTAMPTZ '2026-12-22 10:20:00+00', TIMESTAMPTZ '2026-12-22 10:25:00+00',
        tstzrange(TIMESTAMPTZ '2026-12-22 10:00:00+00', TIMESTAMPTZ '2026-12-22 10:25:00+00', '[)')
    ) RETURNING id INTO v_appt1;

    INSERT INTO appointments (
        clinic_id, branch_id, department_id, patient_id, doctor_id, booked_by_user_id,
        appointment_number, visit_type, status, scheduled_start_at, scheduled_end_at, buffer_end_at, occupied_range
    ) VALUES (
        v_clinic_a, v_branch_a, v_dept_a, v_pat2, v_doc_comm, v_u_pat2,
        'APT-1002', 'Video', 'InProgress',
        TIMESTAMPTZ '2026-12-22 11:00:00+00', TIMESTAMPTZ '2026-12-22 11:20:00+00', TIMESTAMPTZ '2026-12-22 11:25:00+00',
        tstzrange(TIMESTAMPTZ '2026-12-22 11:00:00+00', TIMESTAMPTZ '2026-12-22 11:25:00+00', '[)')
    ) RETURNING id INTO v_appt2;

    INSERT INTO encounters (clinic_id, branch_id, patient_id, doctor_id, appointment_id, encounter_number, encounter_type)
    VALUES (v_clinic_a, v_branch_a, v_pat1, v_doc_comm, v_appt1, 'ENC-1001', 'LiveVideo') RETURNING id INTO v_enc1;

    INSERT INTO encounters (clinic_id, branch_id, patient_id, doctor_id, appointment_id, encounter_number, encounter_type)
    VALUES (v_clinic_a, v_branch_a, v_pat2, v_doc_comm, v_appt2, 'ENC-1002', 'LiveVideo') RETURNING id INTO v_enc2;

    INSERT INTO clinical_notes (clinic_id, encounter_id, patient_id, author_doctor_id, subjective, objective, assessment, plan)
    VALUES (v_clinic_a, v_enc1, v_pat1, v_doc_comm, 'Cough', 'Clear', 'URI', 'Rest') RETURNING id INTO v_note1;

    INSERT INTO clinical_notes (clinic_id, encounter_id, patient_id, author_doctor_id, subjective)
    VALUES (v_clinic_a, v_enc2, v_pat2, v_doc_comm, 'Secret Patient 2 PHI');

    INSERT INTO video_sessions (clinic_id, appointment_id, livekit_room_name, status)
    VALUES (v_clinic_a, v_appt1, 'clinic_a_sess_1', 'Active') RETURNING id INTO v_vs1;

    INSERT INTO video_sessions (clinic_id, appointment_id, livekit_room_name, status)
    VALUES (v_clinic_a, v_appt2, 'clinic_a_sess_2', 'Active') RETURNING id INTO v_vs2;

    INSERT INTO session_participants (clinic_id, video_session_id, user_id, participant_role, display_name, invite_token_hash, livekit_identity)
    VALUES (v_clinic_a, v_vs1, NULL, 'Interpreter', 'Arabic Interpreter', 'guest_hash_abc123', 'guest_interp_1')
    RETURNING id INTO v_guest_part1;

    INSERT INTO formulary_drugs (generic_name, brand_name, strength, dosage_form)
    VALUES ('Amoxicillin', 'Amoxil', '500mg', 'Capsule') RETURNING id INTO v_drug1;

    INSERT INTO data_privacy_requests (user_id, patient_id, request_type)
    VALUES (v_u_pat1, v_pat1, 'RightToErasure') RETURNING id INTO v_priv_req_a;

    -- =========================================================================
    -- TEST 1 (P0-1): Patient RLS Isolation EVEN WHEN X-Clinic-Id IS SET
    -- =========================================================================
    SET LOCAL ROLE clinic_api_user;
    PERFORM set_config('app.current_role', 'Patient', true);
    PERFORM set_config('app.current_user_id', v_u_pat1::TEXT, true);
    PERFORM set_config('app.current_patient_id', v_pat1::TEXT, true);
    PERFORM set_config('app.current_clinic_id', v_clinic_a::TEXT, true); -- Crucial stress test!

    SELECT COUNT(*) INTO v_cnt FROM clinical_notes;
    IF v_cnt <> 1 THEN
        RAISE EXCEPTION 'FAIL P0-1: Patient 1 with X-Clinic-Id saw % clinical_notes (expected strictly 1!)', v_cnt;
    END IF;

    SELECT COUNT(*) INTO v_cnt FROM video_sessions;
    IF v_cnt <> 1 THEN
        RAISE EXCEPTION 'FAIL P0-1: Patient 1 saw % video_sessions (expected strictly 1!)', v_cnt;
    END IF;

    -- Patient 1 CAN book for own dependent (Dep 1A) under RLS
    INSERT INTO appointments (
        clinic_id, branch_id, department_id, patient_id, doctor_id, booked_by_user_id,
        appointment_number, visit_type, status, scheduled_start_at, scheduled_end_at, buffer_end_at, occupied_range, payment_hold_expires_at
    ) VALUES (
        v_clinic_a, v_branch_a, v_dept_a, v_pat1_dep, v_doc_comm, v_u_pat1,
        'APT-DEP-1', 'Video', 'PendingPayment',
        TIMESTAMPTZ '2026-12-22 14:00:00+00', TIMESTAMPTZ '2026-12-22 14:20:00+00', TIMESTAMPTZ '2026-12-22 14:25:00+00',
        tstzrange(TIMESTAMPTZ '2026-12-22 14:00:00+00', TIMESTAMPTZ '2026-12-22 14:25:00+00', '[)'),
        now() + INTERVAL '15 minutes'
    ) RETURNING id INTO v_tmp_id;

    -- Patient 1 CANNOT insert appointment for Patient 2!
    v_blocked := FALSE;
    BEGIN
        INSERT INTO appointments (
            clinic_id, branch_id, department_id, patient_id, doctor_id, booked_by_user_id,
            appointment_number, visit_type, status, scheduled_start_at, scheduled_end_at, buffer_end_at, occupied_range, payment_hold_expires_at
        ) VALUES (
            v_clinic_a, v_branch_a, v_dept_a, v_pat2, v_doc_comm, v_u_pat1,
            'APT-EVIL-1', 'Video', 'PendingPayment',
            TIMESTAMPTZ '2026-12-22 15:00:00+00', TIMESTAMPTZ '2026-12-22 15:20:00+00', TIMESTAMPTZ '2026-12-22 15:25:00+00',
            tstzrange(TIMESTAMPTZ '2026-12-22 15:00:00+00', TIMESTAMPTZ '2026-12-22 15:25:00+00', '[)'),
            now() + INTERVAL '15 minutes'
        );
    EXCEPTION WHEN insufficient_privilege THEN
        v_blocked := TRUE;
    END;
    IF NOT v_blocked THEN
        RAISE EXCEPTION 'FAIL P0-1: Patient 1 was allowed to insert an appointment for Patient 2!';
    END IF;

    -- Patient 1 CANNOT read outbox_events, CAN enqueue outbox_events
    INSERT INTO outbox_events (clinic_id, topic, payload) VALUES (v_clinic_a, 'scheduling.booking.created', '{}'::jsonb);
    SELECT COUNT(*) INTO v_cnt FROM outbox_events;
    IF v_cnt <> 0 THEN
        RAISE EXCEPTION 'FAIL P0-2: app_runtime was able to read % outbox_events rows!', v_cnt;
    END IF;

    -- Patient 1 CANNOT invoke patient_anonymize_pii() or break_glass_lookup_patient()
    v_blocked := FALSE;
    BEGIN
        PERFORM patient_anonymize_pii(v_pat2, v_priv_req_a, v_u_pat1);
    EXCEPTION WHEN insufficient_privilege THEN
        v_blocked := TRUE;
    END;
    IF NOT v_blocked THEN
        RAISE EXCEPTION 'FAIL P1-1: Patient was able to call patient_anonymize_pii()!';
    END IF;

    v_blocked := FALSE;
    BEGIN
        PERFORM * FROM break_glass_lookup_patient('MRN-0002', NULL);
    EXCEPTION WHEN insufficient_privilege THEN
        v_blocked := TRUE;
    END;
    IF NOT v_blocked THEN
        RAISE EXCEPTION 'FAIL P1-1: Patient was able to call break_glass_lookup_patient()!';
    END IF;

    RAISE NOTICE 'PASS TEST 1: Patient RLS isolation, guardian booking, outbox & privilege guards';

    -- =========================================================================
    -- TEST 2 (P0-2): Pre-Auth Login Resolver, Walk-In Registration & OTP Claim
    -- =========================================================================
    PERFORM set_config('app.current_role', '', true);
    PERFORM set_config('app.current_user_id', '', true);
    PERFORM set_config('app.current_patient_id', '', true);
    PERFORM set_config('app.current_clinic_id', '', true);

    -- Staff & Patient login context works with NO clinic_id set!
    SELECT COUNT(*) INTO v_cnt FROM auth_resolve_login_context(v_u_recep_a) WHERE staff_clinic_id = v_clinic_a;
    IF v_cnt <> 1 THEN
        RAISE EXCEPTION 'FAIL P0-2: auth_resolve_login_context failed for StaffMember';
    END IF;

    SELECT COUNT(*) INTO v_cnt FROM auth_resolve_login_context(v_u_pat1) WHERE patient_id = v_pat1;
    IF v_cnt <> 1 THEN
        RAISE EXCEPTION 'FAIL P0-2: auth_resolve_login_context failed for Patient';
    END IF;

    -- Walk-in registration as Receptionist (SCR-048) with RETURNING *
    PERFORM set_config('app.current_role', 'Receptionist', true);
    PERFORM set_config('app.current_user_id', v_u_recep_a::TEXT, true);
    PERFORM set_config('app.current_clinic_id', v_clinic_a::TEXT, true);

    INSERT INTO patients (registered_clinic_id, mrn, first_name, last_name, date_of_birth, biological_sex, contact_phone)
    VALUES (v_clinic_a, 'MRN-WALKIN-1', 'Fahad', 'WalkIn', DATE '1985-01-01', 'Male', '+966509998877')
    RETURNING id INTO v_pat_walkin;

    IF v_pat_walkin IS NULL THEN
        RAISE EXCEPTION 'FAIL P0-2: Walk-in patient INSERT RETURNING failed under RLS';
    END IF;

    -- Future self-signup OTP claim links User -> existing walk-in Patient chart
    v_claimed_id := auth_claim_walkin_patient(v_u_walkin_claim, '+966509998877', NULL);
    IF v_claimed_id IS DISTINCT FROM v_pat_walkin THEN
        RAISE EXCEPTION 'FAIL P0-2: auth_claim_walkin_patient returned % instead of %', v_claimed_id, v_pat_walkin;
    END IF;

    RAISE NOTICE 'PASS TEST 2: Pre-auth login resolver, walk-in INSERT RETURNING & OTP chart claim';

    -- =========================================================================
    -- TEST 3 (P0-3): Trigger & Constraint Fixes (CASCADE, Rx PDF, Attachments, AI Scribe)
    -- =========================================================================
    PERFORM set_config('app.current_role', 'Doctor', true);
    PERFORM set_config('app.current_user_id', v_u_doc_comm::TEXT, true);
    PERFORM set_config('app.current_clinic_id', v_clinic_a::TEXT, true);

    -- 3a. Draft Prescription with Item -> DELETE CASCADE MUST SUCCEED
    INSERT INTO prescriptions (clinic_id, encounter_id, patient_id, doctor_id, prescription_number)
    VALUES (v_clinic_a, v_enc1, v_pat1, v_doc_comm, 'RX-DRAFT-1') RETURNING id INTO v_rx_draft;

    INSERT INTO prescription_items (clinic_id, prescription_id, formulary_drug_id, drug_name_snapshot, strength_snapshot, dosage_form_snapshot, dosage_instruction, frequency, duration_days, quantity)
    VALUES (v_clinic_a, v_rx_draft, v_drug1, 'Amoxicillin', '500mg', 'Capsule', '1 cap PO', 'TID', 7, 21);

    DELETE FROM prescriptions WHERE id = v_rx_draft;

    -- 3b. Signed Prescription -> Async PDF NULL -> key SUCCEEDS; second overwrite BLOCKED
    INSERT INTO prescriptions (clinic_id, encounter_id, patient_id, doctor_id, prescription_number)
    VALUES (v_clinic_a, v_enc1, v_pat1, v_doc_comm, 'RX-SIGN-1') RETURNING id INTO v_rx_signed;

    INSERT INTO prescription_items (clinic_id, prescription_id, formulary_drug_id, drug_name_snapshot, strength_snapshot, dosage_form_snapshot, dosage_instruction, frequency, duration_days, quantity)
    VALUES (v_clinic_a, v_rx_signed, v_drug1, 'Amoxicillin', '500mg', 'Capsule', '1 cap PO', 'TID', 7, 21);

    UPDATE prescriptions
    SET status = 'Signed', signed_at = now(), qr_verification_hash = 'qr_hash_123456', digital_signature_hash = 'sig_hash_123456'
    WHERE id = v_rx_signed;

    UPDATE prescriptions SET pdf_storage_key = 'clinical/rx/rx-sign-1.pdf' WHERE id = v_rx_signed;

    v_blocked := FALSE;
    BEGIN
        UPDATE prescriptions SET pdf_storage_key = 'clinical/rx/tampered.pdf' WHERE id = v_rx_signed;
    EXCEPTION WHEN check_violation THEN
        v_blocked := TRUE;
    END;
    IF NOT v_blocked THEN
        RAISE EXCEPTION 'FAIL P0-3: Signed prescription pdf_storage_key allowed second mutation!';
    END IF;

    -- 3c. Draft Invoice with Item -> DELETE CASCADE MUST SUCCEED + Voided Invoice Re-Issue MUST SUCCEED
    INSERT INTO invoices (clinic_id, branch_id, patient_id, appointment_id, invoice_number, idempotency_key, subtotal_amount, discount_amount, taxable_amount, vat_rate_applied, vat_amount, total_amount, patient_responsibility_amount)
    VALUES (v_clinic_a, v_branch_a, v_pat1, v_appt1, 'INV-DRAFT-1', 'idem-inv-draft-1', 200.00, 0.00, 200.00, 0.00, 0.00, 200.00, 200.00)
    RETURNING id INTO v_inv_draft;

    INSERT INTO invoice_items (clinic_id, invoice_id, item_type, description, quantity, unit_price, vat_rate, vat_amount, line_total)
    VALUES (v_clinic_a, v_inv_draft, 'ConsultationFee', 'Video Consult', 1.00, 200.00, 0.00, 0.00, 200.00);

    DELETE FROM invoices WHERE id = v_inv_draft;

    INSERT INTO invoices (clinic_id, branch_id, patient_id, appointment_id, invoice_number, idempotency_key, status, subtotal_amount, discount_amount, taxable_amount, vat_rate_applied, vat_amount, total_amount, patient_responsibility_amount)
    VALUES (v_clinic_a, v_branch_a, v_pat1, v_appt1, 'INV-VOID-1', 'idem-inv-void-1', 'Issued', 200.00, 0.00, 200.00, 0.00, 0.00, 200.00, 200.00)
    RETURNING id INTO v_inv_voidable;

    UPDATE invoices SET status = 'Voided', voided_at = now(), void_reason = 'Rebill with insurance' WHERE id = v_inv_voidable;

    INSERT INTO invoices (clinic_id, branch_id, patient_id, appointment_id, invoice_number, idempotency_key, status, subtotal_amount, discount_amount, taxable_amount, vat_rate_applied, vat_amount, total_amount, patient_responsibility_amount)
    VALUES (v_clinic_a, v_branch_a, v_pat1, v_appt1, 'INV-REISSUE-1', 'idem-inv-reissue-1', 'Issued', 200.00, 0.00, 200.00, 0.00, 0.00, 200.00, 200.00)
    RETURNING id INTO v_inv_reissued;

    -- 3d. Doctor Credential Upload (SCR-040: patient_id IS NULL)
    INSERT INTO medical_attachments (clinic_id, doctor_id, uploaded_by_user_id, category, file_name, mime_type, file_size_bytes, storage_key, sha256_checksum)
    VALUES (v_clinic_a, v_doc_comm, v_u_doc_comm, 'DoctorLicense', 'scfhs.pdf', 'application/pdf', 102400, 'quarantine/doc/scfhs.pdf', repeat('a', 64));

    -- 3e. AI Scribe Start with transcript_encrypted = NULL while Transcribing
    INSERT INTO consent_records (clinic_id, patient_id, signed_by_user_id, consent_type, policy_version, accepted, document_hash)
    VALUES (v_clinic_a, v_pat1, v_u_pat1, 'AIScribe', 'v1.0', TRUE, repeat('b', 64)) RETURNING id INTO v_consent_pat_ai;

    INSERT INTO consent_records (clinic_id, patient_id, signed_by_user_id, consent_type, policy_version, accepted, document_hash)
    VALUES (v_clinic_a, v_pat1, v_u_doc_comm, 'AIScribe', 'v1.0', TRUE, repeat('b', 64)) RETURNING id INTO v_consent_doc_ai;

    INSERT INTO ai_transcripts (clinic_id, video_session_id, patient_consent_id, doctor_consent_id, status, transcript_encrypted)
    VALUES (v_clinic_a, v_vs1, v_consent_pat_ai, v_consent_doc_ai, 'Transcribing', NULL) RETURNING id INTO v_ai_tx;

    v_blocked := FALSE;
    BEGIN
        UPDATE ai_transcripts SET status = 'DraftReady' WHERE id = v_ai_tx;
    EXCEPTION WHEN check_violation THEN
        v_blocked := TRUE;
    END;
    IF NOT v_blocked THEN
        RAISE EXCEPTION 'FAIL P0-3: ai_transcripts allowed DraftReady with NULL transcript_encrypted!';
    END IF;

    -- 3f. Guest In-Call File Share (SCR-006: uploaded_by_user_id IS NULL, strict video_session isolation)
    PERFORM set_config('app.current_role', 'Guest', true);
    PERFORM set_config('app.current_user_id', '', true);
    PERFORM set_config('app.current_clinic_id', v_clinic_a::TEXT, true);
    PERFORM set_config('app.current_video_session_id', v_vs1::TEXT, true);

    INSERT INTO medical_attachments (clinic_id, video_session_id, uploaded_by_participant_id, category, file_name, mime_type, file_size_bytes, storage_key, sha256_checksum)
    VALUES (v_clinic_a, v_vs1, v_guest_part1, 'Other', 'interp-notes.pdf', 'application/pdf', 2048, 'quarantine/guest/notes.pdf', repeat('c', 64));

    SELECT COUNT(*) INTO v_cnt FROM video_sessions;
    IF v_cnt <> 1 THEN
        RAISE EXCEPTION 'FAIL P0-1/Guest: Guest saw % video_sessions (expected strictly 1!)', v_cnt;
    END IF;

    RAISE NOTICE 'PASS TEST 3: Draft CASCADE deletes, async Rx PDF, voided invoice re-issue, Doctor/Guest attachments & AI Scribe';

    -- =========================================================================
    -- TEST 4: Core Invariants (GiST Double-Booking, Expired License, Salaried Payout, Break-Glass 1:1)
    -- =========================================================================
    PERFORM set_config('app.current_role', 'Doctor', true);
    PERFORM set_config('app.current_user_id', v_u_doc_comm::TEXT, true);
    PERFORM set_config('app.current_clinic_id', v_clinic_a::TEXT, true);
    PERFORM set_config('app.current_video_session_id', '', true);

    -- 4a. GiST Double-Booking Prevention (23P01)
    v_blocked := FALSE;
    BEGIN
        INSERT INTO appointments (
            clinic_id, branch_id, department_id, patient_id, doctor_id, booked_by_user_id,
            appointment_number, visit_type, status, scheduled_start_at, scheduled_end_at, buffer_end_at, occupied_range
        ) VALUES (
            v_clinic_a, v_branch_a, v_dept_a, v_pat2, v_doc_comm, v_u_doc_comm,
            'APT-OVERLAP', 'Video', 'Scheduled',
            TIMESTAMPTZ '2026-12-22 10:15:00+00', TIMESTAMPTZ '2026-12-22 10:35:00+00', TIMESTAMPTZ '2026-12-22 10:40:00+00',
            tstzrange(TIMESTAMPTZ '2026-12-22 10:15:00+00', TIMESTAMPTZ '2026-12-22 10:40:00+00', '[)')
        );
    EXCEPTION WHEN exclusion_violation THEN
        v_blocked := TRUE;
    END;
    IF NOT v_blocked THEN
        RAISE EXCEPTION 'FAIL GiST: Overlapping doctor appointment was NOT rejected!';
    END IF;

    -- 4b. Expired Doctor License Booking Guard
    v_blocked := FALSE;
    BEGIN
        INSERT INTO appointments (
            clinic_id, branch_id, department_id, patient_id, doctor_id, booked_by_user_id,
            appointment_number, visit_type, status, scheduled_start_at, scheduled_end_at, buffer_end_at, occupied_range
        ) VALUES (
            v_clinic_a, v_branch_a, v_dept_a, v_pat1, v_doc_exp, v_u_doc_comm,
            'APT-EXPIRED-DOC', 'Video', 'Scheduled',
            TIMESTAMPTZ '2026-12-23 10:00:00+00', TIMESTAMPTZ '2026-12-23 10:20:00+00', TIMESTAMPTZ '2026-12-23 10:25:00+00',
            tstzrange(TIMESTAMPTZ '2026-12-23 10:00:00+00', TIMESTAMPTZ '2026-12-23 10:25:00+00', '[)')
        );
    EXCEPTION WHEN check_violation THEN
        v_blocked := TRUE;
    END;
    IF NOT v_blocked THEN
        RAISE EXCEPTION 'FAIL FR-2.7: Booking expired-license doctor was NOT rejected!';
    END IF;

    -- 4c. Hybrid Salaried Doctor Payout Guard
    v_blocked := FALSE;
    BEGIN
        INSERT INTO doctor_payouts (clinic_id, doctor_id, payout_batch_number, period_start_date, period_end_date, gross_consultation_revenue, commission_rate_percent, clinic_share_amount, doctor_net_payout)
        VALUES (v_clinic_a, v_doc_sal, 'PAY-SAL-1', DATE '2026-12-01', DATE '2026-12-31', 1000.00, 30.00, 700.00, 300.00);
    EXCEPTION WHEN check_violation THEN
        v_blocked := TRUE;
    END;
    IF NOT v_blocked THEN
        RAISE EXCEPTION 'FAIL FR-6.5: Payout for Salaried doctor was NOT rejected!';
    END IF;

    -- 4d. Break-Glass Lookup + 1:1 Critical Audit + Immutable Signed ClinicalNote
    SELECT COUNT(*) INTO v_cnt FROM break_glass_lookup_patient('MRN-0002', NULL);
    IF v_cnt <> 1 THEN
        RAISE EXCEPTION 'FAIL AD-12: Doctor break_glass_lookup_patient failed';
    END IF;

    SELECT audit_log_id, audit_log_created_at
    INTO v_audit_bg_id, v_audit_bg_ts
    FROM emit_audit_log(
        v_clinic_a, v_u_doc_comm, 'Doctor', 'BreakGlassOverride', 'Critical',
        'Patient', v_pat2, v_pat2
    );

    -- Doctor still MUST NOT be able to SELECT from audit_logs directly
    SELECT COUNT(*) INTO v_cnt FROM audit_logs;
    IF v_cnt <> 0 THEN
        RAISE EXCEPTION 'FAIL NFR-2.2: Doctor was able to read % audit_logs rows!', v_cnt;
    END IF;

    INSERT INTO break_glass_events (clinic_id, clinician_user_id, patient_id, audit_log_id, audit_log_created_at, clinical_justification, expires_at)
    VALUES (v_clinic_a, v_u_doc_comm, v_pat2, v_audit_bg_id, v_audit_bg_ts, 'Unconscious emergency triage patient arrival', now() + INTERVAL '30 minutes');

    UPDATE clinical_notes
    SET signed_at = now(), signed_by_doctor_id = v_doc_comm, signature_hash = repeat('d', 64), content_sha256 = repeat('e', 64)
    WHERE id = v_note1;

    v_blocked := FALSE;
    BEGIN
        UPDATE clinical_notes SET subjective = 'Tampered after sign' WHERE id = v_note1;
    EXCEPTION WHEN check_violation THEN
        v_blocked := TRUE;
    END;
    IF NOT v_blocked THEN
        RAISE EXCEPTION 'FAIL FR-4.3: Signed clinical_note allowed overwrite!';
    END IF;

    INSERT INTO note_amendments (clinic_id, clinical_note_id, author_doctor_id, amendment_sequence, section_amended, reason, amendment_text, signature_hash)
    VALUES (v_clinic_a, v_note1, v_doc_comm, 1, 'Plan', 'Added follow-up lab', 'Order CBC in 1 week', repeat('f', 64));

    RAISE NOTICE 'PASS TEST 4: GiST exclusion, expired license, salaried payout, Break-Glass 1:1 & signed SOAP immutability';

    -- =========================================================================
    -- TEST 5 (P1-1 & P0-2): Clinic Admin Privacy Isolation & app_worker Role
    -- =========================================================================
    -- Clinic B Admin MUST NOT see Clinic A's data_privacy_requests!
    PERFORM set_config('app.current_role', 'Admin', true);
    PERFORM set_config('app.current_user_id', v_u_admin_b::TEXT, true);
    PERFORM set_config('app.current_clinic_id', v_clinic_b::TEXT, true);

    SELECT COUNT(*) INTO v_cnt FROM data_privacy_requests WHERE id = v_priv_req_a;
    IF v_cnt <> 0 THEN
        RAISE EXCEPTION 'FAIL P1-1: Clinic B Admin saw Clinic A data_privacy_requests row!';
    END IF;

    -- Switch to dedicated NOBYPASSRLS app_worker login role
    RESET ROLE;
    SET LOCAL ROLE clinic_worker_user;
    PERFORM set_config('app.current_role', '', true);
    PERFORM set_config('app.current_user_id', '', true);
    PERFORM set_config('app.current_clinic_id', '', true);

    SELECT COUNT(*) INTO v_cnt FROM outbox_events;
    IF v_cnt < 1 THEN
        RAISE EXCEPTION 'FAIL P0-2: app_worker could not read queued outbox_events!';
    END IF;

    SELECT COUNT(*) INTO v_cnt FROM appointments;
    IF v_cnt < 3 THEN
        RAISE EXCEPTION 'FAIL P0-2: app_worker cross-clinic sweeper saw only % appointments!', v_cnt;
    END IF;

    -- app_worker MUST NOT be allowed to DELETE audit_logs or clinical_notes
    v_blocked := FALSE;
    BEGIN
        DELETE FROM audit_logs;
    EXCEPTION WHEN insufficient_privilege THEN
        v_blocked := TRUE;
    END;
    IF NOT v_blocked THEN
        RAISE EXCEPTION 'FAIL P0-2: app_worker was allowed to DELETE audit_logs!';
    END IF;

    v_blocked := FALSE;
    BEGIN
        DELETE FROM clinical_notes;
    EXCEPTION WHEN insufficient_privilege THEN
        v_blocked := TRUE;
    END;
    IF NOT v_blocked THEN
        RAISE EXCEPTION 'FAIL P0-2: app_worker was allowed to DELETE clinical_notes!';
    END IF;

    RAISE NOTICE 'PASS TEST 5: Clinic Admin privacy tenant isolation & unspoofable app_worker role verified';
    RAISE NOTICE '=== ALL 5 POSTGRESQL 16 VERIFICATION SUITES PASSED 100%% ===';
END;
$$;

ROLLBACK;
