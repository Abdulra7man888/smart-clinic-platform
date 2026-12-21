-- =============================================================================
-- Migration 0011: Least-Privilege DB Roles, Hardened RLS & GDPR/PDPL Anonymization
-- Production Architecture:
--   1. Dedicated non-superuser `app_runtime` role (NOBYPASSRLS) used by Axum.
--   2. `ENABLE ROW LEVEL SECURITY` (without FORCE) so `app_runtime` is strictly
--      constrained by RLS while SECURITY DEFINER system triggers/functions owned
--      by migration owner execute deterministic integrity checks cleanly.
--   3. Directory/catalog tables allow cross-clinic active SELECT for SCR-011/012
--      discovery while keeping all writes strictly clinic-scoped.
--   4. Patient PHI tables (`patients`, `allergies`, `insurance_policies`) enforce
--      clinic care-relationship OR active Break-Glass scoping (zero cross-tenant leak).
--   5. Defense-in-depth `REVOKE UPDATE, DELETE` on strictly append-only tables.
-- =============================================================================

BEGIN;

-- -----------------------------------------------------------------------------
-- 1. Least-Privilege Application & Analytics Roles (Idempotent Provisioning)
-- -----------------------------------------------------------------------------
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'app_runtime') THEN
        CREATE ROLE app_runtime NOLOGIN NOBYPASSRLS NOSUPERUSER NOCREATEDB NOCREATEROLE;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'app_readonly_analytics') THEN
        CREATE ROLE app_readonly_analytics NOLOGIN NOBYPASSRLS NOSUPERUSER NOCREATEDB NOCREATEROLE;
    END IF;
END;
$$;

GRANT USAGE ON SCHEMA public TO app_runtime, app_readonly_analytics;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO app_runtime;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO app_runtime;
GRANT EXECUTE ON ALL FUNCTIONS IN SCHEMA public TO app_runtime;

-- Defense-in-depth privilege revocation on strictly append-only compliance tables
REVOKE UPDATE, DELETE, TRUNCATE ON audit_logs, note_amendments FROM app_runtime;
REVOKE DELETE, TRUNCATE ON consent_records, break_glass_events, payments FROM app_runtime;

-- Analytics role: non-PHI operational & aggregate read access only
GRANT SELECT ON clinics, branches, departments, rooms, doctors, service_pricings,
                subscription_plans, appointments, encounters, invoices, doctor_payouts
    TO app_readonly_analytics;

-- -----------------------------------------------------------------------------
-- 2. RLS Ownership & Care-Relationship Helper Functions (SECURITY DEFINER)
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION app_can_access_patient_as_self_or_guardian(p_patient_id UUID)
RETURNS BOOLEAN
AS $$
    SELECT EXISTS (
        SELECT 1
        FROM public.patients p
        WHERE p.id = p_patient_id
          AND (
              p.id = public.app_current_patient_id()
              OR p.guardian_patient_id = public.app_current_patient_id()
          )
    );
$$ LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, public;

