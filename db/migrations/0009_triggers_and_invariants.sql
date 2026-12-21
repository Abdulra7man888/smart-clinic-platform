-- =============================================================================
-- Migration 0009: Domain Invariants, Immutability Triggers & State Machines
-- Hardened Trigger Ordering Convention:
--   - trg_01_* : Security, immutability & domain state-machine guards (fire first)
--   - trg_50_* : Derived roll-up maintenance (AFTER triggers)
--   - trg_99_* : updated_at timestamp maintenance (fire last)
-- All cross-table integrity functions run SECURITY DEFINER with pinned
-- search_path = pg_catalog, public so RLS on app_runtime never causes silent
-- integrity failures (e.g., Break-Glass audit verification & rating roll-ups).
-- =============================================================================

BEGIN;

-- -----------------------------------------------------------------------------
-- 1. FR-4.3: ClinicalNote Immutability Once Signed
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION enforce_clinical_note_immutability()
RETURNS TRIGGER
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        IF OLD.signed_at IS NOT NULL THEN
            RAISE EXCEPTION 'Signed clinical_notes record (%) is immutable and cannot be deleted (FR-4.3)', OLD.id
                USING ERRCODE = 'check_violation';
        END IF;
        RETURN OLD;
    END IF;

    IF OLD.signed_at IS NOT NULL THEN
        RAISE EXCEPTION 'Signed clinical_notes record (%) is immutable; append a note_amendments record instead (FR-4.3)', OLD.id
            USING ERRCODE = 'check_violation';
    END IF;

    IF OLD.signed_at IS NULL AND NEW.signed_at IS NOT NULL THEN
        IF NEW.signed_by_doctor_id IS NULL OR NEW.signature_hash IS NULL OR NEW.content_sha256 IS NULL THEN
            RAISE EXCEPTION 'Signing clinical_notes (%) requires signed_by_doctor_id, signature_hash, and content_sha256', NEW.id
                USING ERRCODE = 'check_violation';
        END IF;
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_clinical_notes_immutable
    BEFORE UPDATE OR DELETE ON clinical_notes
    FOR EACH ROW
    EXECUTE FUNCTION enforce_clinical_note_immutability();

-- -----------------------------------------------------------------------------
-- 2. FR-4.3: NoteAmendment Strictly Append-Only + Parent Must Be Signed
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION enforce_note_amendment_rules()
RETURNS TRIGGER
AS $$
DECLARE
    v_parent_signed_at TIMESTAMPTZ;
BEGIN
    IF TG_OP IN ('UPDATE', 'DELETE') THEN
        RAISE EXCEPTION 'note_amendments record (%) is strictly append-only and cannot be modified or deleted (FR-4.3)', OLD.id
            USING ERRCODE = 'check_violation';
    END IF;

    SELECT signed_at INTO v_parent_signed_at
    FROM public.clinical_notes
    WHERE id = NEW.clinical_note_id;

    IF v_parent_signed_at IS NULL THEN
        RAISE EXCEPTION 'Cannot append note_amendments to unsigned clinical_note (%). Edit the draft directly.', NEW.clinical_note_id
            USING ERRCODE = 'check_violation';
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_note_amendments_append_only
    BEFORE INSERT OR UPDATE OR DELETE ON note_amendments
    FOR EACH ROW
    EXECUTE FUNCTION enforce_note_amendment_rules();

-- -----------------------------------------------------------------------------
-- 3. FR-5.1–5.2: Prescription Lifecycle, Non-Empty Sign Check & Payload Lock
--    Allowed transitions: Draft -> Signed -> Dispensed | Revoked
-- -----------------------------------------------------------------------------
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

        -- Clinical safety: forbid signing an empty prescription with 0 medication items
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
           OR NEW.pdf_storage_key IS DISTINCT FROM OLD.pdf_storage_key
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

CREATE TRIGGER trg_01_prescriptions_lifecycle_lock
    BEFORE UPDATE OR DELETE ON prescriptions
    FOR EACH ROW
    EXECUTE FUNCTION enforce_prescription_lifecycle();

-- Lock prescription_items once parent prescription is no longer Draft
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

    IF v_rx_status IS DISTINCT FROM 'Draft' THEN
        RAISE EXCEPTION 'Cannot % prescription_items when parent prescription (%) is in status %',
            TG_OP, v_rx_id, v_rx_status
            USING ERRCODE = 'check_violation';
    END IF;

    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_prescription_items_lock
    BEFORE INSERT OR UPDATE OR DELETE ON prescription_items
    FOR EACH ROW
    EXECUTE FUNCTION enforce_prescription_items_lock();

