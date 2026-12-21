-- =============================================================================
-- Migration 0006: Bounded Context 5 — Prescriptions & Diagnostics
-- Tables (5): formulary_drugs, prescriptions, prescription_items, lab_orders,
--   lab_results
-- Mandatory Invariants (FR-5.1–5.4):
--   - Signed prescriptions lock clinical payload; only controlled transitions
--     Signed -> Dispensed | Revoked (mandatory revocation_reason + QR hash).
--   - LabOrder strict state machine enforced by trigger in Migration 0009.
-- =============================================================================

BEGIN;

-- -----------------------------------------------------------------------------
-- 1. formulary_drugs (Canonical Entity: FormularyDrug)
--    Global platform catalog (clinic_id IS NULL) or clinic-specific additions
-- -----------------------------------------------------------------------------
CREATE TABLE formulary_drugs (
    id                                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id                           UUID REFERENCES clinics(id) ON DELETE RESTRICT,
    generic_name                        VARCHAR(200) NOT NULL,
    brand_name                          VARCHAR(200),
    brand_name_ar                       VARCHAR(200),
    active_ingredients                  TEXT[] NOT NULL DEFAULT ARRAY[]::TEXT[],
    rxnorm_code                         VARCHAR(32),
    atc_code                            VARCHAR(16),
    sfda_code                           VARCHAR(64),
    strength                            VARCHAR(64) NOT NULL,
    dosage_form                         VARCHAR(64) NOT NULL,
    route                               VARCHAR(64) NOT NULL DEFAULT 'Oral',
    drug_class                          VARCHAR(100),
    allergy_cross_reactivity_classes    TEXT[] NOT NULL DEFAULT ARRAY[]::TEXT[], -- CDS allergy check
    interaction_codes                   JSONB NOT NULL DEFAULT '[]'::jsonb,       -- CDS drug-drug check
    is_controlled_substance             BOOLEAN NOT NULL DEFAULT FALSE,
    is_active                           BOOLEAN NOT NULL DEFAULT TRUE,
    created_at                          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                          TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- -----------------------------------------------------------------------------
-- 2. prescriptions (Canonical Entity: Prescription)
--    Lifecycle: Draft -> Signed -> Dispensed | Revoked
--    QR verification hash powers public SCR-005 without exposing full PHI
-- -----------------------------------------------------------------------------
CREATE TABLE prescriptions (
    id                              UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id                       UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    encounter_id                    UUID NOT NULL,
    patient_id                      UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    doctor_id                       UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    replaces_prescription_id        UUID REFERENCES prescriptions(id) ON DELETE RESTRICT,
    prescription_number             VARCHAR(32) NOT NULL UNIQUE,
    status                          prescription_status NOT NULL DEFAULT 'Draft',
    qr_verification_hash            VARCHAR(64),         -- Cryptographic SHA-256 / HMAC QR token
    pdf_storage_key                 TEXT,
    digital_signature_hash          VARCHAR(64),
    signed_at                       TIMESTAMPTZ,
    expires_at                      DATE,
    selected_pharmacy_name          VARCHAR(200),
    selected_pharmacy_external_id   VARCHAR(100),
    dispensed_at                    TIMESTAMPTZ,
    dispensed_by_pharmacy_ref       VARCHAR(150),
    revoked_at                      TIMESTAMPTZ,
    revoked_by_doctor_id            UUID REFERENCES doctors(id) ON DELETE RESTRICT,
    revocation_reason               TEXT,
    cds_override_logged             BOOLEAN NOT NULL DEFAULT FALSE,
    cds_override_reason             TEXT,
    retention_until                 TIMESTAMPTZ NOT NULL DEFAULT (now() + INTERVAL '10 years'),
    created_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_prescriptions_clinic_encounter FOREIGN KEY (clinic_id, encounter_id) REFERENCES encounters(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT uq_prescriptions_clinic_id_id UNIQUE (clinic_id, id),
    CONSTRAINT chk_prescriptions_signed_fields CHECK (
        status = 'Draft'
        OR (
            signed_at IS NOT NULL
            AND qr_verification_hash IS NOT NULL
            AND digital_signature_hash IS NOT NULL
        )
    ),
    CONSTRAINT chk_prescriptions_dispensed_fields CHECK (
        status <> 'Dispensed' OR dispensed_at IS NOT NULL
    ),
    CONSTRAINT chk_prescriptions_revoked_fields CHECK (
        status <> 'Revoked'
        OR (
            revoked_at IS NOT NULL
            AND revoked_by_doctor_id IS NOT NULL
            AND revocation_reason IS NOT NULL
            AND length(trim(revocation_reason)) > 0
        )
    ),
    CONSTRAINT chk_prescriptions_cds_override CHECK (
        NOT cds_override_logged
        OR (cds_override_reason IS NOT NULL AND length(trim(cds_override_reason)) > 0)
    ),
    CONSTRAINT chk_prescriptions_no_self_replace CHECK (
        replaces_prescription_id IS NULL OR replaces_prescription_id <> id
    )
);

CREATE UNIQUE INDEX uq_prescriptions_qr_hash
    ON prescriptions (qr_verification_hash) WHERE qr_verification_hash IS NOT NULL;

-- -----------------------------------------------------------------------------
-- 3. prescription_items (Canonical Entity: PrescriptionItem)
--    Locked against INSERT/UPDATE/DELETE once parent prescription <> 'Draft'
-- -----------------------------------------------------------------------------
CREATE TABLE prescription_items (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    prescription_id         UUID NOT NULL,
    formulary_drug_id       UUID NOT NULL REFERENCES formulary_drugs(id) ON DELETE RESTRICT,
    drug_name_snapshot      VARCHAR(250) NOT NULL,       -- Immutable snapshot at signing
    strength_snapshot       VARCHAR(64) NOT NULL,
    dosage_form_snapshot    VARCHAR(64) NOT NULL,
    dosage_instruction      TEXT NOT NULL,
    frequency               VARCHAR(100) NOT NULL,
    duration_days           SMALLINT NOT NULL CHECK (duration_days > 0),
    quantity                NUMERIC(8,2) NOT NULL CHECK (quantity > 0),
    refills_allowed         SMALLINT NOT NULL DEFAULT 0 CHECK (refills_allowed >= 0),
    special_instructions    TEXT,
    cds_alerts_detected     JSONB NOT NULL DEFAULT '[]'::jsonb,
    cds_override_reason     TEXT,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_prescription_items_clinic_rx FOREIGN KEY (clinic_id, prescription_id) REFERENCES prescriptions(clinic_id, id) ON DELETE CASCADE
);

-- -----------------------------------------------------------------------------
-- 4. lab_orders (Canonical Entity: LabOrder)
--    Lifecycle: Ordered -> SampleCollected -> ResultReceived -> ReviewedByDoctor
--               Ordered -> Cancelled
-- -----------------------------------------------------------------------------
CREATE TABLE lab_orders (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    encounter_id            UUID NOT NULL,
    patient_id              UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    doctor_id               UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    order_number            VARCHAR(32) NOT NULL UNIQUE,
    order_category          lab_order_category NOT NULL DEFAULT 'Laboratory',
    test_code               VARCHAR(64) NOT NULL,        -- LOINC or CPT code
    test_name               VARCHAR(255) NOT NULL,
    priority                referral_urgency NOT NULL DEFAULT 'Routine',
    status                  lab_order_status NOT NULL DEFAULT 'Ordered',
    clinical_indication     TEXT,
    fasting_required        BOOLEAN NOT NULL DEFAULT FALSE,
    external_lab_name       VARCHAR(200),
    external_order_ref      VARCHAR(128),
    sample_collected_at     TIMESTAMPTZ,
    result_received_at      TIMESTAMPTZ,
    reviewed_at             TIMESTAMPTZ,
    reviewed_by_doctor_id   UUID REFERENCES doctors(id) ON DELETE RESTRICT,
    cancelled_at            TIMESTAMPTZ,
    cancellation_reason     TEXT,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_lab_orders_clinic_encounter FOREIGN KEY (clinic_id, encounter_id) REFERENCES encounters(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT uq_lab_orders_clinic_id_id UNIQUE (clinic_id, id),
    CONSTRAINT chk_lab_orders_reviewed_fields CHECK (
        status <> 'ReviewedByDoctor'
        OR (reviewed_at IS NOT NULL AND reviewed_by_doctor_id IS NOT NULL)
    ),
    CONSTRAINT chk_lab_orders_cancelled_fields CHECK (
        status <> 'Cancelled' OR cancelled_at IS NOT NULL
    )
);

-- -----------------------------------------------------------------------------
-- 5. lab_results (Canonical Entity: LabResult — Structured Biomarkers + AI OCR)
--    LabOrder 1 : N LabResult (powers reference-range bars on SCR-023, SCR-034)
-- -----------------------------------------------------------------------------
CREATE TABLE lab_results (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    lab_order_id            UUID NOT NULL,
    patient_id              UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    attachment_id           UUID REFERENCES medical_attachments(id) ON DELETE SET NULL,
    biomarker_code          VARCHAR(64),                 -- LOINC
    biomarker_name          VARCHAR(200) NOT NULL,
    value_numeric           NUMERIC(14,4),
    value_text              VARCHAR(255),
    unit                    VARCHAR(50),
    reference_range_low     NUMERIC(14,4),
    reference_range_high    NUMERIC(14,4),
    reference_range_text    VARCHAR(120),
    abnormal_flag           lab_abnormal_flag NOT NULL DEFAULT 'Normal',
    is_abnormal             BOOLEAN NOT NULL DEFAULT FALSE,
    extracted_by_ai_ocr     BOOLEAN NOT NULL DEFAULT FALSE,
    ocr_confidence          NUMERIC(4,3) CHECK (ocr_confidence IS NULL OR ocr_confidence BETWEEN 0 AND 1),
    observed_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_lab_results_clinic_order FOREIGN KEY (clinic_id, lab_order_id) REFERENCES lab_orders(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT chk_lab_results_value_present CHECK (
        value_numeric IS NOT NULL OR value_text IS NOT NULL
    ),
    CONSTRAINT chk_lab_results_ref_range_order CHECK (
        reference_range_low IS NULL OR reference_range_high IS NULL OR reference_range_high >= reference_range_low
    ),
    CONSTRAINT chk_lab_results_abnormal_flag_sync CHECK (
        (abnormal_flag = 'Normal' AND NOT is_abnormal)
        OR (abnormal_flag <> 'Normal' AND is_abnormal)
    )
);

COMMIT;
