-- =============================================================================
-- Migration 0002: Bounded Context 1 — Identity & Tenancy
-- Tables (14): clinics, branches, departments, users, patients, doctors,
--   staff_members, clinic_doctors, department_doctors, consent_templates,
--   consent_records, user_sessions, auth_verification_tokens, data_privacy_requests
-- =============================================================================

BEGIN;

-- -----------------------------------------------------------------------------
-- 1. clinics (Canonical Entity: Clinic)
-- -----------------------------------------------------------------------------
CREATE TABLE clinics (
    id                              UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    name                            VARCHAR(200) NOT NULL,
    name_ar                         VARCHAR(200) NOT NULL,
    slug                            CITEXT NOT NULL UNIQUE,
    logo_url                        TEXT,
    primary_color                   VARCHAR(16) NOT NULL DEFAULT '#007A78',
    tax_registration_number         VARCHAR(32),           -- ZATCA VAT TRN (15 digits in KSA)
    commercial_registration_number  VARCHAR(64),
    default_currency                CHAR(3) NOT NULL DEFAULT 'SAR',
    default_timezone                VARCHAR(64) NOT NULL DEFAULT 'Asia/Riyadh',
    default_locale                  locale_code NOT NULL DEFAULT 'en',
    cancellation_free_window_hours  SMALLINT NOT NULL DEFAULT 24 CHECK (cancellation_free_window_hours >= 0),
    no_show_grace_minutes           SMALLINT NOT NULL DEFAULT 15 CHECK (no_show_grace_minutes >= 0),
    late_cancel_fee_percent         NUMERIC(5,2) NOT NULL DEFAULT 25.00 CHECK (late_cancel_fee_percent BETWEEN 0 AND 100),
    retention_years_clinical        SMALLINT NOT NULL DEFAULT 10 CHECK (retention_years_clinical >= 5),
    retention_years_financial       SMALLINT NOT NULL DEFAULT 7 CHECK (retention_years_financial >= 5),
    notification_channels_config    JSONB NOT NULL DEFAULT '{"email":true,"sms":true,"push":true,"whatsapp":true}'::jsonb,
    status                          clinic_status NOT NULL DEFAULT 'Active',
    created_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                      TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- -----------------------------------------------------------------------------
-- 2. branches (Canonical Entity: Branch)
-- -----------------------------------------------------------------------------
CREATE TABLE branches (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id           UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    name                VARCHAR(200) NOT NULL,
    name_ar             VARCHAR(200) NOT NULL,
    code                VARCHAR(32) NOT NULL,
    branch_type         branch_type NOT NULL DEFAULT 'Hybrid',
    address_line1       VARCHAR(255),
    address_line2       VARCHAR(255),
    city                VARCHAR(100),
    country_code        CHAR(2) NOT NULL DEFAULT 'SA',
    postal_code         VARCHAR(20),
    timezone            VARCHAR(64) NOT NULL DEFAULT 'Asia/Riyadh',
    phone               VARCHAR(32),
    email               CITEXT,
    operating_hours     JSONB NOT NULL DEFAULT '{}'::jsonb,
    is_active           BOOLEAN NOT NULL DEFAULT TRUE,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT uq_branches_clinic_code UNIQUE (clinic_id, code),
    CONSTRAINT uq_branches_clinic_id_id UNIQUE (clinic_id, id)
);

-- -----------------------------------------------------------------------------
-- 3. departments (Canonical Entity: Department)
-- -----------------------------------------------------------------------------
CREATE TABLE departments (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id           UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    branch_id           UUID NOT NULL,
    name                VARCHAR(150) NOT NULL,
    name_ar             VARCHAR(150) NOT NULL,
    specialty_code      VARCHAR(64) NOT NULL,
    description         TEXT,
    description_ar      TEXT,
    icon_name           VARCHAR(64),
    is_active           BOOLEAN NOT NULL DEFAULT TRUE,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_departments_clinic_branch FOREIGN KEY (clinic_id, branch_id) REFERENCES branches(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT uq_departments_branch_specialty UNIQUE (branch_id, specialty_code),
    CONSTRAINT uq_departments_clinic_id_id UNIQUE (clinic_id, id)
);

-- -----------------------------------------------------------------------------
-- 4. users (Canonical Entity: User)
--    PII columns cleared/anonymized under GDPR/PDPL erasure while keeping UUID
--    referential integrity for immutable clinical & audit logs.
-- -----------------------------------------------------------------------------
CREATE TABLE users (
    id                          UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    email                       CITEXT,
    email_verified_at           TIMESTAMPTZ,
    phone                       VARCHAR(32),
    phone_verified_at           TIMESTAMPTZ,
    password_hash               TEXT,
    sso_provider                sso_provider NOT NULL DEFAULT 'Local',
    sso_subject_id              VARCHAR(255),
    role                        user_role NOT NULL,
    full_name                   VARCHAR(200) NOT NULL,
    full_name_ar                VARCHAR(200),
    avatar_url                  TEXT,
    preferred_locale            locale_code NOT NULL DEFAULT 'en',
    preferred_timezone          VARCHAR(64) NOT NULL DEFAULT 'Asia/Riyadh',
    theme_preference            theme_mode NOT NULL DEFAULT 'System',
    notification_preferences    JSONB NOT NULL DEFAULT '{"email":true,"sms":true,"push":true,"whatsapp":false}'::jsonb,
    mfa_enabled                 BOOLEAN NOT NULL DEFAULT FALSE,
    mfa_secret_encrypted        BYTEA,               -- App-layer AEAD encrypted TOTP secret
    mfa_backup_codes_encrypted  BYTEA,               -- App-layer AEAD encrypted recovery codes
    encryption_key_version      SMALLINT NOT NULL DEFAULT 1,
    failed_login_attempts       SMALLINT NOT NULL DEFAULT 0 CHECK (failed_login_attempts >= 0),
    locked_until                TIMESTAMPTZ,
    account_status              account_status NOT NULL DEFAULT 'PendingVerification',
    anonymized_at               TIMESTAMPTZ,
    last_login_at               TIMESTAMPTZ,
    created_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT chk_users_contact_or_anonymized CHECK (
        account_status = 'Anonymized'
        OR email IS NOT NULL
        OR phone IS NOT NULL
        OR sso_subject_id IS NOT NULL
    )
);

CREATE UNIQUE INDEX uq_users_active_email
    ON users (email) WHERE email IS NOT NULL AND account_status <> 'Anonymized';
CREATE UNIQUE INDEX uq_users_active_phone
    ON users (phone) WHERE phone IS NOT NULL AND account_status <> 'Anonymized';
CREATE UNIQUE INDEX uq_users_sso_identity
    ON users (sso_provider, sso_subject_id) WHERE sso_subject_id IS NOT NULL;

-- -----------------------------------------------------------------------------
-- 5. patients (Canonical Entity: Patient — Primary & Dependent Profiles)
--    User 1 : 0..1 Patient (NULL user_id allowed for managed dependents)
--    Patient 1 : N Patient (Dependent) via guardian_patient_id
-- -----------------------------------------------------------------------------
CREATE TABLE patients (
    id                          UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id                     UUID REFERENCES users(id) ON DELETE RESTRICT,
    guardian_patient_id         UUID REFERENCES patients(id) ON DELETE RESTRICT,
    guardian_relationship       guardian_relationship NOT NULL DEFAULT 'Self',
    mrn                         VARCHAR(32) NOT NULL UNIQUE,
    first_name                  VARCHAR(100) NOT NULL,
    last_name                   VARCHAR(100) NOT NULL,
    full_name_ar                VARCHAR(200),
    date_of_birth               DATE NOT NULL,
    biological_sex              biological_sex NOT NULL DEFAULT 'Unknown',
    blood_type                  VARCHAR(5),
    nationality_code            CHAR(2) NOT NULL DEFAULT 'SA',
    is_vat_exempt_citizen       BOOLEAN NOT NULL DEFAULT FALSE,  -- ZATCA 0% eligible citizen healthcare
    national_id_type            national_id_type,
    national_id_encrypted       BYTEA,               -- App-layer AEAD encrypted National ID / Iqama / Passport
    national_id_hash            VARCHAR(64),         -- HMAC-SHA256 blind index for exact lookup
    encryption_key_version      SMALLINT NOT NULL DEFAULT 1,
    contact_email               CITEXT,
    contact_phone               VARCHAR(32),
    address_encrypted           BYTEA,               -- App-layer AEAD encrypted street/city address
    emergency_contact_name      VARCHAR(150),
    emergency_contact_phone     VARCHAR(32),
    emergency_contact_relation  VARCHAR(64),
    chronic_conditions          JSONB NOT NULL DEFAULT '[]'::jsonb,
    surgical_history            JSONB NOT NULL DEFAULT '[]'::jsonb,
    family_history              JSONB NOT NULL DEFAULT '[]'::jsonb,
    immunizations               JSONB NOT NULL DEFAULT '[]'::jsonb,
    preferred_pharmacy_name     VARCHAR(200),
    preferred_pharmacy_id       VARCHAR(100),
    retention_until             TIMESTAMPTZ,         -- Statutory clinical retention lock date
    anonymized_at               TIMESTAMPTZ,
    created_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT chk_patients_no_self_guardian CHECK (guardian_patient_id IS NULL OR guardian_patient_id <> id),
    CONSTRAINT chk_patients_user_or_guardian CHECK (
        user_id IS NOT NULL OR guardian_patient_id IS NOT NULL OR anonymized_at IS NOT NULL
    ),
    CONSTRAINT chk_patients_guardian_rel CHECK (
        (guardian_patient_id IS NULL AND guardian_relationship = 'Self')
        OR (guardian_patient_id IS NOT NULL AND guardian_relationship <> 'Self')
    )
);

CREATE UNIQUE INDEX uq_patients_user_id
    ON patients (user_id) WHERE user_id IS NOT NULL;
CREATE UNIQUE INDEX uq_patients_national_id_hash
    ON patients (national_id_hash) WHERE national_id_hash IS NOT NULL;

-- -----------------------------------------------------------------------------
-- 6. doctors (Canonical Entity: Doctor)
--    User 1 : 0..1 Doctor | Hybrid compensation model (Salaried/Commission/Hybrid)
-- -----------------------------------------------------------------------------
CREATE TABLE doctors (
    id                              UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id                         UUID NOT NULL UNIQUE REFERENCES users(id) ON DELETE RESTRICT,
    primary_clinic_id               UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    license_number                  VARCHAR(64) NOT NULL UNIQUE,
    license_issuing_authority       VARCHAR(150) NOT NULL DEFAULT 'SCFHS',
    license_document_storage_key    TEXT,
    specialty_certificates          JSONB NOT NULL DEFAULT '[]'::jsonb,
    license_expires_at              DATE NOT NULL,
    verification_status             doctor_verification_status NOT NULL DEFAULT 'Pending',
    verification_rejection_reason   TEXT,
    verified_by_user_id             UUID REFERENCES users(id) ON DELETE RESTRICT,
    verified_at                     TIMESTAMPTZ,
    bio                             TEXT,
    bio_ar                          TEXT,
    years_of_experience             SMALLINT NOT NULL DEFAULT 0 CHECK (years_of_experience >= 0),
    languages                       TEXT[] NOT NULL DEFAULT ARRAY['en', 'ar'],
    digital_signature_storage_key   TEXT,
    digital_signature_hash          VARCHAR(64),
    compensation_model              compensation_model NOT NULL DEFAULT 'Salaried',
    commission_rate_percent         NUMERIC(5,2) CHECK (
        (compensation_model = 'Salaried' AND (commission_rate_percent IS NULL OR commission_rate_percent = 0))
        OR (compensation_model IN ('Commission', 'Hybrid') AND commission_rate_percent > 0 AND commission_rate_percent <= 100)
    ),
    is_accepting_patients           BOOLEAN NOT NULL DEFAULT TRUE,
    is_available_now                BOOLEAN NOT NULL DEFAULT FALSE,
    average_rating                  NUMERIC(3,2) NOT NULL DEFAULT 0.00 CHECK (average_rating BETWEEN 0 AND 5),
    review_count                    INTEGER NOT NULL DEFAULT 0 CHECK (review_count >= 0),
    created_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT chk_doctors_rejection_reason CHECK (
        verification_status <> 'Rejected' OR (verification_rejection_reason IS NOT NULL AND length(trim(verification_rejection_reason)) > 0)
    )
);

-- -----------------------------------------------------------------------------
-- 7. staff_members (Canonical Entity: StaffMember)
--    User 1 : 0..1 StaffMember | Branch 1 : N StaffMember
-- -----------------------------------------------------------------------------
CREATE TABLE staff_members (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id                 UUID NOT NULL UNIQUE REFERENCES users(id) ON DELETE RESTRICT,
    clinic_id               UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    branch_id               UUID NOT NULL,
    staff_role              staff_role NOT NULL,
    employee_code           VARCHAR(32) NOT NULL,
    job_title               VARCHAR(150),
    nursing_license_number  VARCHAR(64),
    permissions_override    JSONB NOT NULL DEFAULT '{}'::jsonb,
    is_active               BOOLEAN NOT NULL DEFAULT TRUE,
    hired_at                DATE,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_staff_members_clinic_branch FOREIGN KEY (clinic_id, branch_id) REFERENCES branches(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT uq_staff_clinic_employee_code UNIQUE (clinic_id, employee_code)
);

-- -----------------------------------------------------------------------------
-- 8. clinic_doctors (Explicit M:N Join: Clinic M : N Doctor with branch scoping)
-- -----------------------------------------------------------------------------
CREATE TABLE clinic_doctors (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id           UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    branch_id           UUID,
    doctor_id           UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    is_primary_branch   BOOLEAN NOT NULL DEFAULT FALSE,
    is_active           BOOLEAN NOT NULL DEFAULT TRUE,
    assigned_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_clinic_doctors_clinic_branch FOREIGN KEY (clinic_id, branch_id) REFERENCES branches(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT uq_clinic_branch_doctor UNIQUE NULLS NOT DISTINCT (clinic_id, branch_id, doctor_id)
);

-- -----------------------------------------------------------------------------
-- 9. department_doctors (Explicit M:N Join: Department M : N Doctor)
-- -----------------------------------------------------------------------------
CREATE TABLE department_doctors (
    department_id           UUID NOT NULL REFERENCES departments(id) ON DELETE RESTRICT,
    doctor_id               UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    is_primary_specialty    BOOLEAN NOT NULL DEFAULT FALSE,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (department_id, doctor_id)
);

-- -----------------------------------------------------------------------------
-- 10. consent_templates (Supporting: Versioned Consent Policies — SCR-004, SCR-062)
-- -----------------------------------------------------------------------------
CREATE TABLE consent_templates (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id           UUID REFERENCES clinics(id) ON DELETE RESTRICT, -- NULL = platform global policy
    consent_type        consent_type NOT NULL,
    version             VARCHAR(32) NOT NULL,
    title               VARCHAR(200) NOT NULL,
    title_ar            VARCHAR(200) NOT NULL,
    body_markdown       TEXT NOT NULL,
    body_markdown_ar    TEXT NOT NULL,
    document_hash       VARCHAR(64) NOT NULL,
    is_active           BOOLEAN NOT NULL DEFAULT TRUE,
    is_mandatory        BOOLEAN NOT NULL DEFAULT TRUE,
    effective_from      TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_by_user_id  UUID REFERENCES users(id) ON DELETE RESTRICT,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT uq_consent_templates_scope_version UNIQUE NULLS NOT DISTINCT (clinic_id, consent_type, version)
);

-- -----------------------------------------------------------------------------
-- 11. consent_records (Canonical Entity: ConsentRecord — Append-Only Signed History)
-- -----------------------------------------------------------------------------
CREATE TABLE consent_records (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID REFERENCES clinics(id) ON DELETE RESTRICT,
    patient_id              UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    signed_by_user_id       UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    consent_template_id     UUID REFERENCES consent_templates(id) ON DELETE RESTRICT,
    consent_type            consent_type NOT NULL,
    policy_version          VARCHAR(32) NOT NULL,
    accepted                BOOLEAN NOT NULL,
    signed_at               TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoked_at              TIMESTAMPTZ,
    ip_address              INET,
    user_agent              TEXT,
    document_hash           VARCHAR(64) NOT NULL,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT chk_consent_revoked_after_signed CHECK (revoked_at IS NULL OR revoked_at >= signed_at)
);

-- -----------------------------------------------------------------------------
-- 12. user_sessions (Supporting: Active Devices & Revocation — SCR-008, NFR-1.1)
-- -----------------------------------------------------------------------------
CREATE TABLE user_sessions (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    refresh_token_hash  VARCHAR(64) NOT NULL UNIQUE,
    device_name         VARCHAR(150),
    device_os           VARCHAR(64),
    device_type         VARCHAR(32),
    ip_address          INET,
    user_agent          TEXT,
    last_active_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at          TIMESTAMPTZ NOT NULL,
    revoked_at          TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- -----------------------------------------------------------------------------
-- 13. auth_verification_tokens (Supporting: OTP & Password Reset — SCR-002, SCR-003)
-- -----------------------------------------------------------------------------
CREATE TABLE auth_verification_tokens (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id                 UUID REFERENCES users(id) ON DELETE CASCADE,
    target_contact_hash     VARCHAR(64) NOT NULL,
    channel                 notification_channel NOT NULL,
    purpose                 verification_purpose NOT NULL,
    code_hash               VARCHAR(64) NOT NULL,
    attempts                SMALLINT NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    max_attempts            SMALLINT NOT NULL DEFAULT 5 CHECK (max_attempts > 0),
    expires_at              TIMESTAMPTZ NOT NULL,
    consumed_at             TIMESTAMPTZ,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- -----------------------------------------------------------------------------
-- 14. data_privacy_requests (Supporting: GDPR/PDPL Export & Erasure — SCR-008, NFR-2.3)
-- -----------------------------------------------------------------------------
CREATE TABLE data_privacy_requests (
    id                          UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id                     UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    patient_id                  UUID REFERENCES patients(id) ON DELETE RESTRICT,
    request_type                privacy_request_type NOT NULL,
    status                      privacy_request_status NOT NULL DEFAULT 'Requested',
    export_file_storage_key     TEXT,
    export_expires_at           TIMESTAMPTZ,
    statutory_retention_note    TEXT,
    requested_at                TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at                TIMESTAMPTZ,
    processed_by_user_id        UUID REFERENCES users(id) ON DELETE RESTRICT,
    created_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT now()
);

COMMIT;
