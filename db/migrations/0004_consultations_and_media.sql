-- =============================================================================
-- Migration 0004: Bounded Context 3 — Consultations & Media
-- Tables (5): waiting_room_entries, video_sessions, session_participants,
--   chat_messages, async_consultations
-- (follow_up_messages is created in 0005 immediately after encounters)
-- =============================================================================

BEGIN;

-- -----------------------------------------------------------------------------
-- 1. waiting_room_entries (Canonical Entity: WaitingRoomEntry)
--    Appointment 1 : 0..1 WaitingRoomEntry
-- -----------------------------------------------------------------------------
CREATE TABLE waiting_room_entries (
    id                          UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id                   UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    branch_id                   UUID NOT NULL,
    appointment_id              UUID NOT NULL UNIQUE,
    patient_id                  UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    doctor_id                   UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    status                      waiting_room_status NOT NULL DEFAULT 'Waiting',
    queue_position              INTEGER CHECK (queue_position IS NULL OR queue_position > 0),
    estimated_wait_minutes      SMALLINT CHECK (estimated_wait_minutes IS NULL OR estimated_wait_minutes >= 0),
    device_check_passed         BOOLEAN NOT NULL DEFAULT FALSE,
    device_check_details        JSONB NOT NULL DEFAULT '{}'::jsonb, -- {camera_ok, mic_ok, bandwidth_kbps, audio_only_fallback}
    triage_ready_by_staff_id    UUID REFERENCES staff_members(id) ON DELETE SET NULL,
    triage_ready_at             TIMESTAMPTZ,
    joined_at                   TIMESTAMPTZ NOT NULL DEFAULT now(),
    admitted_at                 TIMESTAMPTZ,
    left_at                     TIMESTAMPTZ,
    created_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_waiting_room_clinic_branch FOREIGN KEY (clinic_id, branch_id) REFERENCES branches(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT fk_waiting_room_clinic_appt FOREIGN KEY (clinic_id, appointment_id) REFERENCES appointments(clinic_id, id) ON DELETE RESTRICT
);

-- -----------------------------------------------------------------------------
-- 2. video_sessions (Canonical Entity: VideoSession — LiveKit WebRTC SFU)
--    Appointment 1 : 0..1 VideoSession
--    FR-3.5: Recording strictly gated by explicit two-party ConsentRecord
-- -----------------------------------------------------------------------------
CREATE TABLE video_sessions (
    id                              UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id                       UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    appointment_id                  UUID NOT NULL UNIQUE,
    livekit_room_name               VARCHAR(128) NOT NULL UNIQUE,
    livekit_room_sid                VARCHAR(128),
    status                          video_session_status NOT NULL DEFAULT 'Initializing',
    recording_enabled               BOOLEAN NOT NULL DEFAULT FALSE,
    patient_recording_consent_id    UUID REFERENCES consent_records(id) ON DELETE RESTRICT,
    doctor_recording_consent_id     UUID REFERENCES consent_records(id) ON DELETE RESTRICT,
    recording_storage_key           TEXT,
    ai_scribe_enabled               BOOLEAN NOT NULL DEFAULT FALSE,
    started_at                      TIMESTAMPTZ,
    ended_at                        TIMESTAMPTZ,
    duration_seconds                INTEGER CHECK (duration_seconds IS NULL OR duration_seconds >= 0),
    abort_reason                    TEXT,
    network_quality_summary         JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_video_sessions_clinic_appt FOREIGN KEY (clinic_id, appointment_id) REFERENCES appointments(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT uq_video_sessions_clinic_id_id UNIQUE (clinic_id, id),
    CONSTRAINT chk_video_sessions_two_party_recording_consent CHECK (
        NOT recording_enabled
        OR (
            patient_recording_consent_id IS NOT NULL
            AND doctor_recording_consent_id IS NOT NULL
            AND patient_recording_consent_id <> doctor_recording_consent_id
        )
    ),
    CONSTRAINT chk_video_sessions_end_after_start CHECK (
        ended_at IS NULL OR started_at IS NULL OR ended_at >= started_at
    )
);

-- -----------------------------------------------------------------------------
-- 3. session_participants (Canonical Entity: SessionParticipant)
--    Supports authenticated users + scoped guest multi-party invites (SCR-006)
-- -----------------------------------------------------------------------------
CREATE TABLE session_participants (
    id                                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id                           UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    video_session_id                    UUID NOT NULL,
    user_id                             UUID REFERENCES users(id) ON DELETE RESTRICT, -- NULL allowed for invited external guest
    participant_role                    participant_role NOT NULL,
    display_name                        VARCHAR(150) NOT NULL,
    invite_token_hash                   VARCHAR(64),
    invite_expires_at                   TIMESTAMPTZ,
    invited_by_user_id                  UUID REFERENCES users(id) ON DELETE RESTRICT,
    guest_privacy_consent_accepted_at   TIMESTAMPTZ,
    livekit_identity                    VARCHAR(128) NOT NULL,
    connection_mode                     VARCHAR(20) NOT NULL DEFAULT 'Video' CHECK (connection_mode IN ('Video', 'AudioOnly')),
    joined_at                           TIMESTAMPTZ,
    left_at                             TIMESTAMPTZ,
    created_at                          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_session_participants_clinic_session FOREIGN KEY (clinic_id, video_session_id) REFERENCES video_sessions(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT uq_session_participants_livekit_id UNIQUE (video_session_id, livekit_identity),
    CONSTRAINT chk_session_participants_guest_or_user CHECK (
        user_id IS NOT NULL OR invite_token_hash IS NOT NULL
    )
);

CREATE UNIQUE INDEX uq_session_participants_invite_token
    ON session_participants (invite_token_hash) WHERE invite_token_hash IS NOT NULL;

-- -----------------------------------------------------------------------------
-- 4. chat_messages (Canonical Entity: ChatMessage — In-Call Text & File Share)
-- -----------------------------------------------------------------------------
CREATE TABLE chat_messages (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    video_session_id        UUID NOT NULL,
    sender_user_id          UUID REFERENCES users(id) ON DELETE RESTRICT,
    sender_participant_id   UUID REFERENCES session_participants(id) ON DELETE SET NULL,
    message_type            chat_message_type NOT NULL DEFAULT 'Text',
    body_encrypted          BYTEA,                  -- App-layer AEAD encrypted in-call PHI text
    encryption_key_version  SMALLINT NOT NULL DEFAULT 1,
    attachment_storage_key  TEXT,
    attachment_filename     VARCHAR(255),
    attachment_mime_type    VARCHAR(120),
    attachment_size_bytes   BIGINT CHECK (attachment_size_bytes IS NULL OR attachment_size_bytes >= 0),
    sent_at                 TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_chat_messages_clinic_session FOREIGN KEY (clinic_id, video_session_id) REFERENCES video_sessions(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT chk_chat_messages_payload CHECK (
        body_encrypted IS NOT NULL OR attachment_storage_key IS NOT NULL
    )
);

-- -----------------------------------------------------------------------------
-- 5. async_consultations (Canonical Entity: AsyncConsultation — Store-and-Forward)
-- -----------------------------------------------------------------------------
CREATE TABLE async_consultations (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    branch_id               UUID NOT NULL,
    department_id           UUID,
    patient_id              UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    doctor_id               UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    consultation_number     VARCHAR(32) NOT NULL UNIQUE,
    status                  async_consultation_status NOT NULL DEFAULT 'Submitted',
    chief_complaint         TEXT NOT NULL,
    symptom_description     TEXT NOT NULL,
    symptom_duration        VARCHAR(100),
    severity                triage_severity NOT NULL DEFAULT 'Moderate',
    doctor_response         TEXT,
    responded_at            TIMESTAMPTZ,
    sla_due_at              TIMESTAMPTZ,
    submitted_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at            TIMESTAMPTZ,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_async_consultations_clinic_branch FOREIGN KEY (clinic_id, branch_id) REFERENCES branches(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT fk_async_consultations_clinic_dept FOREIGN KEY (clinic_id, department_id) REFERENCES departments(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT uq_async_consultations_clinic_id_id UNIQUE (clinic_id, id)
);

COMMIT;