-- -----------------------------------------------------------------------------
-- 4. Phase 1 State Machine & Flow 6 Guard: Appointment Lifecycle + Verified Doctor
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION enforce_appointment_state_machine()
RETURNS TRIGGER
AS $$
BEGIN
    IF NEW.status = OLD.status THEN
        RETURN NEW;
    END IF;

    IF (OLD.status = 'PendingPayment' AND NEW.status IN ('Scheduled', 'Cancelled'))
       OR (OLD.status = 'Scheduled' AND NEW.status IN ('CheckedIn', 'Cancelled', 'NoShow'))
       OR (OLD.status = 'CheckedIn' AND NEW.status IN ('InProgress', 'Cancelled', 'NoShow'))
       OR (OLD.status = 'InProgress' AND NEW.status IN ('Completed', 'Cancelled'))
    THEN
        RETURN NEW;
    END IF;

    RAISE EXCEPTION 'Illegal Appointment status transition: % -> % (appointment %)',
        OLD.status, NEW.status, OLD.id
        USING ERRCODE = 'check_violation';
END;
$$ LANGUAGE plpgsql SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_appointments_state_machine
    BEFORE UPDATE OF status ON appointments
    FOR EACH ROW
    EXECUTE FUNCTION enforce_appointment_state_machine();

CREATE OR REPLACE FUNCTION enforce_appointment_doctor_eligibility()
RETURNS TRIGGER
AS $$
DECLARE
    v_status  public.doctor_verification_status;
    v_expires DATE;
BEGIN
    SELECT verification_status, license_expires_at
    INTO v_status, v_expires
    FROM public.doctors
    WHERE id = NEW.doctor_id;

    IF v_status IS DISTINCT FROM 'Approved' THEN
        RAISE EXCEPTION 'Cannot book appointment with Doctor (%) in verification status % (FR-2.7)',
            NEW.doctor_id, v_status
            USING ERRCODE = 'check_violation';
    END IF;

    IF v_expires < CURRENT_DATE THEN
        RAISE EXCEPTION 'Cannot book appointment with Doctor (%) whose medical license expired on % (FR-2.7)',
            NEW.doctor_id, v_expires
            USING ERRCODE = 'check_violation';
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_appointments_doctor_eligibility
    BEFORE INSERT ON appointments
    FOR EACH ROW
    EXECUTE FUNCTION enforce_appointment_doctor_eligibility();

-- -----------------------------------------------------------------------------
-- 5. Phase 1 State Machine: LabOrder Lifecycle Guard
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION enforce_lab_order_state_machine()
RETURNS TRIGGER
AS $$
BEGIN
    IF NEW.status = OLD.status THEN
        RETURN NEW;
    END IF;

    IF (OLD.status = 'Ordered' AND NEW.status IN ('SampleCollected', 'Cancelled'))
       OR (OLD.status = 'SampleCollected' AND NEW.status = 'ResultReceived')
       OR (OLD.status = 'ResultReceived' AND NEW.status = 'ReviewedByDoctor')
    THEN
        RETURN NEW;
    END IF;

    RAISE EXCEPTION 'Illegal LabOrder status transition: % -> % (lab_order %)',
        OLD.status, NEW.status, OLD.id
        USING ERRCODE = 'check_violation';
END;
$$ LANGUAGE plpgsql SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_lab_orders_state_machine
    BEFORE UPDATE OF status ON lab_orders
    FOR EACH ROW
    EXECUTE FUNCTION enforce_lab_order_state_machine();

