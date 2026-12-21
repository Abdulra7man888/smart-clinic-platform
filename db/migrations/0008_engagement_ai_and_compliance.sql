-- =============================================================================
-- Migration 0008: Bounded Context 7 — Engagement, AI & Compliance
-- Tables (5): notifications, reviews, ai_transcripts, audit_logs (monthly
--   declaratively partitioned), break_glass_events
-- Deferred Cross-Context FK: clinical_notes.ai_transcript_id -> ai_transcripts
-- =============================================================================

BEGIN;

-- -----------------------------------------------------------------------------
-- 1. notifications (Canonical Entity: Notification — Multi-Channel Delivery)
-- -----------------------------------------------------------------------------
CREATE TABLE notifications (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID REFERENCES clinics(id) ON DELETE RESTRICT,
    user_id                 UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    channel                 notification_channel NOT NULL,
    category                notification_category NOT NULL,
    priority                notification_priority NOT NULL DEFAULT 'Normal',
    title                   VARCHAR(255) NOT NULL,
    title_ar                VARCHAR(255),
    body                    TEXT NOT NULL,
    body_ar                 TEXT,
    deep_link_path          VARCHAR(255),
    reference_entity_type   VARCHAR(64),
    reference_entity_id     UUID,
    delivery_status         notification_delivery_status NOT NULL DEFAULT 'Queued',
    provider_message_id     VARCHAR(128),
    scheduled_for           TIMESTAMPTZ NOT NULL DEFAULT now(),
    sent_at                 TIMESTAMPTZ,
    read_at                 TIMESTAMPTZ,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- -----------------------------------------------------------------------------
-- 2. reviews (Canonical Entity: Review — Encounter 1 : 0..1 Review)
-- -----------------------------------------------------------------------------
CREATE TABLE reviews (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id       UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    encounter_id    UUID NOT NULL UNIQUE,
    patient_id      UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    doctor_id       UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    rating          SMALLINT NOT NULL CHECK (rating BETWEEN 1 AND 5),
    comment         TEXT,
    is_anonymous    BOOLEAN NOT NULL DEFAULT FALSE,
    is_published    BOOLEAN NOT NULL DEFAULT TRUE,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_reviews_clinic_encounter FOREIGN KEY (clinic_id, encounter_id) REFERENCES encounters(clinic_id, id) ON DELETE RESTRICT
);

-- -----------------------------------------------------------------------------
-- 3. ai_transcripts (Canonical Entity: AITranscript — Consented AI Scribe)
--    VideoSession 1 : 0..1 AITranscript | AITranscript 1 : 0..1 ClinicalNote
-- -----------------------------------------------------------------------------
CREATE TABLE ai_transcripts (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    video_session_id        UUID NOT NULL UNIQUE,
    patient_consent_id      UUID NOT NULL REFERENCES consent_records(id) ON DELETE RESTRICT,
    doctor_consent_id       UUID NOT NULL REFERENCES consent_records(id) ON DELETE RESTRICT,
    language_detected       VARCHAR(16),
    transcript_encrypted    BYTEA NOT NULL,              -- App-layer AEAD encrypted call transcript
    encryption_key_version  SMALLINT NOT NULL DEFAULT 1,
    draft_soap_json         JSONB,
    status                  ai_transcript_status NOT NULL DEFAULT 'Transcribing',
    model_version           VARCHAR(64),
    retention_until         TIMESTAMPTZ NOT NULL DEFAULT (now() + INTERVAL '10 years'),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_ai_transcripts_clinic_session FOREIGN KEY (clinic_id, video_session_id) REFERENCES video_sessions(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT chk_ai_transcripts_distinct_consents CHECK (patient_consent_id <> doctor_consent_id)
);

-- Complete deferred cross-context 1 : 0..1 FK from Context 4 clinical_notes
ALTER TABLE clinical_notes
    ADD CONSTRAINT fk_clinical_notes_ai_transcript
    FOREIGN KEY (ai_transcript_id) REFERENCES ai_transcripts(id) ON DELETE RESTRICT;

-- -----------------------------------------------------------------------------
-- 4. audit_logs (Canonical Entity: AuditLog — Monthly Declarative Partitioning)
--    NFR-2.2: Strictly append-only (BEFORE UPDATE OR DELETE trigger in 0009).
--    Composite PK (id, created_at) required for declarative RANGE partitioning.
-- -----------------------------------------------------------------------------
CREATE TABLE audit_logs (
    id                  UUID NOT NULL DEFAULT uuid_generate_v7(),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    clinic_id           UUID REFERENCES clinics(id) ON DELETE RESTRICT,
    actor_user_id       UUID REFERENCES users(id) ON DELETE RESTRICT,
    actor_role          VARCHAR(40) NOT NULL,
    action              audit_action NOT NULL,
    severity            audit_severity NOT NULL DEFAULT 'Info',
    target_entity_type  VARCHAR(64) NOT NULL,
    target_entity_id    UUID,
    patient_id          UUID,                            -- Retained across PII anonymization for HIPAA/PDPL disclosure trail
    ip_address          INET,
    user_agent          TEXT,
    request_id          UUID,
    http_method         VARCHAR(10),
    http_path           VARCHAR(255),
    outcome             VARCHAR(24) NOT NULL DEFAULT 'Success' CHECK (outcome IN ('Success', 'Denied', 'Failure')),
    metadata            JSONB NOT NULL DEFAULT '{}'::jsonb,
    PRIMARY KEY (id, created_at)
) PARTITION BY RANGE (created_at);

-- Partition Helper Function: Pre-creates monthly partitions for HIPAA/PDPL archive lifecycle
CREATE OR REPLACE FUNCTION ensure_audit_log_partition(p_month_start DATE)
RETURNS VOID
AS $$
DECLARE
    v_start TIMESTAMPTZ := (date_trunc('month', p_month_start)::TIMESTAMP AT TIME ZONE 'UTC');
    v_end   TIMESTAMPTZ := ((date_trunc('month', p_month_start) + INTERVAL '1 month')::TIMESTAMP AT TIME ZONE 'UTC');
    v_name  TEXT := format('audit_logs_%s', to_char(p_month_start, 'YYYY_MM'));
BEGIN
    EXECUTE format(
        'CREATE TABLE IF NOT EXISTS public.%I PARTITION OF public.audit_logs FOR VALUES FROM (%L) TO (%L)',
        v_name, v_start, v_end
    );
END;
$$ LANGUAGE plpgsql SET search_path = pg_catalog, public;

-- Pre-provision initial monthly partitions (2026-12 through 2027-12) + safety default partition
SELECT ensure_audit_log_partition(d::DATE)
FROM generate_series(DATE '2026-12-01', DATE '2027-12-01', INTERVAL '1 month') AS d;

CREATE TABLE audit_logs_default PARTITION OF audit_logs DEFAULT;

-- -----------------------------------------------------------------------------
-- 5. break_glass_events (Canonical Entity: BreakGlassEvent — Emergency Access)
--    BreakGlassEvent 1 : 1 AuditLog (mandatory, high-priority Critical entry)
--    Clinician role & AuditLog severity verified via BEFORE INSERT trigger in 0009
-- -----------------------------------------------------------------------------
CREATE TABLE break_glass_events (
    id                          UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id                   UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    clinician_user_id           UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    patient_id                  UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    audit_log_id                UUID NOT NULL,
    audit_log_created_at        TIMESTAMPTZ NOT NULL,
    clinical_justification      TEXT NOT NULL CHECK (length(trim(clinical_justification)) >= 15),
    granted_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at                  TIMESTAMPTZ NOT NULL,
    revoked_early_at            TIMESTAMPTZ,
    admin_review_status         break_glass_review_status NOT NULL DEFAULT 'PendingReview',
    reviewed_by_admin_user_id   UUID REFERENCES users(id) ON DELETE RESTRICT,
    reviewed_at                 TIMESTAMPTZ,
    admin_review_notes          TEXT,
    created_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),

    -- Exact 1:1 mandatory FK to partitioned audit_logs
    CONSTRAINT fk_break_glass_audit_log
        FOREIGN KEY (audit_log_id, audit_log_created_at)
        REFERENCES audit_logs (id, created_at) ON DELETE RESTRICT,
    CONSTRAINT uq_break_glass_audit_log_1to1
        UNIQUE (audit_log_id, audit_log_created_at),

    CONSTRAINT chk_break_glass_expiry CHECK (expires_at > granted_at),
    CONSTRAINT chk_break_glass_review_fields CHECK (
        admin_review_status = 'PendingReview'
        OR (reviewed_by_admin_user_id IS NOT NULL AND reviewed_at IS NOT NULL)
    )
);

COMMIT;
