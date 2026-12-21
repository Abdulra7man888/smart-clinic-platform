-- =============================================================================
-- Migration 0003: Bounded Context 2 — Scheduling
-- Tables (5): schedule_templates, schedule_overrides, rooms, appointments,
--   waitlist_entries
-- Mandatory Invariant (NFR-3.1): PostgreSQL GiST exclusion constraints on
--   appointments preventing overlapping doctor_id AND physical room_id slots
--   for active statuses (PendingPayment, Scheduled, CheckedIn, InProgress).
-- =============================================================================

BEGIN;

-- -----------------------------------------------------------------------------
-- 1. schedule_templates (Canonical Entity: ScheduleTemplate)
-- -----------------------------------------------------------------------------
CREATE TABLE schedule_templates (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    branch_id               UUID NOT NULL,
    doctor_id               UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    day_of_week             SMALLINT NOT NULL CHECK (day_of_week BETWEEN 0 AND 6), -- 0=Sunday .. 6=Saturday
    start_time_local        TIME NOT NULL,
    end_time_local          TIME NOT NULL,
    slot_duration_minutes   SMALLINT NOT NULL DEFAULT 20 CHECK (slot_duration_minutes BETWEEN 5 AND 240),
    buffer_minutes          SMALLINT NOT NULL DEFAULT 5 CHECK (buffer_minutes BETWEEN 0 AND 60),
    allowed_visit_types     visit_type[] NOT NULL DEFAULT ARRAY['Video'::visit_type, 'AudioOnly'::visit_type, 'InPerson'::visit_type],
    is_active               BOOLEAN NOT NULL DEFAULT TRUE,
    effective_from          DATE NOT NULL DEFAULT CURRENT_DATE,
    effective_until         DATE,
    deleted_at              TIMESTAMPTZ,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_schedule_templates_clinic_branch FOREIGN KEY (clinic_id, branch_id) REFERENCES branches(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT chk_schedule_templates_time_order CHECK (end_time_local > start_time_local),
    CONSTRAINT chk_schedule_templates_effective_order CHECK (effective_until IS NULL OR effective_until >= effective_from)
);

-- -----------------------------------------------------------------------------
-- 2. schedule_overrides (Canonical Entity: ScheduleOverride)
-- -----------------------------------------------------------------------------
CREATE TABLE schedule_overrides (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id           UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    branch_id           UUID,
    doctor_id           UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    override_date       DATE NOT NULL,
    start_time_local    TIME,       -- NULL = full-day block or override
    end_time_local      TIME,
    is_available        BOOLEAN NOT NULL DEFAULT FALSE, -- FALSE=Holiday/Leave, TRUE=Extra shift
    reason              VARCHAR(255),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_schedule_overrides_clinic_branch FOREIGN KEY (clinic_id, branch_id) REFERENCES branches(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT chk_schedule_overrides_times CHECK (
        (start_time_local IS NULL AND end_time_local IS NULL)
        OR (start_time_local IS NOT NULL AND end_time_local IS NOT NULL AND end_time_local > start_time_local)
    )
);

-- -----------------------------------------------------------------------------
-- 3. rooms (Canonical Entity: Room — Physical Clinic Rooms for Hybrid Visits)
-- -----------------------------------------------------------------------------
CREATE TABLE rooms (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id           UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    branch_id           UUID NOT NULL,
    department_id       UUID,
    room_number         VARCHAR(32) NOT NULL,
    name                VARCHAR(120) NOT NULL,
    name_ar             VARCHAR(120),
    floor               VARCHAR(32),
    room_type           VARCHAR(64) NOT NULL DEFAULT 'Consultation',
    equipment_tags      TEXT[] NOT NULL DEFAULT ARRAY[]::TEXT[],
    operational_status  room_status NOT NULL DEFAULT 'Available',
    is_active           BOOLEAN NOT NULL DEFAULT TRUE,
    deleted_at          TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_rooms_clinic_branch FOREIGN KEY (clinic_id, branch_id) REFERENCES branches(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT fk_rooms_clinic_department FOREIGN KEY (clinic_id, department_id) REFERENCES departments(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT uq_rooms_clinic_id_id UNIQUE (clinic_id, id)
);

CREATE UNIQUE INDEX uq_rooms_branch_room_number
    ON rooms (branch_id, room_number) WHERE deleted_at IS NULL;

-- -----------------------------------------------------------------------------
-- 4. appointments (Canonical Entity: Appointment)
--    NFR-3.1 Double-Booking Prevention via btree_gist EXCLUDE USING gist
-- -----------------------------------------------------------------------------
CREATE TABLE appointments (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    branch_id               UUID NOT NULL,
    department_id           UUID,
    patient_id              UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    doctor_id               UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    room_id                 UUID,
    parent_appointment_id   UUID REFERENCES appointments(id) ON DELETE SET NULL,
    booked_by_user_id       UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    appointment_number      VARCHAR(32) NOT NULL UNIQUE,
    visit_type              visit_type NOT NULL,
    status                  appointment_status NOT NULL DEFAULT 'PendingPayment',
    scheduled_start_at      TIMESTAMPTZ NOT NULL,
    scheduled_end_at        TIMESTAMPTZ NOT NULL,
    buffer_end_at           TIMESTAMPTZ NOT NULL,
    occupied_range          TSTZRANGE NOT NULL,          -- [scheduled_start_at, buffer_end_at)
    payment_hold_expires_at TIMESTAMPTZ,
    checked_in_at           TIMESTAMPTZ,
    checked_out_room_at     TIMESTAMPTZ,                 -- SCR-046 Receptionist admin room check-out
    admitted_at             TIMESTAMPTZ,
    completed_at            TIMESTAMPTZ,
    cancelled_at            TIMESTAMPTZ,
    cancelled_by_user_id    UUID REFERENCES users(id) ON DELETE RESTRICT,
    cancellation_reason     TEXT,
    is_late_cancellation    BOOLEAN NOT NULL DEFAULT FALSE,
    no_show_marked_at       TIMESTAMPTZ,
    booking_channel         booking_channel NOT NULL DEFAULT 'PatientPortal',
    patient_notes           TEXT,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),

    CONSTRAINT fk_appointments_clinic_branch FOREIGN KEY (clinic_id, branch_id) REFERENCES branches(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT fk_appointments_clinic_department FOREIGN KEY (clinic_id, department_id) REFERENCES departments(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT fk_appointments_clinic_room FOREIGN KEY (clinic_id, room_id) REFERENCES rooms(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT uq_appointments_clinic_id_id UNIQUE (clinic_id, id),

    CONSTRAINT chk_appointments_time_order CHECK (
        scheduled_end_at > scheduled_start_at
        AND buffer_end_at >= scheduled_end_at
    ),
    CONSTRAINT chk_appointments_occupied_range_sync CHECK (
        occupied_range = tstzrange(scheduled_start_at, buffer_end_at, '[)')
    ),
    CONSTRAINT chk_appointments_virtual_no_room CHECK (
        visit_type = 'InPerson' OR room_id IS NULL
    ),
    CONSTRAINT chk_appointments_no_self_parent CHECK (
        parent_appointment_id IS NULL OR parent_appointment_id <> id
    ),
    CONSTRAINT chk_appointments_hold_expiry CHECK (
        status <> 'PendingPayment' OR payment_hold_expires_at IS NOT NULL
    ),
    CONSTRAINT chk_appointments_room_checkout_order CHECK (
        checked_out_room_at IS NULL OR (checked_in_at IS NOT NULL AND checked_out_room_at >= checked_in_at)
    ),

    -- NFR-3.1 Invariant A: Prevent double-booking the same Doctor in overlapping active slots
    CONSTRAINT excl_appointments_doctor_no_overlap
        EXCLUDE USING gist (
            doctor_id WITH =,
            occupied_range WITH &&
        )
        WHERE (status IN ('PendingPayment', 'Scheduled', 'CheckedIn', 'InProgress')),

    -- NFR-3.1 Invariant B: Prevent double-booking the same physical Room in overlapping active slots
    CONSTRAINT excl_appointments_room_no_overlap
        EXCLUDE USING gist (
            room_id WITH =,
            occupied_range WITH &&
        )
        WHERE (
            room_id IS NOT NULL
            AND checked_out_room_at IS NULL
            AND status IN ('PendingPayment', 'Scheduled', 'CheckedIn', 'InProgress')
        )
);

-- -----------------------------------------------------------------------------
-- 5. waitlist_entries (Canonical Entity: WaitlistEntry)
-- -----------------------------------------------------------------------------
CREATE TABLE waitlist_entries (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    branch_id               UUID NOT NULL,
    patient_id              UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    doctor_id               UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    preferred_visit_type    visit_type NOT NULL DEFAULT 'Video',
    preferred_date_from     DATE NOT NULL,
    preferred_date_to       DATE NOT NULL,
    preferred_time_window   VARCHAR(32) NOT NULL DEFAULT 'Any', -- Morning, Afternoon, Evening, Any
    status                  waitlist_status NOT NULL DEFAULT 'Active',
    priority                SMALLINT NOT NULL DEFAULT 0,
    notified_at             TIMESTAMPTZ,
    offer_expires_at        TIMESTAMPTZ,
    offered_slot_start_at   TIMESTAMPTZ,
    booked_appointment_id   UUID REFERENCES appointments(id) ON DELETE SET NULL,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_waitlist_entries_clinic_branch FOREIGN KEY (clinic_id, branch_id) REFERENCES branches(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT chk_waitlist_date_order CHECK (preferred_date_to >= preferred_date_from)
);

COMMIT;
