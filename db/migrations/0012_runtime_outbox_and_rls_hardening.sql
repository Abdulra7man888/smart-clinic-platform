-- =============================================================================
-- Migration 0012: System Architecture Runtime Additions & Runtime Outbox & Security/RLS Hardening
-- Project: Smart Clinic & Telemedicine Platform (PostgreSQL 16+)
-- Strategy: Keeps locked core schema migrations (0001–0011) strictly untouched while
--   applying all runtime infrastructure objects AND closing all P0/P1 RLS,
--   trigger, constraint, and background-worker gaps verified before v1.0 Implementation.
-- =============================================================================

BEGIN;

-- =============================================================================
-- 1. ADDITIVE SCHEMA & ENUM EXTENSIONS (System Architecture Manifest + P0-3 Fixes)
-- =============================================================================

-- 1.1 Configurable Break-Glass TTL per Clinic (AD-12, SCR-062)
ALTER TABLE clinics
    ADD COLUMN IF NOT EXISTS break_glass_ttl_minutes SMALLINT NOT NULL DEFAULT 30
    CHECK (break_glass_ttl_minutes BETWEEN 15 AND 60);

-- 1.2 Attachment Malware Quarantine Scan Status & Extended Ownership (SCR-006, SCR-040)
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'attachment_scan_status') THEN
        CREATE TYPE attachment_scan_status AS ENUM ('PendingScan', 'Clean', 'Infected', 'ScanFailed');
    END IF;
END;
$$;

ALTER TYPE attachment_category ADD VALUE IF NOT EXISTS 'DoctorLicense';
ALTER TYPE attachment_category ADD VALUE IF NOT EXISTS 'DigitalSignature';

