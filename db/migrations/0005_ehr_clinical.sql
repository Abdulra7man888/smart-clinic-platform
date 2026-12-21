-- =============================================================================
-- Migration 0005: Bounded Context 4 — EHR & Clinical Documentation
-- Tables (13): clinical_note_templates, triage_questionnaires, encounters,
--   triage_intakes, clinical_notes, note_amendments, diagnoses, allergies,
--   medical_attachments, referrals, care_plans, care_plan_tasks, follow_up_messages
-- Note: clinical_notes.ai_transcript_id FK is attached in 0008 after ai_transcripts.
-- =============================================================================

BEGIN;

-- -----------------------------------------------------------------------------
-- 1. clinical_note_templates (Supporting: Specialty SOAP Templates — SCR-059, FR-4.2)
-- -----------------------------------------------------------------------------
CREATE TABLE clinical_note_templates (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID REFERENCES clinics(id) ON DELETE RESTRICT, -- NULL = platform default
    department_id           UUID REFERENCES departments(id) ON DELETE SET NULL,
    name                    VARCHAR(150) NOT NULL,
    name_ar                 VARCHAR(150),
    specialty_code          VARCHAR(64),
    template_schema         JSONB NOT NULL DEFAULT '{}'::jsonb,
    default_soap_sections   JSONB NOT NULL DEFAULT '{"subjective":"","objective":"","assessment":"","plan":""}'::jsonb,
    is_active               BOOLEAN NOT NULL DEFAULT TRUE,
    deleted_at              TIMESTAMPTZ,
    created_by_user_id      UUID REFERENCES users(id) ON DELETE RESTRICT,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- -----------------------------------------------------------------------------
-- 2. triage_questionnaires (Supporting: Dynamic Intake Forms — SCR-059, SCR-015, FR-1.5)
-- -----------------------------------------------------------------------------
CREATE TABLE triage_questionnaires (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id           UUID REFERENCES clinics(id) ON DELETE RESTRICT,
    department_id       UUID REFERENCES departments(id) ON DELETE SET NULL,
    name                VARCHAR(150) NOT NULL,
    name_ar             VARCHAR(150),
    version             INTEGER NOT NULL DEFAULT 1 CHECK (version > 0),
    questions_schema    JSONB NOT NULL DEFAULT '[]'::jsonb,
    is_active           BOOLEAN NOT NULL DEFAULT TRUE,
    deleted_at          TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- -----------------------------------------------------------------------------
-- 3. encounters (Canonical Entity: Encounter)
--    Appointment 1 : 0..1 Encounter  XOR  AsyncConsultation 1 : 0..1 Encounter
-- -----------------------------------------------------------------------------
CREATE TABLE encounters (
    id                          UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id                   UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    branch_id                   UUID NOT NULL,
    patient_id                  UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    doctor_id                   UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    appointment_id              UUID,
    async_consultation_id       UUID,
    encounter_number            VARCHAR(32) NOT NULL UNIQUE,
    encounter_type              encounter_type NOT NULL,
    status                      encounter_status NOT NULL DEFAULT 'Open',
    started_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    ended_at                    TIMESTAMPTZ,
    follow_up_chat_expires_at   TIMESTAMPTZ,             -- FR-7.2 time-limited post-visit follow-up window
    follow_up_message_limit     SMALLINT NOT NULL DEFAULT 10 CHECK (follow_up_message_limit >= 0),
    retention_until             TIMESTAMPTZ NOT NULL DEFAULT (now() + INTERVAL '10 years'),
    created_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_encounters_clinic_branch FOREIGN KEY (clinic_id, branch_id) REFERENCES branches(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT fk_encounters_clinic_appt FOREIGN KEY (clinic_id, appointment_id) REFERENCES appointments(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT fk_encounters_clinic_async FOREIGN KEY (clinic_id, async_consultation_id) REFERENCES async_consultations(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT uq_encounters_clinic_id_id UNIQUE (clinic_id, id),
    CONSTRAINT chk_encounters_single_origin CHECK (
        (appointment_id IS NOT NULL)::INT + (async_consultation_id IS NOT NULL)::INT = 1
    ),
    CONSTRAINT chk_encounters_end_after_start CHECK (
        ended_at IS NULL OR ended_at >= started_at
    )
);

CREATE UNIQUE INDEX uq_encounters_appointment_id
    ON encounters (appointment_id) WHERE appointment_id IS NOT NULL;
CREATE UNIQUE INDEX uq_encounters_async_consultation_id
    ON encounters (async_consultation_id) WHERE async_consultation_id IS NOT NULL;

-- -----------------------------------------------------------------------------
-- 4. triage_intakes (Canonical Entity: TriageIntake)
--    Appointment 1 : 0..1 TriageIntake | Encounter 1 : 0..1 TriageIntake
--    StaffMember 0..1 : N TriageIntake (Nurse / MA review & verified vitals)
-- -----------------------------------------------------------------------------
CREATE TABLE triage_intakes (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    appointment_id          UUID NOT NULL UNIQUE,
    encounter_id            UUID,
    patient_id              UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    reviewed_by_staff_id    UUID REFERENCES staff_members(id) ON DELETE RESTRICT,
    questionnaire_id        UUID REFERENCES triage_questionnaires(id) ON DELETE SET NULL,
    chief_complaint         TEXT NOT NULL,
    symptom_severity        triage_severity NOT NULL DEFAULT 'Moderate',
    questionnaire_responses JSONB NOT NULL DEFAULT '{}'::jsonb,
    ai_intake_summary       TEXT,                        -- FR-7.4 AI triage summary for doctor/nurse
    bp_systolic             SMALLINT CHECK (bp_systolic IS NULL OR bp_systolic BETWEEN 40 AND 300),
    bp_diastolic            SMALLINT CHECK (bp_diastolic IS NULL OR bp_diastolic BETWEEN 20 AND 200),
    heart_rate_bpm          SMALLINT CHECK (heart_rate_bpm IS NULL OR heart_rate_bpm BETWEEN 20 AND 260),
    temperature_c           NUMERIC(4,1) CHECK (temperature_c IS NULL OR temperature_c BETWEEN 30.0 AND 45.0),
    respiratory_rate        SMALLINT CHECK (respiratory_rate IS NULL OR respiratory_rate BETWEEN 4 AND 80),
    spo2_percent            SMALLINT CHECK (spo2_percent IS NULL OR spo2_percent BETWEEN 40 AND 100),
    weight_kg               NUMERIC(5,2) CHECK (weight_kg IS NULL OR weight_kg BETWEEN 0.50 AND 500.00),
    height_cm               NUMERIC(5,1) CHECK (height_cm IS NULL OR height_cm BETWEEN 20.0 AND 280.0),
    vitals_source           vitals_source NOT NULL DEFAULT 'PatientSelfReported',
    urgent_flag             BOOLEAN NOT NULL DEFAULT FALSE,
    urgent_notes            TEXT,
    submitted_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    reviewed_at             TIMESTAMPTZ,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_triage_intakes_clinic_appt FOREIGN KEY (clinic_id, appointment_id) REFERENCES appointments(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT fk_triage_intakes_clinic_encounter FOREIGN KEY (clinic_id, encounter_id) REFERENCES encounters(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT chk_triage_bp_order CHECK (bp_systolic IS NULL OR bp_diastolic IS NULL OR bp_systolic > bp_diastolic)
);

CREATE UNIQUE INDEX uq_triage_intakes_encounter_id
    ON triage_intakes (encounter_id) WHERE encounter_id IS NOT NULL;

-- -----------------------------------------------------------------------------
-- 5. clinical_notes (Canonical Entity: ClinicalNote — Immutable Once Signed!)
--    FR-4.3: Enforced by BEFORE UPDATE OR DELETE trigger in Migration 0009
-- -----------------------------------------------------------------------------
CREATE TABLE clinical_notes (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    encounter_id            UUID NOT NULL,
    patient_id              UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    author_doctor_id        UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    template_id             UUID REFERENCES clinical_note_templates(id) ON DELETE SET NULL,
    ai_transcript_id        UUID,                        -- FK to ai_transcripts added in 0008 (1 : 0..1)
    note_type               VARCHAR(40) NOT NULL DEFAULT 'SOAP',
    subjective              TEXT,
    objective               TEXT,
    assessment              TEXT,
    plan                    TEXT,
    structured_fields       JSONB NOT NULL DEFAULT '{}'::jsonb,
    ai_draft_applied        BOOLEAN NOT NULL DEFAULT FALSE,
    signed_at               TIMESTAMPTZ,
    signed_by_doctor_id     UUID REFERENCES doctors(id) ON DELETE RESTRICT,
    signature_hash          VARCHAR(64),
    content_sha256          VARCHAR(64),
    retention_until         TIMESTAMPTZ NOT NULL DEFAULT (now() + INTERVAL '10 years'),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_clinical_notes_clinic_encounter FOREIGN KEY (clinic_id, encounter_id) REFERENCES encounters(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT uq_clinical_notes_clinic_id_id UNIQUE (clinic_id, id),
    CONSTRAINT chk_clinical_notes_sign_completeness CHECK (
        signed_at IS NULL
        OR (
            signed_by_doctor_id IS NOT NULL
            AND signature_hash IS NOT NULL
            AND content_sha256 IS NOT NULL
        )
    )
);

CREATE UNIQUE INDEX uq_clinical_notes_ai_transcript_id
    ON clinical_notes (ai_transcript_id) WHERE ai_transcript_id IS NOT NULL;

-- -----------------------------------------------------------------------------
-- 6. note_amendments (Canonical Entity: NoteAmendment — Strictly Append-Only)
--    ClinicalNote 1 : N NoteAmendment (corrections to signed notes)
-- -----------------------------------------------------------------------------
CREATE TABLE note_amendments (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id           UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    clinical_note_id    UUID NOT NULL,
    author_doctor_id    UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    amendment_sequence  INTEGER NOT NULL CHECK (amendment_sequence > 0),
    section_amended     VARCHAR(32) NOT NULL DEFAULT 'General' CHECK (
        section_amended IN ('Subjective', 'Objective', 'Assessment', 'Plan', 'General')
    ),
    reason              TEXT NOT NULL CHECK (length(trim(reason)) > 0),
    amendment_text      TEXT NOT NULL CHECK (length(trim(amendment_text)) > 0),
    signature_hash      VARCHAR(64) NOT NULL,
    signed_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_note_amendments_clinic_note FOREIGN KEY (clinic_id, clinical_note_id) REFERENCES clinical_notes(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT uq_note_amendments_sequence UNIQUE (clinical_note_id, amendment_sequence)
);

-- -----------------------------------------------------------------------------
-- 7. diagnoses (Canonical Entity: Diagnosis — ICD-10 Coded)
-- -----------------------------------------------------------------------------
CREATE TABLE diagnoses (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id           UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    encounter_id        UUID NOT NULL,
    patient_id          UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    doctor_id           UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    icd10_code          VARCHAR(16) NOT NULL,
    icd10_description   TEXT NOT NULL,
    diagnosis_type      diagnosis_type NOT NULL DEFAULT 'Primary',
    clinical_status     clinical_condition_status NOT NULL DEFAULT 'Active',
    onset_date          DATE,
    notes               TEXT,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_diagnoses_clinic_encounter FOREIGN KEY (clinic_id, encounter_id) REFERENCES encounters(clinic_id, id) ON DELETE RESTRICT
);

-- -----------------------------------------------------------------------------
-- 8. allergies (Canonical Entity: Allergy — Longitudinal Baseline + CDS)
--    Patient 1 : N Allergy (cross-clinic patient safety baseline)
-- -----------------------------------------------------------------------------
CREATE TABLE allergies (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    patient_id              UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    recorded_by_user_id     UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    allergen_name           VARCHAR(200) NOT NULL,
    allergen_type           allergen_type NOT NULL DEFAULT 'Drug',
    rxnorm_or_atc_code      VARCHAR(32),                 -- Automated drug-allergy CDS check (FR-4.5)
    reaction                TEXT NOT NULL,
    severity                allergy_severity NOT NULL DEFAULT 'Moderate',
    status                  allergy_status NOT NULL DEFAULT 'Active',
    onset_date              DATE,
    verified_by_doctor_id   UUID REFERENCES doctors(id) ON DELETE RESTRICT,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- -----------------------------------------------------------------------------
-- 9. medical_attachments (Canonical Entity: MedicalAttachment — S3/OCR Files)
-- -----------------------------------------------------------------------------
CREATE TABLE medical_attachments (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID REFERENCES clinics(id) ON DELETE RESTRICT, -- NULL for external patient uploads pre-visit
    patient_id              UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    encounter_id            UUID REFERENCES encounters(id) ON DELETE RESTRICT,
    async_consultation_id   UUID REFERENCES async_consultations(id) ON DELETE RESTRICT,
    triage_intake_id        UUID REFERENCES triage_intakes(id) ON DELETE RESTRICT,
    uploaded_by_user_id     UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    category                attachment_category NOT NULL DEFAULT 'Other',
    file_name               VARCHAR(255) NOT NULL,
    mime_type               VARCHAR(120) NOT NULL,
    file_size_bytes         BIGINT NOT NULL CHECK (file_size_bytes > 0),
    storage_key             TEXT NOT NULL,               -- Private S3 key served via short-lived presigned URL
    sha256_checksum         VARCHAR(64) NOT NULL,
    ocr_status              ocr_status NOT NULL DEFAULT 'NotApplicable',
    ocr_extracted_data      JSONB,                       -- FR-7.4 AI OCR structured values
    retention_until         TIMESTAMPTZ NOT NULL DEFAULT (now() + INTERVAL '10 years'),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- -----------------------------------------------------------------------------
-- 10. referrals (Canonical Entity: Referral — Internal Department or External)
-- -----------------------------------------------------------------------------
CREATE TABLE referrals (
    id                          UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id                   UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    encounter_id                UUID NOT NULL,
    patient_id                  UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    referring_doctor_id         UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    referral_type               referral_type NOT NULL,
    target_department_id        UUID REFERENCES departments(id) ON DELETE RESTRICT,
    target_doctor_id            UUID REFERENCES doctors(id) ON DELETE RESTRICT,
    external_specialist_name    VARCHAR(200),
    external_facility_name      VARCHAR(200),
    external_contact_info       TEXT,
    urgency                     referral_urgency NOT NULL DEFAULT 'Routine',
    clinical_summary            TEXT NOT NULL,
    reason_for_referral         TEXT NOT NULL,
    status                      referral_status NOT NULL DEFAULT 'Issued',
    created_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_referrals_clinic_encounter FOREIGN KEY (clinic_id, encounter_id) REFERENCES encounters(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT chk_referrals_target_consistency CHECK (
        (referral_type = 'Internal' AND target_department_id IS NOT NULL)
        OR (referral_type = 'External' AND external_facility_name IS NOT NULL)
    )
);

-- -----------------------------------------------------------------------------
-- 11. care_plans (Canonical Entity: CarePlan)
--     Encounter 1 : 0..1 CarePlan
-- -----------------------------------------------------------------------------
CREATE TABLE care_plans (
    id                              UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id                       UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    encounter_id                    UUID NOT NULL UNIQUE,
    patient_id                      UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    doctor_id                       UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    assigned_nurse_staff_id         UUID REFERENCES staff_members(id) ON DELETE SET NULL,
    title                           VARCHAR(200) NOT NULL,
    goals                           JSONB NOT NULL DEFAULT '[]'::jsonb,
    lifestyle_instructions          TEXT,
    medication_adherence_schedule   JSONB NOT NULL DEFAULT '[]'::jsonb, -- SCR-021 reminders
    education_handouts              JSONB NOT NULL DEFAULT '[]'::jsonb, -- SCR-021 handouts
    follow_up_due_date              DATE,
    status                          care_plan_status NOT NULL DEFAULT 'Active',
    created_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_care_plans_clinic_encounter FOREIGN KEY (clinic_id, encounter_id) REFERENCES encounters(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT uq_care_plans_clinic_id_id UNIQUE (clinic_id, id)
);

-- -----------------------------------------------------------------------------
-- 12. care_plan_tasks (Supporting: Nurse Outreach & Medication Reminders — SCR-043, SCR-021)
-- -----------------------------------------------------------------------------
CREATE TABLE care_plan_tasks (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id           UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    care_plan_id        UUID NOT NULL,
    patient_id          UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    assigned_staff_id   UUID REFERENCES staff_members(id) ON DELETE SET NULL,
    task_type           care_plan_task_type NOT NULL,
    title               VARCHAR(200) NOT NULL,
    instructions        TEXT,
    due_at              TIMESTAMPTZ NOT NULL,
    status              care_plan_task_status NOT NULL DEFAULT 'Pending',
    completed_at        TIMESTAMPTZ,
    outcome_notes       TEXT,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_care_plan_tasks_clinic_plan FOREIGN KEY (clinic_id, care_plan_id) REFERENCES care_plans(clinic_id, id) ON DELETE CASCADE
);

-- -----------------------------------------------------------------------------
-- 13. follow_up_messages (Supporting: Time/Message-Limited Post-Visit Chat — SCR-019, SCR-038)
-- -----------------------------------------------------------------------------
CREATE TABLE follow_up_messages (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    encounter_id            UUID NOT NULL,
    patient_id              UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    sender_user_id          UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    sender_role             user_role NOT NULL,
    body_encrypted          BYTEA NOT NULL,              -- App-layer AEAD encrypted PHI message
    encryption_key_version  SMALLINT NOT NULL DEFAULT 1,
    attachment_storage_key  TEXT,
    read_at                 TIMESTAMPTZ,
    sent_at                 TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_follow_up_messages_clinic_encounter FOREIGN KEY (clinic_id, encounter_id) REFERENCES encounters(clinic_id, id) ON DELETE RESTRICT
);

COMMIT;