-- -----------------------------------------------------------------------------
-- 6. Phase 1 State Machine & ZATCA Financial Lock: Invoices, Items & Payments
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION enforce_invoice_lifecycle_and_lock()
RETURNS TRIGGER
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        IF OLD.status <> 'Draft' THEN
            RAISE EXCEPTION 'Issued/settled Invoice (%) cannot be deleted; issue a CreditNote or Void instead (ZATCA / FR-6.5)', OLD.id
                USING ERRCODE = 'check_violation';
        END IF;
        RETURN OLD;
    END IF;

    -- Validate status transition
    IF NEW.status IS DISTINCT FROM OLD.status THEN
        IF NOT (
            (OLD.status = 'Draft' AND NEW.status IN ('Issued', 'Voided'))
            OR (OLD.status = 'Issued' AND NEW.status IN ('PartiallyPaid', 'Paid', 'Voided'))
            OR (OLD.status = 'PartiallyPaid' AND NEW.status IN ('Paid', 'Refunded'))
            OR (OLD.status = 'Paid' AND NEW.status = 'Refunded')
        ) THEN
            RAISE EXCEPTION 'Illegal Invoice status transition: % -> % (invoice %)',
                OLD.status, NEW.status, OLD.id
                USING ERRCODE = 'check_violation';
        END IF;
    END IF;

    -- ZATCA immutability: once Invoice leaves Draft, financial amounts & tax header are locked
    IF OLD.status <> 'Draft' THEN
        IF NEW.clinic_id IS DISTINCT FROM OLD.clinic_id
           OR NEW.patient_id IS DISTINCT FROM OLD.patient_id
           OR NEW.invoice_type IS DISTINCT FROM OLD.invoice_type
           OR NEW.invoice_number IS DISTINCT FROM OLD.invoice_number
           OR NEW.idempotency_key IS DISTINCT FROM OLD.idempotency_key
           OR NEW.currency IS DISTINCT FROM OLD.currency
           OR NEW.subtotal_amount IS DISTINCT FROM OLD.subtotal_amount
           OR NEW.discount_amount IS DISTINCT FROM OLD.discount_amount
           OR NEW.taxable_amount IS DISTINCT FROM OLD.taxable_amount
           OR NEW.vat_rate_applied IS DISTINCT FROM OLD.vat_rate_applied
           OR NEW.vat_amount IS DISTINCT FROM OLD.vat_amount
           OR NEW.total_amount IS DISTINCT FROM OLD.total_amount
           OR NEW.zatca_invoice_uuid IS DISTINCT FROM OLD.zatca_invoice_uuid
        THEN
            RAISE EXCEPTION 'Issued Invoice (%) financial totals and ZATCA metadata are immutable; issue a linked CreditNote for adjustments', OLD.id
                USING ERRCODE = 'check_violation';
        END IF;
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_invoices_lifecycle_and_lock
    BEFORE UPDATE OR DELETE ON invoices
    FOR EACH ROW
    EXECUTE FUNCTION enforce_invoice_lifecycle_and_lock();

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

    IF v_inv_status IS DISTINCT FROM 'Draft' THEN
        RAISE EXCEPTION 'Cannot % invoice_items once parent Invoice (%) is in status % (ZATCA compliance)',
            TG_OP, v_inv_id, v_inv_status
            USING ERRCODE = 'check_violation';
    END IF;

    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_invoice_items_lock
    BEFORE INSERT OR UPDATE OR DELETE ON invoice_items
    FOR EACH ROW
    EXECUTE FUNCTION enforce_invoice_items_lock();

CREATE OR REPLACE FUNCTION enforce_payment_ledger_lock()
RETURNS TRIGGER
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Payment ledger record (%) cannot be deleted; record a Refund payment instead (NFR-3.2)', OLD.id
            USING ERRCODE = 'check_violation';
    END IF;

    IF OLD.status IN ('Captured', 'Refunded') THEN
        IF NEW.clinic_id IS DISTINCT FROM OLD.clinic_id
           OR NEW.invoice_id IS DISTINCT FROM OLD.invoice_id
           OR NEW.patient_id IS DISTINCT FROM OLD.patient_id
           OR NEW.idempotency_key IS DISTINCT FROM OLD.idempotency_key
           OR NEW.payment_type IS DISTINCT FROM OLD.payment_type
           OR NEW.amount IS DISTINCT FROM OLD.amount
           OR NEW.currency IS DISTINCT FROM OLD.currency
        THEN
            RAISE EXCEPTION 'Captured/Refunded Payment (%) core ledger fields are immutable', OLD.id
                USING ERRCODE = 'check_violation';
        END IF;
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_payments_ledger_lock
    BEFORE UPDATE OR DELETE ON payments
    FOR EACH ROW
    EXECUTE FUNCTION enforce_payment_ledger_lock();

-- -----------------------------------------------------------------------------
-- 7. FR-6.5 Hybrid Compensation Guard: Salaried Doctors Generate 0 Payout Rows
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION enforce_doctor_payout_hybrid_model()
RETURNS TRIGGER
AS $$
DECLARE
    v_comp_model public.compensation_model;