ALTER TABLE medical_attachments
    ADD COLUMN IF NOT EXISTS scan_status attachment_scan_status NOT NULL DEFAULT 'PendingScan',
    ADD COLUMN IF NOT EXISTS scanned_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS uploaded_by_participant_id UUID REFERENCES session_participants(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS video_session_id UUID REFERENCES video_sessions(id) ON DELETE RESTRICT,
    ADD COLUMN IF NOT EXISTS doctor_id UUID REFERENCES doctors(id) ON DELETE RESTRICT;

ALTER TABLE medical_attachments
    ALTER COLUMN patient_id DROP NOT NULL,
    ALTER COLUMN uploaded_by_user_id DROP NOT NULL;

ALTER TABLE medical_attachments
    DROP CONSTRAINT IF EXISTS chk_medical_attachments_owner,
    ADD CONSTRAINT chk_medical_attachments_owner CHECK (
        patient_id IS NOT NULL OR doctor_id IS NOT NULL OR video_session_id IS NOT NULL
    );

ALTER TABLE medical_attachments
    DROP CONSTRAINT IF EXISTS chk_medical_attachments_uploader,
    ADD CONSTRAINT chk_medical_attachments_uploader CHECK (
        uploaded_by_user_id IS NOT NULL OR uploaded_by_participant_id IS NOT NULL
    );

CREATE INDEX IF NOT EXISTS idx_medical_attachments_pending_scan
    ON medical_attachments (created_at ASC)
    WHERE scan_status = 'PendingScan';

CREATE INDEX IF NOT EXISTS idx_medical_attachments_doctor
    ON medical_attachments (doctor_id, created_at DESC)
    WHERE doctor_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_medical_attachments_video_session
    ON medical_attachments (video_session_id, created_at DESC)
    WHERE video_session_id IS NOT NULL;

-- 1.3 Walk-In Patient Clinic Registration Support (SCR-048 + Future OTP Claim)
ALTER TABLE patients
    ADD COLUMN IF NOT EXISTS registered_clinic_id UUID REFERENCES clinics(id) ON DELETE RESTRICT;

ALTER TABLE patients
    DROP CONSTRAINT IF EXISTS chk_patients_user_or_guardian,
    ADD CONSTRAINT chk_patients_user_or_guardian CHECK (
        user_id IS NOT NULL
        OR guardian_patient_id IS NOT NULL
        OR registered_clinic_id IS NOT NULL
        OR anonymized_at IS NOT NULL
    );

CREATE INDEX IF NOT EXISTS idx_patients_registered_clinic
    ON patients (registered_clinic_id)
    WHERE registered_clinic_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_patients_unclaimed_walkin_phone
    ON patients (contact_phone)
    WHERE user_id IS NULL AND guardian_patient_id IS NULL AND anonymized_at IS NULL AND contact_phone IS NOT NULL;

-- 1.4 AI Scribe Transcript: Allow NULL transcript_encrypted while Transcribing / Failed
ALTER TABLE ai_transcripts
    ALTER COLUMN transcript_encrypted DROP NOT NULL;

ALTER TABLE ai_transcripts
    DROP CONSTRAINT IF EXISTS chk_ai_transcripts_payload_ready,
    ADD CONSTRAINT chk_ai_transcripts_payload_ready CHECK (
        status IN ('Transcribing', 'Failed') OR transcript_encrypted IS NOT NULL
    );

-- 1.5 Invoices: Allow Re-Invoicing an Appointment / Async Visit After a Prior Invoice Is Voided
DROP INDEX IF EXISTS uq_invoices_appointment_id;
CREATE UNIQUE INDEX uq_invoices_appointment_id
    ON invoices (appointment_id)
    WHERE appointment_id IS NOT NULL
      AND invoice_type IN ('TaxInvoice', 'SimplifiedTaxInvoice')
      AND status <> 'Voided';

DROP INDEX IF EXISTS uq_invoices_async_consultation_id;
CREATE UNIQUE INDEX uq_invoices_async_consultation_id
    ON invoices (async_consultation_id)
    WHERE async_consultation_id IS NOT NULL
      AND invoice_type IN ('TaxInvoice', 'SimplifiedTaxInvoice')
      AND status <> 'Voided';

-- 1.6 Direct PostgreSQL Transactional Outbox + Instant LISTEN/NOTIFY Wake-Up (AD-10)
CREATE TABLE IF NOT EXISTS outbox_events (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id       UUID REFERENCES clinics(id) ON DELETE RESTRICT,
    topic           VARCHAR(100) NOT NULL,
    payload         JSONB NOT NULL,
    idempotency_key VARCHAR(128) UNIQUE,
    status          VARCHAR(20) NOT NULL DEFAULT 'Pending'
                    CHECK (status IN ('Pending', 'Processing', 'Retry', 'Processed', 'DeadLetter')),
    attempts        SMALLINT NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    max_attempts    SMALLINT NOT NULL DEFAULT 10 CHECK (max_attempts > 0),
    next_attempt_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    locked_at       TIMESTAMPTZ,
    last_error      TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    processed_at    TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_outbox_events_poll_ready
    ON outbox_events (next_attempt_at ASC, created_at ASC)
    WHERE status IN ('Pending', 'Retry');

CREATE INDEX IF NOT EXISTS idx_outbox_events_processing_stale
    ON outbox_events (locked_at ASC)
    WHERE status = 'Processing';

CREATE INDEX IF NOT EXISTS idx_outbox_events_dead_letter
    ON outbox_events (created_at DESC)
    WHERE status = 'DeadLetter';

CREATE OR REPLACE FUNCTION notify_outbox_event()
RETURNS TRIGGER
AS $$
BEGIN
    PERFORM pg_notify('outbox_events_channel', NEW.topic);
    RETURN NEW;
END;
$$ LANGUAGE plpgsql SET search_path = pg_catalog, public;

DROP TRIGGER IF EXISTS trg_50_outbox_events_notify ON outbox_events;
CREATE TRIGGER trg_50_outbox_events_notify
    AFTER INSERT ON outbox_events
    FOR EACH ROW
    EXECUTE FUNCTION notify_outbox_event();

-- =============================================================================
-- 2. TRIGGER & INVARIANT FIXES (P0-3 & P1-4)
-- =============================================================================

-- 2.1 Signed Prescription: Allow One-Time Async PDF Upload (NULL -> key) After Sign-Off
CREATE OR REPLACE FUNCTION enforce_prescription_lifecycle()
RETURNS TRIGGER
AS $$
DECLARE
    v_item_count BIGINT;
BEGIN
    IF TG_OP = 'DELETE' THEN
        IF OLD.status <> 'Draft' THEN
            RAISE EXCEPTION 'Prescription (%) in status % cannot be deleted (FR-5.2)', OLD.id, OLD.status
                USING ERRCODE = 'check_violation';
        END IF;
        RETURN OLD;
    END IF;

    IF OLD.status IN ('Dispensed', 'Revoked') THEN
        RAISE EXCEPTION 'Prescription (%) is in terminal status % and is immutable', OLD.id, OLD.status
            USING ERRCODE = 'check_violation';
    END IF;

    IF OLD.status = 'Draft' THEN
        IF NEW.status NOT IN ('Draft', 'Signed') THEN
            RAISE EXCEPTION 'Invalid Prescription transition: Draft -> % (must be Signed first)', NEW.status
                USING ERRCODE = 'check_violation';
        END IF;

        IF NEW.status = 'Signed' THEN
            SELECT COUNT(*) INTO v_item_count
            FROM public.prescription_items
            WHERE prescription_id = NEW.id;

            IF v_item_count < 1 THEN
                RAISE EXCEPTION 'Cannot sign Prescription (%) with zero prescription_items (FR-5.1)', NEW.id
                    USING ERRCODE = 'check_violation';
            END IF;
        END IF;

        RETURN NEW;
    END IF;

    IF OLD.status = 'Signed' THEN
        IF NEW.status NOT IN ('Signed', 'Dispensed', 'Revoked') THEN
            RAISE EXCEPTION 'Invalid Prescription transition: Signed -> %', NEW.status
                USING ERRCODE = 'check_violation';
        END IF;

        IF NEW.clinic_id IS DISTINCT FROM OLD.clinic_id
           OR NEW.encounter_id IS DISTINCT FROM OLD.encounter_id
           OR NEW.patient_id IS DISTINCT FROM OLD.patient_id
           OR NEW.doctor_id IS DISTINCT FROM OLD.doctor_id
           OR NEW.replaces_prescription_id IS DISTINCT FROM OLD.replaces_prescription_id
           OR NEW.prescription_number IS DISTINCT FROM OLD.prescription_number
           OR NEW.qr_verification_hash IS DISTINCT FROM OLD.qr_verification_hash
           OR (OLD.pdf_storage_key IS NOT NULL AND NEW.pdf_storage_key IS DISTINCT FROM OLD.pdf_storage_key)
           OR NEW.digital_signature_hash IS DISTINCT FROM OLD.digital_signature_hash
           OR NEW.signed_at IS DISTINCT FROM OLD.signed_at
           OR NEW.expires_at IS DISTINCT FROM OLD.expires_at
           OR NEW.cds_override_logged IS DISTINCT FROM OLD.cds_override_logged
           OR NEW.cds_override_reason IS DISTINCT FROM OLD.cds_override_reason
        THEN
            RAISE EXCEPTION 'Signed prescription (%) clinical payload and signature metadata are immutable', OLD.id
                USING ERRCODE = 'check_violation';
        END IF;

        IF NEW.status = 'Signed' AND (
            NEW.dispensed_at IS NOT NULL OR NEW.revoked_at IS NOT NULL OR NEW.revocation_reason IS NOT NULL
        ) THEN
            RAISE EXCEPTION 'Dispense or revocation metadata requires transitioning status out of Signed'
                USING ERRCODE = 'check_violation';
        END IF;
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

-- 2.2 Fix ON DELETE CASCADE Crash on Draft Prescription Items Deletion
CREATE OR REPLACE FUNCTION enforce_prescription_items_lock()
RETURNS TRIGGER
AS $$
DECLARE
    v_rx_id     UUID;
    v_rx_status public.prescription_status;
BEGIN
    v_rx_id := CASE WHEN TG_OP = 'DELETE' THEN OLD.prescription_id ELSE NEW.prescription_id END;

    SELECT status INTO v_rx_status
    FROM public.prescriptions
    WHERE id = v_rx_id;

    -- Parent row already removed by permitted Draft DELETE -> ON DELETE CASCADE
    IF TG_OP = 'DELETE' AND NOT FOUND THEN
        RETURN OLD;
    END IF;

    IF v_rx_status IS DISTINCT FROM 'Draft' THEN
        RAISE EXCEPTION 'Cannot % prescription_items when parent prescription (%) is in status %',
            TG_OP, v_rx_id, v_rx_status
            USING ERRCODE = 'check_violation';
    END IF;

    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

-- 2.3 Fix ON DELETE CASCADE Crash on Draft Invoice Items Deletion
CREATE OR REPLACE FUNCTION enforce_invoice_items_lock()
RETURNS TRIGGER
AS $$
DECLARE
    v_inv_id     UUID;
    v_inv_status public.invoice_status;
BEGIN
    v_inv_id := CASE WHEN TG_OP = 'DELETE' THEN OLD.invoice_id ELSE NEW.invoice_id END;

    SELECT status INTO v_inv_status
    FROM public.invoices
    WHERE id = v_inv_id;

    -- Parent row already removed by permitted Draft DELETE -> ON DELETE CASCADE
    IF TG_OP = 'DELETE' AND NOT FOUND THEN
        RETURN OLD;
    END IF;

    IF v_inv_status IS DISTINCT FROM 'Draft' THEN
        RAISE EXCEPTION 'Cannot % invoice_items once parent Invoice (%) is in status % (ZATCA compliance)',
            TG_OP, v_inv_id, v_inv_status
            USING ERRCODE = 'check_violation';
    END IF;

    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

-- 2.4 Guard Doctor Eligibility Also on Appointment Doctor Reassignment
DROP TRIGGER IF EXISTS trg_01_appointments_doctor_eligibility ON appointments;
CREATE TRIGGER trg_01_appointments_doctor_eligibility
    BEFORE INSERT OR UPDATE OF doctor_id ON appointments
    FOR EACH ROW
    EXECUTE FUNCTION enforce_appointment_doctor_eligibility();

-- 2.5 Serialize Concurrent Post-Visit Follow-Up Message Limit Check via FOR UPDATE
CREATE OR REPLACE FUNCTION enforce_follow_up_message_limits()
RETURNS TRIGGER
AS $$
DECLARE
    v_expires_at TIMESTAMPTZ;
    v_msg_limit  SMALLINT;
    v_sent_count INTEGER;
BEGIN
    SELECT follow_up_chat_expires_at, follow_up_message_limit
    INTO v_expires_at, v_msg_limit
    FROM public.encounters
    WHERE id = NEW.encounter_id
    FOR UPDATE;

    IF v_expires_at IS NOT NULL AND now() > v_expires_at THEN
        RAISE EXCEPTION 'Post-visit follow-up chat window for Encounter (%) expired at % (FR-7.2)', NEW.encounter_id, v_expires_at
            USING ERRCODE = 'check_violation';
    END IF;

    IF NEW.sender_role = 'Patient' AND v_msg_limit IS NOT NULL THEN
        SELECT COUNT(*) INTO v_sent_count
        FROM public.follow_up_messages
        WHERE encounter_id = NEW.encounter_id AND sender_role = 'Patient';

        IF v_sent_count >= v_msg_limit THEN
            RAISE EXCEPTION 'Patient follow-up message limit (%) reached for Encounter (%) (FR-7.2)', v_msg_limit, NEW.encounter_id
                USING ERRCODE = 'check_violation';
        END IF;
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

-- =============================================================================
-- 3. DEDICATED LEAST-PRIVILEGE `app_worker` ROLE & SESSION HELPERS (P0-2)
-- =============================================================================

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'app_worker') THEN
        CREATE ROLE app_worker NOLOGIN NOBYPASSRLS NOSUPERUSER NOCREATEDB NOCREATEROLE;
    END IF;
END;
$$;

GRANT USAGE ON SCHEMA public TO app_worker;

-- Narrow worker table grants (explicitly NO DELETE on clinical/financial/audit/compliance tables)
GRANT SELECT ON clinics, branches, departments, rooms, users, patients, staff_members,
                clinic_doctors, department_doctors, consent_templates, consent_records,
                schedule_templates, schedule_overrides, encounters, triage_intakes,
                clinical_notes, note_amendments, diagnoses, allergies, referrals,
                care_plans, formulary_drugs, prescription_items, service_pricings,
                subscription_plans, patient_subscriptions, promo_codes,
                insurance_policies, insurance_claims, doctor_payouts, reviews,
                break_glass_events
    TO app_worker;

GRANT SELECT, INSERT, UPDATE ON
    doctors, appointments, waitlist_entries, waiting_room_entries, video_sessions,
    session_participants, chat_messages, async_consultations, follow_up_messages,
    medical_attachments, care_plan_tasks, prescriptions, lab_orders, lab_results,
    invoices, invoice_items, payments, payment_webhook_events, notifications,
    ai_transcripts, data_privacy_requests, outbox_events
    TO app_worker;

-- Ephemeral outbox retention pruning requires DELETE strictly on outbox_events (never on PHI/financial/audit)
GRANT DELETE ON outbox_events TO app_worker;

GRANT SELECT, INSERT ON audit_logs TO app_worker;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO app_worker;

-- Ensure app_runtime has access to outbox_events (INSERT for enqueueing in API transactions)
GRANT INSERT, SELECT ON outbox_events TO app_runtime;

-- Revoke direct UPDATE/DELETE/TRUNCATE on ALL existing audit_logs child partitions
DO $$
DECLARE
    v_part TEXT;
BEGIN
    FOR v_part IN
        SELECT c.relname
        FROM pg_inherits i
        JOIN pg_class c ON c.oid = i.inhrelid
        JOIN pg_class p ON p.oid = i.inhparent
        WHERE p.relname = 'audit_logs'
    LOOP
        EXECUTE format('REVOKE UPDATE, DELETE, TRUNCATE ON TABLE %I FROM app_runtime, app_worker', v_part);
    END LOOP;
END;
$$;

-- New Session Context & Role Helpers
CREATE OR REPLACE FUNCTION app_current_video_session_id()
RETURNS UUID
AS $$
    SELECT NULLIF(current_setting('app.current_video_session_id', true), '')::UUID;
$$ LANGUAGE sql STABLE PARALLEL SAFE SET search_path = pg_catalog, public;

CREATE OR REPLACE FUNCTION app_is_worker_role()
RETURNS BOOLEAN
AS $$
    SELECT NOT EXISTS (
        SELECT 1 FROM pg_catalog.pg_roles
        WHERE rolname = current_user AND rolsuper = TRUE
    )
    AND pg_has_role(current_user, 'app_worker', 'member');
$$ LANGUAGE sql STABLE PARALLEL SAFE SET search_path = pg_catalog, public;

CREATE OR REPLACE FUNCTION app_session_is_worker_role()
RETURNS BOOLEAN
AS $$
    SELECT NOT EXISTS (
        SELECT 1 FROM pg_catalog.pg_roles
        WHERE rolname = session_user AND rolsuper = TRUE
    )
    AND pg_has_role(session_user, 'app_worker', 'member');
$$ LANGUAGE sql STABLE PARALLEL SAFE SET search_path = pg_catalog, public;

CREATE OR REPLACE FUNCTION app_is_clinic_staff_or_doctor()
RETURNS BOOLEAN
AS $$
    SELECT COALESCE(public.app_current_role(), '') IN (
        'Doctor', 'Nurse', 'Receptionist', 'BillingSpecialist', 'Admin'
    );
$$ LANGUAGE sql STABLE PARALLEL SAFE SET search_path = pg_catalog, public;

-- Update care-relationship helper to recognize walk-in registered_clinic_id & clinic consents
CREATE OR REPLACE FUNCTION app_clinic_has_patient_relationship(p_patient_id UUID)
RETURNS BOOLEAN
AS $$
    SELECT public.app_current_clinic_id() IS NOT NULL AND (
        EXISTS (
            SELECT 1 FROM public.patients p
            WHERE p.id = p_patient_id
              AND p.registered_clinic_id = public.app_current_clinic_id()
        )
        OR EXISTS (
            SELECT 1 FROM public.appointments a
            WHERE a.clinic_id = public.app_current_clinic_id()
              AND a.patient_id = p_patient_id
        )
        OR EXISTS (
            SELECT 1 FROM public.encounters e
            WHERE e.clinic_id = public.app_current_clinic_id()
              AND e.patient_id = p_patient_id
        )
        OR EXISTS (
            SELECT 1 FROM public.async_consultations ac
            WHERE ac.clinic_id = public.app_current_clinic_id()
              AND ac.patient_id = p_patient_id
        )
        OR EXISTS (
            SELECT 1 FROM public.consent_records cr
            WHERE cr.clinic_id = public.app_current_clinic_id()
              AND cr.patient_id = p_patient_id
        )
    );
$$ LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, public;

CREATE OR REPLACE FUNCTION app_can_access_video_session_as_patient(p_video_session_id UUID)
RETURNS BOOLEAN
AS $$
    SELECT EXISTS (
        SELECT 1
        FROM public.video_sessions vs
        JOIN public.appointments a ON a.id = vs.appointment_id
        WHERE vs.id = p_video_session_id
          AND public.app_can_access_patient_as_self_or_guardian(a.patient_id)
    );
$$ LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, public;

-- =============================================================================
-- 4. NARROW `SECURITY DEFINER` PRE-AUTH, GUEST, WALK-IN & BREAK-GLASS RESOLVERS
-- =============================================================================

-- 4.1 POST /auth/refresh resolver under user_sessions RLS
CREATE OR REPLACE FUNCTION auth_resolve_refresh_session(p_refresh_token_hash VARCHAR(64))
RETURNS TABLE (
    session_id  UUID,
    user_id     UUID,
    user_role   public.user_role,
    expires_at  TIMESTAMPTZ,
    revoked_at  TIMESTAMPTZ
)
AS $$
    SELECT
        us.id AS session_id,
        us.user_id,
        u.role AS user_role,
        us.expires_at,
        us.revoked_at
    FROM public.user_sessions us
    JOIN public.users u ON u.id = us.user_id
    WHERE us.refresh_token_hash = p_refresh_token_hash;
$$ LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, public;

-- 4.2 POST /auth/login / SSO / MFA context resolver under staff_members & patients RLS
CREATE OR REPLACE FUNCTION auth_resolve_login_context(p_user_id UUID)
RETURNS TABLE (
    patient_id      UUID,
    doctor_id       UUID,
    staff_member_id UUID,
    staff_clinic_id UUID,
    staff_branch_id UUID,
    staff_role      public.staff_role
)
AS $$
    SELECT
        (SELECT p.id FROM public.patients p WHERE p.user_id = p_user_id LIMIT 1) AS patient_id,
        (SELECT d.id FROM public.doctors d WHERE d.user_id = p_user_id LIMIT 1) AS doctor_id,
        sm.id AS staff_member_id,
        sm.clinic_id AS staff_clinic_id,
        sm.branch_id AS staff_branch_id,
        sm.staff_role
    FROM public.users u
    LEFT JOIN public.staff_members sm ON sm.user_id = u.id AND sm.is_active = TRUE
    WHERE u.id = p_user_id;
$$ LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, public;

-- 4.3 Atomic Walk-In Patient Chart Claim on Future Self-Signup OTP Verification (SCR-002)
CREATE OR REPLACE FUNCTION auth_claim_walkin_patient(
    p_user_id          UUID,
    p_contact_phone    VARCHAR(32),
    p_national_id_hash VARCHAR(64) DEFAULT NULL
)
RETURNS UUID
AS $$
DECLARE
    v_patient_id UUID;
    v_match_cnt  INTEGER;
BEGIN
    IF p_user_id IS NULL THEN
        RAISE EXCEPTION 'p_user_id is required to claim a walk-in patient profile'
            USING ERRCODE = 'check_violation';
    END IF;

    -- Prefer exact National ID blind-index match when provided
    IF p_national_id_hash IS NOT NULL THEN
        SELECT id INTO v_patient_id
        FROM public.patients
        WHERE national_id_hash = p_national_id_hash
          AND user_id IS NULL
          AND guardian_patient_id IS NULL
          AND anonymized_at IS NULL
        FOR UPDATE;

        IF FOUND THEN
            UPDATE public.patients
            SET user_id = p_user_id, updated_at = now()
            WHERE id = v_patient_id;
            RETURN v_patient_id;
        END IF;
    END IF;

    -- Otherwise claim ONLY if there is an unambiguous single unclaimed phone match
    IF p_contact_phone IS NOT NULL THEN
        SELECT COUNT(*) INTO v_match_cnt
        FROM public.patients
        WHERE contact_phone = p_contact_phone
          AND user_id IS NULL
          AND guardian_patient_id IS NULL
          AND anonymized_at IS NULL;

        IF v_match_cnt = 1 THEN
            SELECT id INTO v_patient_id
            FROM public.patients
            WHERE contact_phone = p_contact_phone
              AND user_id IS NULL
              AND guardian_patient_id IS NULL
              AND anonymized_at IS NULL
            FOR UPDATE;

            UPDATE public.patients
            SET user_id = p_user_id, updated_at = now()
            WHERE id = v_patient_id;
            RETURN v_patient_id;
        END IF;
    END IF;

    RETURN NULL;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

-- 4.4 SCR-006 Guest Invite Resolver Under session_participants RLS
CREATE OR REPLACE FUNCTION resolve_guest_invite(p_invite_token_hash VARCHAR(64))
RETURNS TABLE (
    participant_id      UUID,
    clinic_id           UUID,
    video_session_id    UUID,
    participant_role    public.participant_role,
    display_name        VARCHAR(150),
    invite_expires_at   TIMESTAMPTZ,
    session_status      public.video_session_status,
    clinic_name         VARCHAR(200),
    doctor_display_name VARCHAR(200)
)
AS $$
    SELECT
        sp.id AS participant_id,
        sp.clinic_id,
        sp.video_session_id,
        sp.participant_role,
        sp.display_name,
        sp.invite_expires_at,
        vs.status AS session_status,
        c.name AS clinic_name,
        u.full_name AS doctor_display_name
    FROM public.session_participants sp
    JOIN public.video_sessions vs ON vs.id = sp.video_session_id
    JOIN public.appointments a ON a.id = vs.appointment_id
    JOIN public.clinics c ON c.id = sp.clinic_id
    JOIN public.doctors d ON d.id = a.doctor_id
    JOIN public.users u ON u.id = d.user_id
    WHERE sp.invite_token_hash = p_invite_token_hash;
$$ LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, public;

-- 4.5 SCR-037 -> SCR-007 Break-Glass Emergency Patient Lookup (Doctor/Nurse Only)
CREATE OR REPLACE FUNCTION break_glass_lookup_patient(
    p_mrn              VARCHAR(32) DEFAULT NULL,
    p_national_id_hash VARCHAR(64) DEFAULT NULL
)
RETURNS TABLE (
    patient_id            UUID,
    mrn                   VARCHAR(32),
    patient_initials      TEXT,
    has_care_relationship BOOLEAN
)
AS $$
BEGIN
    IF COALESCE(public.app_current_role(), '') NOT IN ('Doctor', 'Nurse') THEN
        RAISE EXCEPTION 'break_glass_lookup_patient is restricted to authorized clinicians (Doctor/Nurse)'
            USING ERRCODE = 'insufficient_privilege';
    END IF;

    IF p_mrn IS NULL AND p_national_id_hash IS NULL THEN
        RAISE EXCEPTION 'Either mrn or national_id_hash must be supplied'
            USING ERRCODE = 'check_violation';
    END IF;

    RETURN QUERY
    SELECT
        p.id AS patient_id,
        p.mrn,
        UPPER(LEFT(p.first_name, 1)) || '.' || UPPER(LEFT(p.last_name, 1)) || '.' AS patient_initials,
        public.app_clinic_has_patient_relationship(p.id) AS has_care_relationship
    FROM public.patients p
    WHERE p.anonymized_at IS NULL
      AND (
          (p_mrn IS NOT NULL AND p.mrn = p_mrn)
          OR (p_national_id_hash IS NOT NULL AND p.national_id_hash = p_national_id_hash)
      )
    LIMIT 1;
END;
$$ LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path = pg_catalog, public;

-- 4.6 Harden GDPR/PDPL Anonymization Procedure (Internal Auth + Clinic Scoping + Dependent Audit)
CREATE OR REPLACE FUNCTION patient_anonymize_pii(
    p_patient_id    UUID,
    p_request_id    UUID,
    p_actor_user_id UUID
)
RETURNS VOID
AS $$
DECLARE
    v_user_id         UUID;
    v_dependent_count INTEGER;
    v_actor_role      TEXT;
    v_clinic_id       UUID;
BEGIN
    -- Strict internal authorization check (never rely on caller trust alone;
    -- uses session_user for worker check because SECURITY DEFINER switches current_user to owner)
    IF NOT (
        COALESCE(public.app_current_role(), '') = 'Admin'
        OR public.app_is_platform_admin()
        OR public.app_session_is_worker_role()
    ) THEN
        RAISE EXCEPTION 'patient_anonymize_pii requires Admin, PlatformAdmin, or app_worker authorization'
            USING ERRCODE = 'insufficient_privilege';
    END IF;

    -- Clinic Admin cannot anonymize patients outside their clinic care relationship
    IF COALESCE(public.app_current_role(), '') = 'Admin'
       AND NOT public.app_is_platform_admin()
       AND NOT public.app_session_is_worker_role()
       AND NOT public.app_clinic_has_patient_relationship(p_patient_id)
    THEN
        RAISE EXCEPTION 'Clinic Admin is not authorized to anonymize patient (%) outside clinic scope', p_patient_id
            USING ERRCODE = 'insufficient_privilege';
    END IF;

    SELECT user_id INTO v_user_id
    FROM public.patients
    WHERE id = p_patient_id;

    IF NOT FOUND THEN
        RAISE EXCEPTION 'Patient (%) not found for anonymization', p_patient_id;
    END IF;

    SELECT COUNT(*) INTO v_dependent_count
    FROM public.patients
    WHERE guardian_patient_id = p_patient_id AND anonymized_at IS NULL;

    -- 1. Scrub mutable PII on patients while preserving MRN/UUID link for statutory EHR retention
    UPDATE public.patients
    SET first_name                  = 'Anonymized',
        last_name                   = 'Patient',
        full_name_ar                = 'مريض مجهول الهوية',
        national_id_type            = NULL,
        national_id_encrypted       = NULL,
        national_id_hash            = NULL,
        contact_email               = NULL,
        contact_phone               = NULL,
        address_encrypted           = NULL,
        emergency_contact_name      = NULL,
        emergency_contact_phone     = NULL,
        emergency_contact_relation  = NULL,
        preferred_pharmacy_name     = NULL,
        preferred_pharmacy_id       = NULL,
        anonymized_at               = now()
    WHERE id = p_patient_id;

    -- 2. Scrub insurance policy PII & card image keys while preserving FK for historical claims
    UPDATE public.insurance_policies
    SET policy_number_encrypted = NULL,
        policy_number_hash      = NULL,
        member_id_encrypted     = NULL,
        member_id_hash          = NULL,
        card_front_storage_key  = NULL,
        card_back_storage_key   = NULL,
        is_primary              = FALSE,
        is_active               = FALSE,
        anonymized_at           = now()
    WHERE patient_id = p_patient_id;

    -- 3. Delete tokenized saved payment methods
    DELETE FROM public.saved_payment_methods WHERE patient_id = p_patient_id;

    -- 4. Revoke active sessions, verification tokens, and scrub users PII
    IF v_user_id IS NOT NULL THEN
        DELETE FROM public.user_sessions WHERE user_id = v_user_id;
        DELETE FROM public.auth_verification_tokens WHERE user_id = v_user_id;

        UPDATE public.users
        SET email                       = NULL,
            phone                       = NULL,
            password_hash               = NULL,
            sso_subject_id              = NULL,
            full_name                   = 'Anonymized User',
            full_name_ar                = 'مستخدم مجهول الهوية',
            avatar_url                  = NULL,
            mfa_enabled                 = FALSE,
            mfa_secret_encrypted        = NULL,
            mfa_backup_codes_encrypted  = NULL,
            account_status              = 'Anonymized',
            anonymized_at               = now()
        WHERE id = v_user_id;
    END IF;

    -- 5. Mark privacy request as PartiallyRetained
    UPDATE public.data_privacy_requests
    SET status                      = 'PartiallyRetained',
        statutory_retention_note    = CASE
            WHEN v_dependent_count > 0 THEN
                format('Direct PII scrubbed. %s active dependent profile(s) require separate guardian reassignment or erasure review. Statutory EHR, ZATCA invoices, and PHI audit logs retained.', v_dependent_count)
            ELSE
                'Direct PII, insurance identifiers, active sessions, verification tokens, and saved cards scrubbed. Signed clinical notes, prescriptions, ZATCA invoices, and PHI audit logs retained under statutory healthcare & tax law.'
            END,
        completed_at                = now(),
        processed_by_user_id        = p_actor_user_id
    WHERE id = p_request_id;

    v_actor_role := CASE
        WHEN public.app_session_is_worker_role() THEN 'SystemWorker'
        WHEN public.app_is_platform_admin() THEN 'PlatformAdmin'
        ELSE COALESCE(public.app_current_role(), 'Admin')
    END;
    v_clinic_id := public.app_current_clinic_id();

    -- 6. Append immutable compliance AuditLog record (scoped to clinic if initiated by Clinic Admin)
    INSERT INTO public.audit_logs (
        clinic_id, actor_user_id, actor_role, action, severity,
        target_entity_type, target_entity_id, patient_id, outcome, metadata
    ) VALUES (
        v_clinic_id, p_actor_user_id, v_actor_role, 'ErasureCompleted', 'High',
        'Patient', p_patient_id, p_patient_id, 'Success',
        jsonb_build_object(
            'privacy_request_id', p_request_id,
            'mode', 'PIIAnonymizedStatutoryRetained',
            'active_dependents_remaining', v_dependent_count
        )
    );
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

-- 4.7 Narrow SECURITY DEFINER Audit Emitter (Returns (id, created_at) without exposing audit_logs SELECT to non-Admins)
CREATE OR REPLACE FUNCTION emit_audit_log(
    p_clinic_id          UUID,
    p_actor_user_id      UUID,
    p_actor_role         VARCHAR(40),
    p_action             public.audit_action,
    p_severity           public.audit_severity,
    p_target_entity_type VARCHAR(64),
    p_target_entity_id   UUID,
    p_patient_id         UUID DEFAULT NULL,
    p_ip_address         INET DEFAULT NULL,
    p_user_agent         TEXT DEFAULT NULL,
    p_request_id         UUID DEFAULT NULL,
    p_http_method        VARCHAR(10) DEFAULT NULL,
    p_http_path          VARCHAR(255) DEFAULT NULL,
    p_outcome            VARCHAR(24) DEFAULT 'Success',
    p_metadata           JSONB DEFAULT '{}'::jsonb
)
RETURNS TABLE (
    audit_log_id         UUID,
    audit_log_created_at TIMESTAMPTZ
)
AS $$
    INSERT INTO public.audit_logs (
        clinic_id, actor_user_id, actor_role, action, severity,
        target_entity_type, target_entity_id, patient_id,
        ip_address, user_agent, request_id, http_method, http_path, outcome, metadata
    ) VALUES (
        p_clinic_id, p_actor_user_id, p_actor_role, p_action, p_severity,
        p_target_entity_type, p_target_entity_id, p_patient_id,
        p_ip_address, p_user_agent, p_request_id, p_http_method, p_http_path, p_outcome, p_metadata
    )
    RETURNING id AS audit_log_id, created_at AS audit_log_created_at;
$$ LANGUAGE sql SECURITY DEFINER SET search_path = pg_catalog, public;

GRANT EXECUTE ON FUNCTION
    app_current_video_session_id(),
    app_is_worker_role(),
    app_session_is_worker_role(),
    app_is_clinic_staff_or_doctor(),
    app_can_access_video_session_as_patient(UUID),
    auth_resolve_refresh_session(VARCHAR),
    auth_resolve_login_context(UUID),
    auth_claim_walkin_patient(UUID, VARCHAR, VARCHAR),
    resolve_guest_invite(VARCHAR),
    break_glass_lookup_patient(VARCHAR, VARCHAR),
    emit_audit_log(UUID, UUID, VARCHAR, public.audit_action, public.audit_severity, VARCHAR, UUID, UUID, INET, TEXT, UUID, VARCHAR, VARCHAR, VARCHAR, JSONB),
    patient_anonymize_pii(UUID, UUID, UUID)
    TO app_runtime, app_worker;

-- =============================================================================
-- 5. HARDENED ROW-LEVEL SECURITY OVERHAUL (Fixes P0-1, P0-2, P1-1)
-- =============================================================================

-- 5.1 Strictly Clinic-Scoped Operational Tables (+ worker & staff login support)
DROP POLICY IF EXISTS rls_clinic_isolation_staff_members ON staff_members;
CREATE POLICY rls_select_staff_members ON staff_members
    FOR SELECT
    USING (
        (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
        OR user_id = app_current_user_id()
        OR app_is_platform_admin()
        OR app_is_worker_role()
    );
CREATE POLICY rls_write_staff_members ON staff_members
    FOR ALL
    USING ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_platform_admin())
    WITH CHECK ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_platform_admin());