CREATE OR REPLACE FUNCTION app_clinic_has_patient_relationship(p_patient_id UUID)
RETURNS BOOLEAN
AS $$
    SELECT public.app_current_clinic_id() IS NOT NULL AND (
        EXISTS (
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
    );
$$ LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, public;

-- -----------------------------------------------------------------------------
-- 3. Directory & Catalog Tables: Cross-Clinic Discovery SELECT + Clinic-Scoped Write
--    Fixes SCR-011 (Doctor Discovery) & SCR-012 (Slot Lookup) before clinic selection
-- -----------------------------------------------------------------------------
DO $$
DECLARE
    v_tbl TEXT;
BEGIN
    FOREACH v_tbl IN ARRAY ARRAY[
        'branches',
        'departments',
        'clinic_doctors',
        'schedule_templates',
        'service_pricings',
        'subscription_plans'
    ]
    LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', v_tbl);
        EXECUTE format(
            'CREATE POLICY %I ON %I FOR SELECT USING (is_active = TRUE OR clinic_id = app_current_clinic_id())',
            'rls_select_discovery_' || v_tbl, v_tbl
        );
        EXECUTE format(
            'CREATE POLICY %I ON %I FOR INSERT WITH CHECK (clinic_id = app_current_clinic_id())',
            'rls_insert_clinic_' || v_tbl, v_tbl
        );
        EXECUTE format(
            'CREATE POLICY %I ON %I FOR UPDATE USING (clinic_id = app_current_clinic_id()) WITH CHECK (clinic_id = app_current_clinic_id())',
            'rls_update_clinic_' || v_tbl, v_tbl
        );
        EXECUTE format(
            'CREATE POLICY %I ON %I FOR DELETE USING (clinic_id = app_current_clinic_id())',
            'rls_delete_clinic_' || v_tbl, v_tbl
        );
    END LOOP;
END;
$$;

-- schedule_overrides (date-specific exceptions; no is_active column)
ALTER TABLE schedule_overrides ENABLE ROW LEVEL SECURITY;
CREATE POLICY rls_select_discovery_schedule_overrides ON schedule_overrides
    FOR SELECT USING (TRUE);
CREATE POLICY rls_insert_clinic_schedule_overrides ON schedule_overrides
    FOR INSERT WITH CHECK (clinic_id = app_current_clinic_id());
CREATE POLICY rls_update_clinic_schedule_overrides ON schedule_overrides
    FOR UPDATE USING (clinic_id = app_current_clinic_id()) WITH CHECK (clinic_id = app_current_clinic_id());
CREATE POLICY rls_delete_clinic_schedule_overrides ON schedule_overrides
    FOR DELETE USING (clinic_id = app_current_clinic_id());

-- -----------------------------------------------------------------------------
-- 4. Strictly Clinic-Scoped Operational Tables (Internal Staff/Ops Only)
-- -----------------------------------------------------------------------------
DO $$
DECLARE
    v_tbl TEXT;
BEGIN
    FOREACH v_tbl IN ARRAY ARRAY[
        'staff_members',
        'rooms',
        'promo_codes',
        'doctor_payouts',
        'break_glass_events',
        'payment_webhook_events'
    ]
    LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', v_tbl);
        EXECUTE format(
            'CREATE POLICY %I ON %I USING (clinic_id = app_current_clinic_id() OR app_is_platform_admin()) WITH CHECK (clinic_id = app_current_clinic_id() OR app_is_platform_admin())',
            'rls_clinic_isolation_' || v_tbl, v_tbl
        );
    END LOOP;
END;
$$;

-- -----------------------------------------------------------------------------
-- 5. Hybrid Clinic + Patient-Owned Clinical & Financial Tables
-- -----------------------------------------------------------------------------
DO $$
DECLARE
    v_tbl TEXT;
BEGIN
    FOREACH v_tbl IN ARRAY ARRAY[
        'appointments',
        'waitlist_entries',
        'waiting_room_entries',
        'async_consultations',
        'encounters',
        'triage_intakes',
        'clinical_notes',
        'diagnoses',
        'referrals',
        'care_plans',
        'care_plan_tasks',
        'follow_up_messages',
        'prescriptions',
        'lab_orders',
        'lab_results',
        'patient_subscriptions',
        'invoices',
        'payments',
        'insurance_claims',
        'reviews'
    ]
    LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', v_tbl);

        EXECUTE format(
            $pol$
            CREATE POLICY %I ON %I
            FOR SELECT
            USING (
                clinic_id = app_current_clinic_id()
                OR (
                    app_current_role() = 'Patient'
                    AND app_can_access_patient_as_self_or_guardian(patient_id)
                )
                OR (
                    app_current_role() IN ('Doctor', 'Nurse')
                    AND app_break_glass_patient_id() = patient_id
                )
            )
            $pol$,
            'rls_select_' || v_tbl, v_tbl
        );

        EXECUTE format(
            $pol$
            CREATE POLICY %I ON %I
            FOR INSERT
            WITH CHECK (clinic_id = app_current_clinic_id())
            $pol$,
            'rls_insert_' || v_tbl, v_tbl
        );

        EXECUTE format(
            $pol$
            CREATE POLICY %I ON %I
            FOR UPDATE
            USING (clinic_id = app_current_clinic_id())
            WITH CHECK (clinic_id = app_current_clinic_id())
            $pol$,
            'rls_update_' || v_tbl, v_tbl
        );

        EXECUTE format(
            $pol$
            CREATE POLICY %I ON %I
            FOR DELETE
            USING (clinic_id = app_current_clinic_id())
            $pol$,
            'rls_delete_' || v_tbl, v_tbl
        );
    END LOOP;
END;
$$;

-- -----------------------------------------------------------------------------
-- 6. Global + Clinic-Scoped Clinical Catalogs (clinic_id IS NULL = platform default)
-- -----------------------------------------------------------------------------
DO $$
DECLARE
    v_tbl TEXT;
BEGIN
    FOREACH v_tbl IN ARRAY ARRAY[
        'consent_templates',
        'clinical_note_templates',
        'triage_questionnaires',
        'formulary_drugs'
    ]
    LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', v_tbl);
        EXECUTE format(
            'CREATE POLICY %I ON %I FOR SELECT USING (clinic_id IS NULL OR clinic_id = app_current_clinic_id())',
            'rls_select_global_or_clinic_' || v_tbl, v_tbl
        );
        EXECUTE format(
            'CREATE POLICY %I ON %I FOR INSERT WITH CHECK (clinic_id = app_current_clinic_id() OR app_is_platform_admin())',
            'rls_insert_clinic_' || v_tbl, v_tbl
        );
        EXECUTE format(
            'CREATE POLICY %I ON %I FOR UPDATE USING (clinic_id = app_current_clinic_id() OR app_is_platform_admin()) WITH CHECK (clinic_id = app_current_clinic_id() OR app_is_platform_admin())',
            'rls_update_clinic_' || v_tbl, v_tbl
        );
        EXECUTE format(
            'CREATE POLICY %I ON %I FOR DELETE USING (clinic_id = app_current_clinic_id() OR app_is_platform_admin())',
            'rls_delete_clinic_' || v_tbl, v_tbl
        );
    END LOOP;
END;
$$;

-- -----------------------------------------------------------------------------
-- 7. Child Tables Without Direct patient_id
-- -----------------------------------------------------------------------------
DO $$
DECLARE
    v_tbl TEXT;
BEGIN
    FOREACH v_tbl IN ARRAY ARRAY[
        'video_sessions',
        'session_participants',
        'chat_messages',
        'ai_transcripts'
    ]
    LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', v_tbl);
        EXECUTE format(
            'CREATE POLICY %I ON %I USING (clinic_id = app_current_clinic_id()) WITH CHECK (clinic_id = app_current_clinic_id())',
            'rls_clinic_isolation_' || v_tbl, v_tbl
        );
    END LOOP;
END;
$$;

ALTER TABLE note_amendments ENABLE ROW LEVEL SECURITY;
CREATE POLICY rls_select_note_amendments ON note_amendments
    FOR SELECT
    USING (
        clinic_id = app_current_clinic_id()
        OR EXISTS (
            SELECT 1 FROM clinical_notes cn
            WHERE cn.id = note_amendments.clinical_note_id
              AND (
                  (app_current_role() = 'Patient' AND app_can_access_patient_as_self_or_guardian(cn.patient_id))
                  OR (app_current_role() IN ('Doctor', 'Nurse') AND app_break_glass_patient_id() = cn.patient_id)
              )
        )
    );
CREATE POLICY rls_insert_note_amendments ON note_amendments
    FOR INSERT WITH CHECK (clinic_id = app_current_clinic_id());

ALTER TABLE prescription_items ENABLE ROW LEVEL SECURITY;
CREATE POLICY rls_select_prescription_items ON prescription_items
    FOR SELECT
    USING (
        clinic_id = app_current_clinic_id()
        OR EXISTS (
            SELECT 1 FROM prescriptions rx
            WHERE rx.id = prescription_items.prescription_id
              AND (
                  (app_current_role() = 'Patient' AND app_can_access_patient_as_self_or_guardian(rx.patient_id))
                  OR (app_current_role() IN ('Doctor', 'Nurse') AND app_break_glass_patient_id() = rx.patient_id)
              )
        )
    );
CREATE POLICY rls_write_prescription_items ON prescription_items
    FOR ALL
    USING (clinic_id = app_current_clinic_id())
    WITH CHECK (clinic_id = app_current_clinic_id());

ALTER TABLE invoice_items ENABLE ROW LEVEL SECURITY;
CREATE POLICY rls_select_invoice_items ON invoice_items
    FOR SELECT
    USING (
        clinic_id = app_current_clinic_id()
        OR EXISTS (
            SELECT 1 FROM invoices inv
            WHERE inv.id = invoice_items.invoice_id
              AND app_current_role() = 'Patient'
              AND app_can_access_patient_as_self_or_guardian(inv.patient_id)
        )
    );
CREATE POLICY rls_write_invoice_items ON invoice_items
    FOR ALL
    USING (clinic_id = app_current_clinic_id())
    WITH CHECK (clinic_id = app_current_clinic_id());

-- -----------------------------------------------------------------------------
-- 8. Patient-Baseline PHI Tables (Care-Relationship & Break-Glass Scoped!)
--    Eliminates cross-tenant PHI leakage across clinics.
-- -----------------------------------------------------------------------------
ALTER TABLE patients ENABLE ROW LEVEL SECURITY;
CREATE POLICY rls_patients_select ON patients
    FOR SELECT
    USING (
        id = app_current_patient_id()
        OR guardian_patient_id = app_current_patient_id()
        OR app_clinic_has_patient_relationship(id)
        OR (app_current_role() IN ('Doctor', 'Nurse') AND app_break_glass_patient_id() = id)
        OR app_is_platform_admin()
    );
CREATE POLICY rls_patients_insert ON patients
    FOR INSERT
    WITH CHECK (
        user_id = app_current_user_id()
        OR guardian_patient_id = app_current_patient_id()
        OR app_current_role() IN ('Receptionist', 'Admin')
    );
CREATE POLICY rls_patients_update ON patients
    FOR UPDATE
    USING (
        id = app_current_patient_id()
        OR guardian_patient_id = app_current_patient_id()
        OR (app_current_role() IN ('Receptionist', 'Nurse', 'Admin') AND app_clinic_has_patient_relationship(id))
        OR app_is_platform_admin()
    )
    WITH CHECK (
        id = app_current_patient_id()
        OR guardian_patient_id = app_current_patient_id()
        OR (app_current_role() IN ('Receptionist', 'Nurse', 'Admin') AND app_clinic_has_patient_relationship(id))
        OR app_is_platform_admin()
    );

ALTER TABLE allergies ENABLE ROW LEVEL SECURITY;
CREATE POLICY rls_allergies_select ON allergies
    FOR SELECT
    USING (
        app_can_access_patient_as_self_or_guardian(patient_id)
        OR (app_current_role() IN ('Doctor', 'Nurse', 'Admin') AND app_clinic_has_patient_relationship(patient_id))
        OR (app_current_role() IN ('Doctor', 'Nurse') AND app_break_glass_patient_id() = patient_id)
    );
CREATE POLICY rls_allergies_write ON allergies
    FOR ALL
    USING (
        app_can_access_patient_as_self_or_guardian(patient_id)
        OR (app_current_role() IN ('Doctor', 'Nurse') AND app_clinic_has_patient_relationship(patient_id))
    )
    WITH CHECK (
        app_can_access_patient_as_self_or_guardian(patient_id)
        OR (app_current_role() IN ('Doctor', 'Nurse') AND app_clinic_has_patient_relationship(patient_id))
    );

ALTER TABLE insurance_policies ENABLE ROW LEVEL SECURITY;
CREATE POLICY rls_insurance_policies_select ON insurance_policies
    FOR SELECT
    USING (
        app_can_access_patient_as_self_or_guardian(patient_id)
        OR (app_current_role() IN ('BillingSpecialist', 'Receptionist', 'Admin') AND app_clinic_has_patient_relationship(patient_id))
    );
CREATE POLICY rls_insurance_policies_write ON insurance_policies
    FOR ALL
    USING (
        app_can_access_patient_as_self_or_guardian(patient_id)
        OR (app_current_role() IN ('BillingSpecialist', 'Admin') AND app_clinic_has_patient_relationship(patient_id))
    )
    WITH CHECK (
        app_can_access_patient_as_self_or_guardian(patient_id)
        OR (app_current_role() IN ('BillingSpecialist', 'Admin') AND app_clinic_has_patient_relationship(patient_id))
    );

ALTER TABLE consent_records ENABLE ROW LEVEL SECURITY;
CREATE POLICY rls_consent_records_access ON consent_records
    USING (
        app_can_access_patient_as_self_or_guardian(patient_id)
        OR (clinic_id IS NOT NULL AND clinic_id = app_current_clinic_id())
        OR app_is_platform_admin()
    )
    WITH CHECK (
        app_can_access_patient_as_self_or_guardian(patient_id)
        OR (clinic_id IS NOT NULL AND clinic_id = app_current_clinic_id())
    );

ALTER TABLE medical_attachments ENABLE ROW LEVEL SECURITY;
CREATE POLICY rls_medical_attachments_select ON medical_attachments
    FOR SELECT
    USING (
        app_can_access_patient_as_self_or_guardian(patient_id)
        OR (clinic_id IS NOT NULL AND clinic_id = app_current_clinic_id())
        OR (app_current_role() IN ('Doctor', 'Nurse') AND app_clinic_has_patient_relationship(patient_id))
        OR (app_current_role() IN ('Doctor', 'Nurse') AND app_break_glass_patient_id() = patient_id)
    );
CREATE POLICY rls_medical_attachments_write ON medical_attachments
    FOR ALL
    USING (
        app_can_access_patient_as_self_or_guardian(patient_id)
        OR (clinic_id IS NOT NULL AND clinic_id = app_current_clinic_id())
    )
    WITH CHECK (
        app_can_access_patient_as_self_or_guardian(patient_id)
        OR (clinic_id IS NOT NULL AND clinic_id = app_current_clinic_id())
    );

ALTER TABLE data_privacy_requests ENABLE ROW LEVEL SECURITY;
CREATE POLICY rls_data_privacy_requests_access ON data_privacy_requests
    USING (user_id = app_current_user_id() OR app_current_role() = 'Admin' OR app_is_platform_admin())
    WITH CHECK (user_id = app_current_user_id() OR app_current_role() = 'Admin' OR app_is_platform_admin());

ALTER TABLE notifications ENABLE ROW LEVEL SECURITY;
CREATE POLICY rls_notifications_owner_or_clinic ON notifications
    USING (
        user_id = app_current_user_id()
        OR (clinic_id IS NOT NULL AND clinic_id = app_current_clinic_id() AND app_current_role() = 'Admin')
    )
    WITH CHECK (
        clinic_id IS NULL OR clinic_id = app_current_clinic_id()
    );

ALTER TABLE user_sessions ENABLE ROW LEVEL SECURITY;
CREATE POLICY rls_user_sessions_self ON user_sessions
    USING (user_id = app_current_user_id())
    WITH CHECK (user_id = app_current_user_id());

ALTER TABLE saved_payment_methods ENABLE ROW LEVEL SECURITY;
CREATE POLICY rls_saved_payment_methods_patient ON saved_payment_methods
    USING (app_can_access_patient_as_self_or_guardian(patient_id))
    WITH CHECK (app_can_access_patient_as_self_or_guardian(patient_id));

-- -----------------------------------------------------------------------------
-- 9. AuditLog RLS: Strict Tenant Isolation (clinic_id IS NULL = PlatformAdmin Only)
-- -----------------------------------------------------------------------------
ALTER TABLE audit_logs ENABLE ROW LEVEL SECURITY;
CREATE POLICY rls_audit_logs_insert ON audit_logs
    FOR INSERT
    WITH CHECK (TRUE);
CREATE POLICY rls_audit_logs_admin_read ON audit_logs
    FOR SELECT
    USING (
        (app_current_role() = 'Admin' AND clinic_id = app_current_clinic_id())
        OR app_is_platform_admin()
    );

-- -----------------------------------------------------------------------------
-- 10. Minimal-PHI Public Verification Function for SCR-005 (Public eRx QR Portal)
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION verify_prescription_by_qr(p_qr_hash VARCHAR(64))
RETURNS TABLE (
    prescription_number VARCHAR(32),
    status              public.prescription_status,
    signed_at           TIMESTAMPTZ,
    expires_at          DATE,
    dispensed_at        TIMESTAMPTZ,
    revoked_at          TIMESTAMPTZ,
    revocation_reason   TEXT,
    clinic_name         VARCHAR(200),
    doctor_full_name    VARCHAR(200),
    doctor_license      VARCHAR(64),
    patient_initials    TEXT,
    item_count          BIGINT
)
AS $$
    SELECT
        rx.prescription_number,
        rx.status,
        rx.signed_at,
        rx.expires_at,
        rx.dispensed_at,
        rx.revoked_at,
        rx.revocation_reason,
        c.name AS clinic_name,
        u.full_name AS doctor_full_name,
        d.license_number AS doctor_license,
        UPPER(LEFT(p.first_name, 1)) || '.' || UPPER(LEFT(p.last_name, 1)) || '.' AS patient_initials,
        (SELECT COUNT(*) FROM public.prescription_items pi WHERE pi.prescription_id = rx.id) AS item_count
    FROM public.prescriptions rx
    JOIN public.clinics c ON c.id = rx.clinic_id
    JOIN public.doctors d ON d.id = rx.doctor_id
    JOIN public.users u ON u.id = d.user_id
    JOIN public.patients p ON p.id = rx.patient_id
    WHERE rx.qr_verification_hash = p_qr_hash
      AND rx.status IN ('Signed', 'Dispensed', 'Revoked');
$$ LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, public;

-- -----------------------------------------------------------------------------
-- 11. GDPR / PDPL Compliant Right-to-Erasure Anonymization Procedure (NFR-2.3)
--     Runs SECURITY DEFINER (owned by table owner, bypassing app_runtime RLS)
--     so sessions, saved cards, OTP tokens, and insurance PII are fully scrubbed.
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION patient_anonymize_pii(
    p_patient_id    UUID,
    p_request_id    UUID,
    p_actor_user_id UUID
)
RETURNS VOID
AS $$
DECLARE
    v_user_id UUID;
BEGIN
    SELECT user_id INTO v_user_id
    FROM public.patients
    WHERE id = p_patient_id;

    IF NOT FOUND THEN
        RAISE EXCEPTION 'Patient (%) not found for anonymization', p_patient_id;
    END IF;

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

    -- 5. Mark privacy request as PartiallyRetained (statutory EHR/ZATCA/audit preserved)
    UPDATE public.data_privacy_requests
    SET status                      = 'PartiallyRetained',
        statutory_retention_note    = 'Direct PII, insurance identifiers, active sessions, verification tokens, and saved cards scrubbed. Signed clinical notes, prescriptions, ZATCA invoices, and PHI audit logs retained under statutory healthcare & tax law.',
        completed_at                = now(),
        processed_by_user_id        = p_actor_user_id
    WHERE id = p_request_id;

    -- 6. Append immutable compliance AuditLog record
    INSERT INTO public.audit_logs (
        actor_user_id, actor_role, action, severity,
        target_entity_type, target_entity_id, patient_id, outcome, metadata
    ) VALUES (
        p_actor_user_id, 'Admin', 'ErasureCompleted', 'High',
        'Patient', p_patient_id, p_patient_id, 'Success',
        jsonb_build_object('privacy_request_id', p_request_id, 'mode', 'PIIAnonymizedStatutoryRetained')
    );
END;
$$ LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public;

COMMIT;