BEGIN
    SELECT compensation_model INTO v_comp_model
    FROM public.doctors
    WHERE id = NEW.doctor_id;

    IF v_comp_model = 'Salaried' THEN
        RAISE EXCEPTION 'Cannot create doctor_payouts row for Salaried staff doctor (%). Only Commission/Hybrid consultants receive payouts (FR-6.5).',
            NEW.doctor_id
            USING ERRCODE = 'check_violation';
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_doctor_payouts_hybrid_guard
    BEFORE INSERT ON doctor_payouts
    FOR EACH ROW
    EXECUTE FUNCTION enforce_doctor_payout_hybrid_model();

-- -----------------------------------------------------------------------------
-- 8. FR-1.4, FR-3.5, FR-7.3: ConsentRecord Append-Only & Two-Party Verification
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION enforce_consent_record_append_only()
RETURNS TRIGGER
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'consent_records (%) cannot be deleted for regulatory compliance (FR-1.4 / NFR-2.3)', OLD.id
            USING ERRCODE = 'check_violation';
    END IF;

    IF NEW.patient_id IS DISTINCT FROM OLD.patient_id
       OR NEW.signed_by_user_id IS DISTINCT FROM OLD.signed_by_user_id
       OR NEW.consent_template_id IS DISTINCT FROM OLD.consent_template_id
       OR NEW.consent_type IS DISTINCT FROM OLD.consent_type
       OR NEW.policy_version IS DISTINCT FROM OLD.policy_version
       OR NEW.accepted IS DISTINCT FROM OLD.accepted
       OR NEW.signed_at IS DISTINCT FROM OLD.signed_at
       OR NEW.document_hash IS DISTINCT FROM OLD.document_hash
       OR OLD.revoked_at IS NOT NULL
    THEN
        RAISE EXCEPTION 'consent_records (%) is immutable; only setting revoked_at once is permitted', OLD.id
            USING ERRCODE = 'check_violation';
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_consent_records_append_only
    BEFORE UPDATE OR DELETE ON consent_records
    FOR EACH ROW
    EXECUTE FUNCTION enforce_consent_record_append_only();

CREATE OR REPLACE FUNCTION enforce_video_session_recording_consent()
RETURNS TRIGGER
AS $$
DECLARE
    v_valid_cnt INTEGER;
BEGIN
    IF NEW.recording_enabled THEN
        SELECT COUNT(*) INTO v_valid_cnt
        FROM public.consent_records
        WHERE id IN (NEW.patient_recording_consent_id, NEW.doctor_recording_consent_id)
          AND consent_type = 'SessionRecording'
          AND accepted = TRUE
          AND revoked_at IS NULL;

        IF v_valid_cnt <> 2 THEN
            RAISE EXCEPTION 'VideoSession (%) recording requires two distinct, active, accepted SessionRecording ConsentRecords (FR-3.5)', NEW.id
                USING ERRCODE = 'check_violation';
        END IF;
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_video_sessions_recording_consent
    BEFORE INSERT OR UPDATE OF recording_enabled, patient_recording_consent_id, doctor_recording_consent_id ON video_sessions
    FOR EACH ROW
    EXECUTE FUNCTION enforce_video_session_recording_consent();

CREATE OR REPLACE FUNCTION enforce_ai_transcript_consent()
RETURNS TRIGGER
AS $$
DECLARE
    v_valid_cnt INTEGER;
BEGIN
    SELECT COUNT(*) INTO v_valid_cnt
    FROM public.consent_records
    WHERE id IN (NEW.patient_consent_id, NEW.doctor_consent_id)
      AND consent_type = 'AIScribe'
      AND accepted = TRUE
      AND revoked_at IS NULL;

    IF v_valid_cnt <> 2 THEN
        RAISE EXCEPTION 'AITranscript (%) requires two distinct, active, accepted AIScribe ConsentRecords (FR-7.3)', NEW.id
            USING ERRCODE = 'check_violation';
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_ai_transcripts_consent
    BEFORE INSERT ON ai_transcripts
    FOR EACH ROW
    EXECUTE FUNCTION enforce_ai_transcript_consent();

-- -----------------------------------------------------------------------------
-- 9. Identity Integrity: Guardian Depth-1 Guard & Role-Profile Sync
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION enforce_patient_guardian_depth()
RETURNS TRIGGER
AS $$
DECLARE
    v_parent_guardian UUID;