DO $$
DECLARE
    v_tbl TEXT;
BEGIN
    FOREACH v_tbl IN ARRAY ARRAY[
        'rooms',
        'promo_codes',
        'doctor_payouts',
        'break_glass_events',
        'payment_webhook_events'
    ]
    LOOP
        EXECUTE format('DROP POLICY IF EXISTS %I ON %I', 'rls_clinic_isolation_' || v_tbl, v_tbl);
        EXECUTE format(
            'CREATE POLICY %I ON %I USING ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_platform_admin() OR app_is_worker_role()) WITH CHECK ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_platform_admin() OR app_is_worker_role())',
            'rls_clinic_isolation_' || v_tbl, v_tbl
        );
    END LOOP;
END;
$$;

-- 5.2 Hybrid Clinical & Financial Tables — Clinician/Staff-Only Writes (ZERO Patient Cross-Tenant Leak!)
DO $$
DECLARE
    v_tbl TEXT;
BEGIN
    FOREACH v_tbl IN ARRAY ARRAY[
        'encounters',
        'clinical_notes',
        'diagnoses',
        'referrals',
        'care_plans',
        'lab_orders',
        'lab_results',
        'insurance_claims'
    ]
    LOOP
        EXECUTE format('DROP POLICY IF EXISTS %I ON %I', 'rls_select_' || v_tbl, v_tbl);
        EXECUTE format('DROP POLICY IF EXISTS %I ON %I', 'rls_insert_' || v_tbl, v_tbl);
        EXECUTE format('DROP POLICY IF EXISTS %I ON %I', 'rls_update_' || v_tbl, v_tbl);
        EXECUTE format('DROP POLICY IF EXISTS %I ON %I', 'rls_delete_' || v_tbl, v_tbl);

        EXECUTE format(
            $pol$
            CREATE POLICY %I ON %I
            FOR SELECT
            USING (
                (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
                OR (app_current_role() = 'Patient' AND app_can_access_patient_as_self_or_guardian(patient_id))
                OR (app_current_role() IN ('Doctor', 'Nurse') AND app_break_glass_patient_id() = patient_id)
                OR app_is_platform_admin()
                OR app_is_worker_role()
            )
            $pol$,
            'rls_select_' || v_tbl, v_tbl
        );

        EXECUTE format(
            $pol$
            CREATE POLICY %I ON %I
            FOR INSERT
            WITH CHECK (
                (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
                OR app_is_worker_role()
            )
            $pol$,
            'rls_insert_' || v_tbl, v_tbl
        );

        EXECUTE format(
            $pol$
            CREATE POLICY %I ON %I
            FOR UPDATE
            USING (
                (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
                OR app_is_worker_role()
            )
            WITH CHECK (
                (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
                OR app_is_worker_role()
            )
            $pol$,
            'rls_update_' || v_tbl, v_tbl
        );

        EXECUTE format(
            $pol$
            CREATE POLICY %I ON %I
            FOR DELETE
            USING (
                (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
                OR app_is_worker_role()
            )
            $pol$,
            'rls_delete_' || v_tbl, v_tbl
        );
    END LOOP;
END;
$$;

-- 5.3 Hybrid Tables — Patient Self/Guardian Writable (Strict Patient Isolation Even When X-Clinic-Id Is Set!)
DO $$
DECLARE
    v_tbl TEXT;
BEGIN
    FOREACH v_tbl IN ARRAY ARRAY[
        'appointments',
        'waitlist_entries',
        'waiting_room_entries',
        'async_consultations',
        'triage_intakes',
        'care_plan_tasks',
        'follow_up_messages',
        'patient_subscriptions',
        'invoices',
        'payments',
        'reviews'
    ]
    LOOP
        EXECUTE format('DROP POLICY IF EXISTS %I ON %I', 'rls_select_' || v_tbl, v_tbl);
        EXECUTE format('DROP POLICY IF EXISTS %I ON %I', 'rls_insert_' || v_tbl, v_tbl);
        EXECUTE format('DROP POLICY IF EXISTS %I ON %I', 'rls_update_' || v_tbl, v_tbl);
        EXECUTE format('DROP POLICY IF EXISTS %I ON %I', 'rls_delete_' || v_tbl, v_tbl);

        EXECUTE format(
            $pol$
            CREATE POLICY %I ON %I
            FOR SELECT
            USING (
                (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
                OR (app_current_role() = 'Patient' AND app_can_access_patient_as_self_or_guardian(patient_id))
                OR (app_current_role() IN ('Doctor', 'Nurse') AND app_break_glass_patient_id() = patient_id)
                OR app_is_platform_admin()
                OR app_is_worker_role()
            )
            $pol$,
            'rls_select_' || v_tbl, v_tbl
        );

        EXECUTE format(
            $pol$
            CREATE POLICY %I ON %I
            FOR INSERT
            WITH CHECK (
                (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
                OR (app_current_role() = 'Patient' AND app_can_access_patient_as_self_or_guardian(patient_id))
                OR app_is_worker_role()
            )
            $pol$,
            'rls_insert_' || v_tbl, v_tbl
        );

        EXECUTE format(
            $pol$
            CREATE POLICY %I ON %I
            FOR UPDATE
            USING (
                (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
                OR (app_current_role() = 'Patient' AND app_can_access_patient_as_self_or_guardian(patient_id))
                OR app_is_worker_role()
            )
            WITH CHECK (
                (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
                OR (app_current_role() = 'Patient' AND app_can_access_patient_as_self_or_guardian(patient_id))
                OR app_is_worker_role()
            )
            $pol$,
            'rls_update_' || v_tbl, v_tbl
        );

        EXECUTE format(
            $pol$
            CREATE POLICY %I ON %I
            FOR DELETE
            USING (
                (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
                OR app_is_worker_role()
            )
            $pol$,
            'rls_delete_' || v_tbl, v_tbl
        );
    END LOOP;
END;
$$;

-- 5.4 Prescriptions (Doctors create/delete drafts; Patients can update selected pharmacy on own Signed Rx)
DROP POLICY IF EXISTS rls_select_prescriptions ON prescriptions;
DROP POLICY IF EXISTS rls_insert_prescriptions ON prescriptions;
DROP POLICY IF EXISTS rls_update_prescriptions ON prescriptions;
DROP POLICY IF EXISTS rls_delete_prescriptions ON prescriptions;

CREATE POLICY rls_select_prescriptions ON prescriptions
    FOR SELECT
    USING (
        (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
        OR (app_current_role() = 'Patient' AND app_can_access_patient_as_self_or_guardian(patient_id))
        OR (app_current_role() IN ('Doctor', 'Nurse') AND app_break_glass_patient_id() = patient_id)
        OR app_is_platform_admin()
        OR app_is_worker_role()
    );
CREATE POLICY rls_insert_prescriptions ON prescriptions
    FOR INSERT
    WITH CHECK ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_worker_role());
CREATE POLICY rls_update_prescriptions ON prescriptions
    FOR UPDATE
    USING (
        (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
        OR (app_current_role() = 'Patient' AND app_can_access_patient_as_self_or_guardian(patient_id))
        OR app_is_worker_role()
    )
    WITH CHECK (
        (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
        OR (app_current_role() = 'Patient' AND app_can_access_patient_as_self_or_guardian(patient_id))
        OR app_is_worker_role()
    );
CREATE POLICY rls_delete_prescriptions ON prescriptions
    FOR DELETE
    USING ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_worker_role());

-- 5.5 Live Video Sessions, Session Participants, In-Call Chat & AI Transcripts (Patient + Guest Scoped)
DROP POLICY IF EXISTS rls_clinic_isolation_video_sessions ON video_sessions;
CREATE POLICY rls_select_video_sessions ON video_sessions
    FOR SELECT
    USING (
        (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
        OR (app_current_role() = 'Patient' AND app_can_access_video_session_as_patient(id))
        OR (app_current_role() = 'Guest' AND id = app_current_video_session_id())
        OR app_is_worker_role()
    );
CREATE POLICY rls_insert_video_sessions ON video_sessions
    FOR INSERT
    WITH CHECK ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_worker_role());
CREATE POLICY rls_update_video_sessions ON video_sessions
    FOR UPDATE
    USING (
        (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
        OR (app_current_role() = 'Patient' AND app_can_access_video_session_as_patient(id))
        OR (app_current_role() = 'Guest' AND id = app_current_video_session_id())
        OR app_is_worker_role()
    )
    WITH CHECK (
        (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
        OR (app_current_role() = 'Patient' AND app_can_access_video_session_as_patient(id))
        OR (app_current_role() = 'Guest' AND id = app_current_video_session_id())
        OR app_is_worker_role()
    );

DROP POLICY IF EXISTS rls_clinic_isolation_session_participants ON session_participants;
CREATE POLICY rls_select_session_participants ON session_participants
    FOR SELECT
    USING (
        (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
        OR (app_current_role() = 'Patient' AND (user_id = app_current_user_id() OR app_can_access_video_session_as_patient(video_session_id)))
        OR (app_current_role() = 'Guest' AND video_session_id = app_current_video_session_id())
        OR app_is_worker_role()
    );
CREATE POLICY rls_insert_session_participants ON session_participants
    FOR INSERT
    WITH CHECK ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_worker_role());
CREATE POLICY rls_update_session_participants ON session_participants
    FOR UPDATE
    USING (
        (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
        OR (app_current_role() = 'Patient' AND (user_id = app_current_user_id() OR app_can_access_video_session_as_patient(video_session_id)))
        OR (app_current_role() = 'Guest' AND video_session_id = app_current_video_session_id())
        OR app_is_worker_role()
    )
    WITH CHECK (
        (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
        OR (app_current_role() = 'Patient' AND (user_id = app_current_user_id() OR app_can_access_video_session_as_patient(video_session_id)))
        OR (app_current_role() = 'Guest' AND video_session_id = app_current_video_session_id())
        OR app_is_worker_role()
    );

DROP POLICY IF EXISTS rls_clinic_isolation_chat_messages ON chat_messages;
CREATE POLICY rls_select_chat_messages ON chat_messages
    FOR SELECT
    USING (
        (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
        OR (app_current_role() = 'Patient' AND app_can_access_video_session_as_patient(video_session_id))
        OR (app_current_role() = 'Guest' AND video_session_id = app_current_video_session_id())
        OR app_is_worker_role()
    );
CREATE POLICY rls_insert_chat_messages ON chat_messages
    FOR INSERT
    WITH CHECK (
        (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
        OR (app_current_role() = 'Patient' AND app_can_access_video_session_as_patient(video_session_id))
        OR (app_current_role() = 'Guest' AND video_session_id = app_current_video_session_id())
        OR app_is_worker_role()
    );

DROP POLICY IF EXISTS rls_clinic_isolation_ai_transcripts ON ai_transcripts;
CREATE POLICY rls_clinic_isolation_ai_transcripts ON ai_transcripts
    USING ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_worker_role())
    WITH CHECK ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_worker_role());

-- 5.6 Child Tables: note_amendments, prescription_items, invoice_items
DROP POLICY IF EXISTS rls_select_note_amendments ON note_amendments;
DROP POLICY IF EXISTS rls_insert_note_amendments ON note_amendments;
CREATE POLICY rls_select_note_amendments ON note_amendments
    FOR SELECT
    USING (
        (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
        OR EXISTS (
            SELECT 1 FROM clinical_notes cn
            WHERE cn.id = note_amendments.clinical_note_id
              AND (
                  (app_current_role() = 'Patient' AND app_can_access_patient_as_self_or_guardian(cn.patient_id))
                  OR (app_current_role() IN ('Doctor', 'Nurse') AND app_break_glass_patient_id() = cn.patient_id)
              )
        )
        OR app_is_worker_role()
    );
CREATE POLICY rls_insert_note_amendments ON note_amendments
    FOR INSERT
    WITH CHECK ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_worker_role());

DROP POLICY IF EXISTS rls_select_prescription_items ON prescription_items;
DROP POLICY IF EXISTS rls_write_prescription_items ON prescription_items;
CREATE POLICY rls_select_prescription_items ON prescription_items
    FOR SELECT
    USING (
        (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
        OR EXISTS (
            SELECT 1 FROM prescriptions rx
            WHERE rx.id = prescription_items.prescription_id
              AND (
                  (app_current_role() = 'Patient' AND app_can_access_patient_as_self_or_guardian(rx.patient_id))
                  OR (app_current_role() IN ('Doctor', 'Nurse') AND app_break_glass_patient_id() = rx.patient_id)
              )
        )
        OR app_is_worker_role()
    );
CREATE POLICY rls_insert_prescription_items ON prescription_items
    FOR INSERT
    WITH CHECK ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_worker_role());
CREATE POLICY rls_update_prescription_items ON prescription_items
    FOR UPDATE
    USING ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_worker_role())
    WITH CHECK ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_worker_role());
CREATE POLICY rls_delete_prescription_items ON prescription_items
    FOR DELETE
    USING ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_worker_role());

DROP POLICY IF EXISTS rls_select_invoice_items ON invoice_items;
DROP POLICY IF EXISTS rls_write_invoice_items ON invoice_items;
CREATE POLICY rls_select_invoice_items ON invoice_items
    FOR SELECT
    USING (
        (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
        OR EXISTS (
            SELECT 1 FROM invoices inv
            WHERE inv.id = invoice_items.invoice_id
              AND app_current_role() = 'Patient'
              AND app_can_access_patient_as_self_or_guardian(inv.patient_id)
        )
        OR app_is_worker_role()
    );
CREATE POLICY rls_insert_invoice_items ON invoice_items
    FOR INSERT
    WITH CHECK (
        (app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id())
        OR (
            app_current_role() = 'Patient'
            AND EXISTS (
                SELECT 1 FROM invoices inv
                WHERE inv.id = invoice_items.invoice_id
                  AND inv.status = 'Draft'
                  AND app_can_access_patient_as_self_or_guardian(inv.patient_id)
            )
        )
        OR app_is_worker_role()
    );
CREATE POLICY rls_update_invoice_items ON invoice_items
    FOR UPDATE
    USING ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_worker_role())
    WITH CHECK ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_worker_role());
CREATE POLICY rls_delete_invoice_items ON invoice_items
    FOR DELETE
    USING ((app_is_clinic_staff_or_doctor() AND clinic_id = app_current_clinic_id()) OR app_is_worker_role());

-- 5.7 Patients, Consent Records, Medical Attachments, Privacy Requests, Notifications & Outbox
DROP POLICY IF EXISTS rls_patients_select ON patients;
CREATE POLICY rls_patients_select ON patients
    FOR SELECT
    USING (
        id = app_current_patient_id()
        OR guardian_patient_id = app_current_patient_id()
        OR user_id = app_current_user_id()
        OR (
            app_is_clinic_staff_or_doctor()
            AND (
                registered_clinic_id = app_current_clinic_id()
                OR app_clinic_has_patient_relationship(id)
            )
        )
        OR (app_current_role() IN ('Doctor', 'Nurse') AND app_break_glass_patient_id() = id)
        OR app_is_platform_admin()
        OR app_is_worker_role()
    );

DROP POLICY IF EXISTS rls_patients_insert ON patients;
CREATE POLICY rls_patients_insert ON patients
    FOR INSERT
    WITH CHECK (
        user_id = app_current_user_id()
        OR guardian_patient_id = app_current_patient_id()
        OR (app_current_role() IN ('Receptionist', 'Admin') AND registered_clinic_id = app_current_clinic_id())
        OR app_is_platform_admin()
    );

DROP POLICY IF EXISTS rls_patients_update ON patients;
CREATE POLICY rls_patients_update ON patients
    FOR UPDATE
    USING (
        id = app_current_patient_id()
        OR guardian_patient_id = app_current_patient_id()
        OR user_id = app_current_user_id()
        OR (
            app_current_role() IN ('Receptionist', 'Nurse', 'Admin')
            AND (
                registered_clinic_id = app_current_clinic_id()
                OR app_clinic_has_patient_relationship(id)
            )
        )
        OR app_is_platform_admin()
        OR app_is_worker_role()
    )
    WITH CHECK (
        id = app_current_patient_id()
        OR guardian_patient_id = app_current_patient_id()
        OR user_id = app_current_user_id()
        OR (
            app_current_role() IN ('Receptionist', 'Nurse', 'Admin')
            AND (
                registered_clinic_id = app_current_clinic_id()
                OR app_clinic_has_patient_relationship(id)
            )
        )
        OR app_is_platform_admin()
        OR app_is_worker_role()
    );

DROP POLICY IF EXISTS rls_consent_records_access ON consent_records;
CREATE POLICY rls_consent_records_select ON consent_records
    FOR SELECT
    USING (
        app_can_access_patient_as_self_or_guardian(patient_id)
        OR (app_is_clinic_staff_or_doctor() AND clinic_id IS NOT NULL AND clinic_id = app_current_clinic_id())
        OR app_is_platform_admin()
        OR app_is_worker_role()
    );
CREATE POLICY rls_consent_records_write ON consent_records
    FOR ALL
    USING (
        app_can_access_patient_as_self_or_guardian(patient_id)
        OR (app_is_clinic_staff_or_doctor() AND clinic_id IS NOT NULL AND clinic_id = app_current_clinic_id())
        OR app_is_worker_role()
    )
    WITH CHECK (
        app_can_access_patient_as_self_or_guardian(patient_id)
        OR (app_is_clinic_staff_or_doctor() AND clinic_id IS NOT NULL AND clinic_id = app_current_clinic_id())
        OR app_is_worker_role()
    );

DROP POLICY IF EXISTS rls_medical_attachments_select ON medical_attachments;
DROP POLICY IF EXISTS rls_medical_attachments_write ON medical_attachments;

CREATE POLICY rls_medical_attachments_select ON medical_attachments
    FOR SELECT
    USING (
        (patient_id IS NOT NULL AND app_can_access_patient_as_self_or_guardian(patient_id))
        OR (app_is_clinic_staff_or_doctor() AND clinic_id IS NOT NULL AND clinic_id = app_current_clinic_id())
        OR (app_current_role() IN ('Doctor', 'Nurse') AND patient_id IS NOT NULL AND (app_clinic_has_patient_relationship(patient_id) OR app_break_glass_patient_id() = patient_id))
        OR (app_current_role() = 'Doctor' AND uploaded_by_user_id = app_current_user_id())
        OR (app_current_role() = 'Guest' AND video_session_id IS NOT NULL AND video_session_id = app_current_video_session_id())
        OR app_is_platform_admin()
        OR app_is_worker_role()
    );

CREATE POLICY rls_medical_attachments_insert ON medical_attachments
    FOR INSERT
    WITH CHECK (
        (app_current_role() = 'Patient' AND patient_id IS NOT NULL AND app_can_access_patient_as_self_or_guardian(patient_id))
        OR (app_is_clinic_staff_or_doctor() AND clinic_id IS NOT NULL AND clinic_id = app_current_clinic_id())
        OR (app_current_role() = 'Doctor' AND doctor_id IS NOT NULL AND uploaded_by_user_id = app_current_user_id())
        OR (app_current_role() = 'Guest' AND video_session_id IS NOT NULL AND video_session_id = app_current_video_session_id())
        OR app_is_worker_role()
    );

CREATE POLICY rls_medical_attachments_update ON medical_attachments
    FOR UPDATE
    USING (
        (app_current_role() = 'Patient' AND patient_id IS NOT NULL AND app_can_access_patient_as_self_or_guardian(patient_id))
        OR (app_is_clinic_staff_or_doctor() AND clinic_id IS NOT NULL AND clinic_id = app_current_clinic_id())
        OR (app_current_role() = 'Doctor' AND doctor_id IS NOT NULL AND uploaded_by_user_id = app_current_user_id())
        OR (app_current_role() = 'Guest' AND video_session_id IS NOT NULL AND video_session_id = app_current_video_session_id())
        OR app_is_worker_role()
    )
    WITH CHECK (
        (app_current_role() = 'Patient' AND patient_id IS NOT NULL AND app_can_access_patient_as_self_or_guardian(patient_id))
        OR (app_is_clinic_staff_or_doctor() AND clinic_id IS NOT NULL AND clinic_id = app_current_clinic_id())
        OR (app_current_role() = 'Doctor' AND doctor_id IS NOT NULL AND uploaded_by_user_id = app_current_user_id())
        OR (app_current_role() = 'Guest' AND video_session_id IS NOT NULL AND video_session_id = app_current_video_session_id())
        OR app_is_worker_role()
    );

-- Fix Cross-Tenant Clinic Admin Leak on data_privacy_requests (P1-1)
DROP POLICY IF EXISTS rls_data_privacy_requests_access ON data_privacy_requests;
CREATE POLICY rls_data_privacy_requests_access ON data_privacy_requests
    USING (
        user_id = app_current_user_id()
        OR (app_current_role() = 'Admin' AND patient_id IS NOT NULL AND app_clinic_has_patient_relationship(patient_id))
        OR app_is_platform_admin()
        OR app_is_worker_role()
    )
    WITH CHECK (
        user_id = app_current_user_id()
        OR (app_current_role() = 'Admin' AND patient_id IS NOT NULL AND app_clinic_has_patient_relationship(patient_id))
        OR app_is_platform_admin()
        OR app_is_worker_role()
    );

-- Notifications: Separate SELECT/INSERT/UPDATE for API + Worker cleanly
DROP POLICY IF EXISTS rls_notifications_owner_or_clinic ON notifications;
CREATE POLICY rls_notifications_select ON notifications
    FOR SELECT
    USING (
        user_id = app_current_user_id()
        OR (clinic_id IS NOT NULL AND clinic_id = app_current_clinic_id() AND app_current_role() = 'Admin')
        OR app_is_platform_admin()
        OR app_is_worker_role()
    );
CREATE POLICY rls_notifications_insert ON notifications
    FOR INSERT
    WITH CHECK (
        clinic_id IS NULL
        OR clinic_id = app_current_clinic_id()
        OR app_current_role() = 'Patient'
        OR app_is_worker_role()
    );
CREATE POLICY rls_notifications_update ON notifications
    FOR UPDATE
    USING (user_id = app_current_user_id() OR app_is_worker_role())
    WITH CHECK (user_id = app_current_user_id() OR app_is_worker_role());

-- Outbox Events RLS: API can INSERT (enqueue in same ACID tx); only app_worker / PlatformAdmin reads & processes
ALTER TABLE outbox_events ENABLE ROW LEVEL SECURITY;
CREATE POLICY rls_outbox_events_insert ON outbox_events
    FOR INSERT
    WITH CHECK (TRUE);
CREATE POLICY rls_outbox_events_worker_manage ON outbox_events
    FOR ALL
    USING (app_is_worker_role() OR app_is_platform_admin())
    WITH CHECK (app_is_worker_role() OR app_is_platform_admin());

COMMIT;