BEGIN
    IF NEW.guardian_patient_id IS NOT NULL THEN
        SELECT guardian_patient_id INTO v_parent_guardian
        FROM public.patients
        WHERE id = NEW.guardian_patient_id;

        IF v_parent_guardian IS NOT NULL THEN
            RAISE EXCEPTION 'Dependent patient (%) cannot reference another dependent (%) as guardian; max depth is 1 (FR-1.3)',
                NEW.id, NEW.guardian_patient_id
                USING ERRCODE = 'check_violation';
        END IF;
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_patients_guardian_depth
    BEFORE INSERT OR UPDATE OF guardian_patient_id ON patients
    FOR EACH ROW
    EXECUTE FUNCTION enforce_patient_guardian_depth();

CREATE OR REPLACE FUNCTION enforce_doctor_user_role_sync()
RETURNS TRIGGER
AS $$
DECLARE
    v_role public.user_role;
BEGIN
    SELECT role INTO v_role FROM public.users WHERE id = NEW.user_id;
    IF v_role IS DISTINCT FROM 'Doctor' THEN
        RAISE EXCEPTION 'doctors.user_id (%) must reference a user with role Doctor (found %)', NEW.user_id, v_role
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_doctors_role_sync
    BEFORE INSERT OR UPDATE OF user_id ON doctors
    FOR EACH ROW
    EXECUTE FUNCTION enforce_doctor_user_role_sync();

CREATE OR REPLACE FUNCTION enforce_staff_user_role_sync()
RETURNS TRIGGER
AS $$
DECLARE
    v_role public.user_role;
BEGIN
    SELECT role INTO v_role FROM public.users WHERE id = NEW.user_id;
    IF v_role::TEXT IS DISTINCT FROM NEW.staff_role::TEXT THEN
        RAISE EXCEPTION 'staff_members.staff_role (%) must match users.role (%) for user %', NEW.staff_role, v_role, NEW.user_id
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_staff_members_role_sync
    BEFORE INSERT OR UPDATE OF user_id, staff_role ON staff_members
    FOR EACH ROW
    EXECUTE FUNCTION enforce_staff_user_role_sync();

-- -----------------------------------------------------------------------------
-- 10. FR-7.2: Post-Visit Follow-Up Chat Time & Message Limit Guard
-- -----------------------------------------------------------------------------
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
    WHERE id = NEW.encounter_id;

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

CREATE TRIGGER trg_01_follow_up_messages_limits
    BEFORE INSERT ON follow_up_messages
    FOR EACH ROW
    EXECUTE FUNCTION enforce_follow_up_message_limits();

-- -----------------------------------------------------------------------------
-- 11. NFR-2.2: AuditLog Strictly Append-Only (Propagates to All Partitions)
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION enforce_audit_log_append_only()
RETURNS TRIGGER
AS $$
BEGIN
    RAISE EXCEPTION 'audit_logs is strictly append-only; % is forbidden (NFR-2.2)', TG_OP
        USING ERRCODE = 'check_violation';
END;
$$ LANGUAGE plpgsql SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_audit_logs_append_only
    BEFORE UPDATE OR DELETE ON audit_logs
    FOR EACH ROW
    EXECUTE FUNCTION enforce_audit_log_append_only();

-- -----------------------------------------------------------------------------
-- 12. NFR-1.3: BreakGlassEvent Clinician Role, 1:1 Critical Audit & Immutability
--     SECURITY DEFINER ensures Doctor/Nurse inserts can verify audit_logs under RLS!
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION enforce_break_glass_invariants()
RETURNS TRIGGER
AS $$
DECLARE
    v_user_role     public.user_role;
    v_audit_action  public.audit_action;
    v_audit_sev     public.audit_severity;
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'break_glass_events (%) cannot be deleted (NFR-1.3 / NFR-2.2)', OLD.id
            USING ERRCODE = 'check_violation';
    END IF;

    IF TG_OP = 'INSERT' THEN
        SELECT role INTO v_user_role FROM public.users WHERE id = NEW.clinician_user_id;
        IF v_user_role NOT IN ('Doctor', 'Nurse') THEN
            RAISE EXCEPTION 'Break-Glass emergency override is restricted to authorized clinicians (Doctor/Nurse); role % denied (SCR-007)', v_user_role
                USING ERRCODE = 'insufficient_privilege';
        END IF;

        SELECT action, severity INTO v_audit_action, v_audit_sev
        FROM public.audit_logs
        WHERE id = NEW.audit_log_id AND created_at = NEW.audit_log_created_at;

        IF v_audit_action IS DISTINCT FROM 'BreakGlassOverride' OR v_audit_sev IS DISTINCT FROM 'Critical' THEN
            RAISE EXCEPTION 'BreakGlassEvent must link 1:1 to a Critical BreakGlassOverride AuditLog entry'
                USING ERRCODE = 'check_violation';
        END IF;

        RETURN NEW;
    END IF;

    IF NEW.clinic_id IS DISTINCT FROM OLD.clinic_id
       OR NEW.clinician_user_id IS DISTINCT FROM OLD.clinician_user_id
       OR NEW.patient_id IS DISTINCT FROM OLD.patient_id
       OR NEW.audit_log_id IS DISTINCT FROM OLD.audit_log_id
       OR NEW.audit_log_created_at IS DISTINCT FROM OLD.audit_log_created_at
       OR NEW.clinical_justification IS DISTINCT FROM OLD.clinical_justification
       OR NEW.granted_at IS DISTINCT FROM OLD.granted_at
       OR NEW.expires_at IS DISTINCT FROM OLD.expires_at
    THEN
        RAISE EXCEPTION 'break_glass_events (%) core audit evidence is immutable; only admin review or early revocation fields may update', OLD.id
            USING ERRCODE = 'check_violation';
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

CREATE TRIGGER trg_01_break_glass_invariants
    BEFORE INSERT OR UPDATE OR DELETE ON break_glass_events
    FOR EACH ROW
    EXECUTE FUNCTION enforce_break_glass_invariants();

-- -----------------------------------------------------------------------------
-- 13. Doctor Average Rating Roll-Up Trigger (SECURITY DEFINER across all clinics!)
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION refresh_doctor_rating_stats()
RETURNS TRIGGER
AS $$
DECLARE
    v_doctor_id UUID;
BEGIN
    v_doctor_id := CASE WHEN TG_OP = 'DELETE' THEN OLD.doctor_id ELSE NEW.doctor_id END;

    UPDATE public.doctors d
    SET average_rating = COALESCE(sub.avg_rating, 0.00),
        review_count   = COALESCE(sub.cnt, 0)
    FROM (
        SELECT ROUND(AVG(rating)::NUMERIC, 2) AS avg_rating, COUNT(*)::INTEGER AS cnt
        FROM public.reviews
        WHERE doctor_id = v_doctor_id AND is_published = TRUE
    ) sub
    WHERE d.id = v_doctor_id;

    RETURN NULL;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

CREATE TRIGGER trg_50_reviews_refresh_doctor_rating
    AFTER INSERT OR UPDATE OF rating, is_published OR DELETE ON reviews
    FOR EACH ROW
    EXECUTE FUNCTION refresh_doctor_rating_stats();

-- -----------------------------------------------------------------------------
-- 14. Attach trg_99_set_updated_at() Trigger Across All Mutable Tables
-- -----------------------------------------------------------------------------
DO $$
DECLARE
    v_tbl TEXT;
BEGIN
    FOREACH v_tbl IN ARRAY ARRAY[
        'clinics', 'branches', 'departments', 'users', 'patients', 'doctors',
        'staff_members', 'data_privacy_requests', 'schedule_templates',
        'schedule_overrides', 'rooms', 'appointments', 'waitlist_entries',
        'waiting_room_entries', 'video_sessions', 'async_consultations',
        'clinical_note_templates', 'triage_questionnaires', 'encounters',
        'triage_intakes', 'clinical_notes', 'diagnoses', 'allergies',
        'referrals', 'care_plans', 'care_plan_tasks', 'formulary_drugs',
        'prescriptions', 'lab_orders', 'lab_results', 'service_pricings',
        'subscription_plans', 'patient_subscriptions', 'promo_codes',
        'saved_payment_methods', 'invoices', 'payments', 'insurance_policies',
        'insurance_claims', 'doctor_payouts', 'reviews', 'ai_transcripts',
        'break_glass_events'
    ]
    LOOP
        EXECUTE format(
            'CREATE TRIGGER trg_99_%I_set_updated_at BEFORE UPDATE ON %I FOR EACH ROW EXECUTE FUNCTION set_updated_at()',
            v_tbl, v_tbl
        );
    END LOOP;
END;
$$;

COMMIT;
