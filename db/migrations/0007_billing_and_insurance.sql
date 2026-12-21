-- =============================================================================
-- Migration 0007: Bounded Context 6 — Billing & Insurance
-- Tables (12): service_pricings, subscription_plans, patient_subscriptions,
--   promo_codes, saved_payment_methods, invoices, invoice_items, payments,
--   payment_webhook_events, insurance_policies, insurance_claims, doctor_payouts
-- Mandatory Invariants (FR-6.1–6.5, NFR-3.2):
--   - UNIQUE idempotency_key on invoices, payments, payment_webhook_events
--   - ZATCA VAT (0% citizen exempt / 15% standard) + hash/QR metadata
--   - Hybrid compensation: doctor_payouts strictly 1:0..N (salaried blocked)
-- =============================================================================

BEGIN;

-- -----------------------------------------------------------------------------
-- 1. service_pricings (Canonical Entity: ServicePricing)
-- -----------------------------------------------------------------------------
CREATE TABLE service_pricings (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id           UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    branch_id           UUID REFERENCES branches(id) ON DELETE RESTRICT,
    department_id       UUID REFERENCES departments(id) ON DELETE RESTRICT,
    doctor_id           UUID REFERENCES doctors(id) ON DELETE RESTRICT,
    service_code        VARCHAR(64) NOT NULL,            -- CPT or internal clinic fee code
    service_name        VARCHAR(200) NOT NULL,
    service_name_ar     VARCHAR(200),
    visit_type          visit_type,
    unit_price          NUMERIC(12,2) NOT NULL CHECK (unit_price >= 0),
    currency            CHAR(3) NOT NULL DEFAULT 'SAR',
    vat_category        vat_category NOT NULL DEFAULT 'Standard15',
    default_vat_rate    NUMERIC(5,2) NOT NULL DEFAULT 15.00 CHECK (default_vat_rate IN (0.00, 15.00)),
    is_active           BOOLEAN NOT NULL DEFAULT TRUE,
    effective_from      DATE NOT NULL DEFAULT CURRENT_DATE,
    effective_until     DATE,
    deleted_at          TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT chk_service_pricings_effective_order CHECK (
        effective_until IS NULL OR effective_until >= effective_from
    )
);

-- -----------------------------------------------------------------------------
-- 2. subscription_plans (Canonical Entity: SubscriptionPlan)
-- -----------------------------------------------------------------------------
CREATE TABLE subscription_plans (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    code                    VARCHAR(64) NOT NULL,
    name                    VARCHAR(200) NOT NULL,
    name_ar                 VARCHAR(200),
    description             TEXT,
    description_ar          TEXT,
    plan_type               subscription_plan_type NOT NULL,
    price                   NUMERIC(12,2) NOT NULL CHECK (price >= 0),
    currency                CHAR(3) NOT NULL DEFAULT 'SAR',
    billing_interval_days   INTEGER CHECK (billing_interval_days IS NULL OR billing_interval_days > 0),
    included_visits_count   INTEGER CHECK (included_visits_count IS NULL OR included_visits_count > 0),
    included_visit_types    visit_type[] NOT NULL DEFAULT ARRAY['Video'::visit_type, 'AudioOnly'::visit_type],
    vat_rate                NUMERIC(5,2) NOT NULL DEFAULT 15.00 CHECK (vat_rate IN (0.00, 15.00)),
    is_active               BOOLEAN NOT NULL DEFAULT TRUE,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT uq_subscription_plans_clinic_code UNIQUE (clinic_id, code),
    CONSTRAINT uq_subscription_plans_clinic_id_id UNIQUE (clinic_id, id)
);

-- -----------------------------------------------------------------------------
-- 3. patient_subscriptions (Explicit M:N Join: Patient M : N SubscriptionPlan)
-- -----------------------------------------------------------------------------
CREATE TABLE patient_subscriptions (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id               UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    patient_id              UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    subscription_plan_id    UUID NOT NULL,
    status                  patient_subscription_status NOT NULL DEFAULT 'Active',
    remaining_visits        INTEGER CHECK (remaining_visits IS NULL OR remaining_visits >= 0),
    current_period_start    TIMESTAMPTZ NOT NULL DEFAULT now(),
    current_period_end      TIMESTAMPTZ NOT NULL,
    auto_renew              BOOLEAN NOT NULL DEFAULT TRUE,
    cancelled_at            TIMESTAMPTZ,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_patient_subscriptions_clinic_plan FOREIGN KEY (clinic_id, subscription_plan_id) REFERENCES subscription_plans(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT uq_patient_subscriptions_clinic_id_id UNIQUE (clinic_id, id),
    CONSTRAINT chk_patient_subscriptions_period CHECK (current_period_end > current_period_start)
);

-- -----------------------------------------------------------------------------
-- 4. promo_codes (Supporting: Booking Checkout Discounts — SCR-013, SCR-054)
-- -----------------------------------------------------------------------------
CREATE TABLE promo_codes (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id       UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    code            CITEXT NOT NULL,
    description     VARCHAR(255),
    discount_type   discount_type NOT NULL,
    discount_value  NUMERIC(12,2) NOT NULL CHECK (discount_value > 0),
    max_uses        INTEGER CHECK (max_uses IS NULL OR max_uses > 0),
    current_uses    INTEGER NOT NULL DEFAULT 0 CHECK (current_uses >= 0),
    valid_from      TIMESTAMPTZ NOT NULL DEFAULT now(),
    valid_until     TIMESTAMPTZ,
    is_active       BOOLEAN NOT NULL DEFAULT TRUE,
    deleted_at      TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT chk_promo_codes_pct_bounds CHECK (
        discount_type <> 'Percentage' OR discount_value <= 100
    ),
    CONSTRAINT chk_promo_codes_uses CHECK (
        max_uses IS NULL OR current_uses <= max_uses
    )
);

CREATE UNIQUE INDEX uq_promo_codes_clinic_code
    ON promo_codes (clinic_id, code) WHERE deleted_at IS NULL;

-- -----------------------------------------------------------------------------
-- 5. saved_payment_methods (Supporting: Tokenized Cards/Wallets — SCR-013, SCR-025)
-- -----------------------------------------------------------------------------
CREATE TABLE saved_payment_methods (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    patient_id              UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    gateway_provider        VARCHAR(50) NOT NULL,
    gateway_token_encrypted BYTEA NOT NULL,              -- App-layer AEAD encrypted payment token
    encryption_key_version  SMALLINT NOT NULL DEFAULT 1,
    method_type             payment_method_type NOT NULL DEFAULT 'Card',
    card_brand              VARCHAR(32),
    last4                   CHAR(4),
    exp_month               SMALLINT CHECK (exp_month IS NULL OR exp_month BETWEEN 1 AND 12),
    exp_year                SMALLINT CHECK (exp_year IS NULL OR exp_year >= 2024),
    cardholder_name         VARCHAR(150),
    is_default              BOOLEAN NOT NULL DEFAULT FALSE,
    is_active               BOOLEAN NOT NULL DEFAULT TRUE,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- -----------------------------------------------------------------------------
-- 6. invoices (Canonical Entity: Invoice — Idempotent + ZATCA VAT Ready)
--    Lifecycle: Draft -> Issued -> PartiallyPaid | Paid | Voided
--               PartiallyPaid -> Paid | Refunded | Paid -> Refunded
-- -----------------------------------------------------------------------------
CREATE TABLE invoices (
    id                              UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id                       UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    branch_id                       UUID,
    patient_id                      UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    appointment_id                  UUID,
    async_consultation_id           UUID,
    subscription_plan_id            UUID,
    patient_subscription_id         UUID,
    promo_code_id                   UUID REFERENCES promo_codes(id) ON DELETE SET NULL,
    credit_note_for_invoice_id      UUID REFERENCES invoices(id) ON DELETE RESTRICT, -- ZATCA Credit/Debit Note link
    invoice_type                    invoice_type NOT NULL DEFAULT 'SimplifiedTaxInvoice',
    invoice_number                  VARCHAR(40) NOT NULL UNIQUE,
    idempotency_key                 VARCHAR(128) NOT NULL UNIQUE, -- NFR-3.2
    status                          invoice_status NOT NULL DEFAULT 'Draft',
    currency                        CHAR(3) NOT NULL DEFAULT 'SAR',
    subtotal_amount                 NUMERIC(12,2) NOT NULL CHECK (subtotal_amount >= 0),
    discount_amount                 NUMERIC(12,2) NOT NULL DEFAULT 0.00 CHECK (discount_amount >= 0),
    taxable_amount                  NUMERIC(12,2) NOT NULL CHECK (taxable_amount >= 0),
    vat_rate_applied                NUMERIC(5,2) CHECK (vat_rate_applied IS NULL OR vat_rate_applied IN (0.00, 15.00)), -- NULL permitted for mixed-rate invoices
    vat_amount                      NUMERIC(12,2) NOT NULL DEFAULT 0.00 CHECK (vat_amount >= 0),
    total_amount                    NUMERIC(12,2) NOT NULL CHECK (total_amount >= 0),
    insurance_covered_amount        NUMERIC(12,2) NOT NULL DEFAULT 0.00 CHECK (insurance_covered_amount >= 0),
    patient_responsibility_amount   NUMERIC(12,2) NOT NULL DEFAULT 0.00 CHECK (patient_responsibility_amount >= 0),
    amount_paid                     NUMERIC(12,2) NOT NULL DEFAULT 0.00 CHECK (amount_paid >= 0),
    amount_refunded                 NUMERIC(12,2) NOT NULL DEFAULT 0.00 CHECK (amount_refunded >= 0),
    zatca_invoice_uuid              UUID UNIQUE DEFAULT uuid_generate_v7(),
    zatca_invoice_hash              VARCHAR(128),        -- SHA-256 XML hash (ZATCA Fatoora (Wave 2))
    zatca_qr_tlv_base64             TEXT,                -- Base64 TLV QR payload
    zatca_clearance_status          zatca_status NOT NULL DEFAULT 'Pending',
    zatca_reported_at               TIMESTAMPTZ,
    pdf_storage_key                 TEXT,
    issued_at                       TIMESTAMPTZ,
    due_at                          TIMESTAMPTZ,
    paid_at                         TIMESTAMPTZ,
    voided_at                       TIMESTAMPTZ,
    void_reason                     TEXT,
    retention_until                 TIMESTAMPTZ NOT NULL DEFAULT (now() + INTERVAL '7 years'),
    created_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_invoices_clinic_branch FOREIGN KEY (clinic_id, branch_id) REFERENCES branches(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT fk_invoices_clinic_appt FOREIGN KEY (clinic_id, appointment_id) REFERENCES appointments(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT fk_invoices_clinic_async FOREIGN KEY (clinic_id, async_consultation_id) REFERENCES async_consultations(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT fk_invoices_clinic_plan FOREIGN KEY (clinic_id, subscription_plan_id) REFERENCES subscription_plans(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT fk_invoices_clinic_patient_sub FOREIGN KEY (clinic_id, patient_subscription_id) REFERENCES patient_subscriptions(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT uq_invoices_clinic_id_id UNIQUE (clinic_id, id),
    CONSTRAINT chk_invoices_discount_bounds CHECK (discount_amount <= subtotal_amount),
    CONSTRAINT chk_invoices_taxable_math CHECK (taxable_amount = ROUND(subtotal_amount - discount_amount, 2)),
    CONSTRAINT chk_invoices_totals_math CHECK (total_amount = ROUND(taxable_amount + vat_amount, 2)),
    CONSTRAINT chk_invoices_split_math CHECK (
        status = 'Draft'
        OR ROUND(insurance_covered_amount + patient_responsibility_amount, 2) = total_amount
    ),
    CONSTRAINT chk_invoices_refund_cap CHECK (amount_refunded <= amount_paid),
    CONSTRAINT chk_invoices_credit_note_link CHECK (
        (invoice_type NOT IN ('CreditNote', 'DebitNote') OR credit_note_for_invoice_id IS NOT NULL)
        AND (credit_note_for_invoice_id IS NULL OR credit_note_for_invoice_id <> id)
    )
);

CREATE UNIQUE INDEX uq_invoices_appointment_id
    ON invoices (appointment_id) WHERE appointment_id IS NOT NULL AND invoice_type IN ('TaxInvoice', 'SimplifiedTaxInvoice');
CREATE UNIQUE INDEX uq_invoices_async_consultation_id
    ON invoices (async_consultation_id) WHERE async_consultation_id IS NOT NULL AND invoice_type IN ('TaxInvoice', 'SimplifiedTaxInvoice');

-- -----------------------------------------------------------------------------
-- 7. invoice_items (Canonical Entity: InvoiceItem — Locked Once Invoice Issued)
-- -----------------------------------------------------------------------------
CREATE TABLE invoice_items (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id           UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    invoice_id          UUID NOT NULL,
    service_pricing_id  UUID REFERENCES service_pricings(id) ON DELETE SET NULL,
    item_type           invoice_item_type NOT NULL,
    cpt_code            VARCHAR(16),
    description         VARCHAR(255) NOT NULL,
    description_ar      VARCHAR(255),
    quantity            NUMERIC(10,2) NOT NULL DEFAULT 1.00 CHECK (quantity > 0),
    unit_price          NUMERIC(12,2) NOT NULL,
    vat_rate            NUMERIC(5,2) NOT NULL DEFAULT 0.00 CHECK (vat_rate IN (0.00, 15.00)),
    vat_amount          NUMERIC(12,2) NOT NULL DEFAULT 0.00,
    line_total          NUMERIC(12,2) NOT NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_invoice_items_clinic_invoice FOREIGN KEY (clinic_id, invoice_id) REFERENCES invoices(clinic_id, id) ON DELETE CASCADE,
    CONSTRAINT chk_invoice_items_line_math CHECK (
        line_total = ROUND((quantity * unit_price) + vat_amount, 2)
    )
);

-- -----------------------------------------------------------------------------
-- 8. payments (Canonical Entity: Payment — Idempotent Captures, Holds, Refunds)
-- -----------------------------------------------------------------------------
CREATE TABLE payments (
    id                          UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id                   UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    invoice_id                  UUID NOT NULL,
    patient_id                  UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    saved_payment_method_id     UUID REFERENCES saved_payment_methods(id) ON DELETE SET NULL,
    parent_payment_id           UUID REFERENCES payments(id) ON DELETE RESTRICT, -- Refund -> original Capture
    idempotency_key             VARCHAR(128) NOT NULL UNIQUE, -- NFR-3.2
    payment_type                payment_type NOT NULL DEFAULT 'Capture',
    payment_method              payment_method_type NOT NULL,
    gateway_provider            VARCHAR(50),
    gateway_transaction_id      VARCHAR(128),
    amount                      NUMERIC(12,2) NOT NULL CHECK (amount > 0),
    currency                    CHAR(3) NOT NULL DEFAULT 'SAR',
    status                      payment_status NOT NULL DEFAULT 'Pending',
    failure_code                VARCHAR(64),
    failure_message             TEXT,
    refund_reason               TEXT,
    processed_at                TIMESTAMPTZ,
    created_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_payments_clinic_invoice FOREIGN KEY (clinic_id, invoice_id) REFERENCES invoices(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT chk_payments_refund_parent CHECK (
        payment_type <> 'Refund' OR parent_payment_id IS NOT NULL
    )
);

CREATE UNIQUE INDEX uq_payments_gateway_tx
    ON payments (gateway_provider, gateway_transaction_id)
    WHERE gateway_provider IS NOT NULL AND gateway_transaction_id IS NOT NULL;

-- -----------------------------------------------------------------------------
-- 9. payment_webhook_events (Supporting: Idempotent Webhook Ingestion — NFR-3.2)
-- -----------------------------------------------------------------------------
CREATE TABLE payment_webhook_events (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id           UUID REFERENCES clinics(id) ON DELETE RESTRICT,
    gateway_provider    VARCHAR(50) NOT NULL,
    gateway_event_id    VARCHAR(128) NOT NULL,
    idempotency_key     VARCHAR(128) NOT NULL UNIQUE,
    event_type          VARCHAR(100) NOT NULL,
    payload             JSONB NOT NULL,
    processing_status   webhook_processing_status NOT NULL DEFAULT 'Received',
    related_payment_id  UUID REFERENCES payments(id) ON DELETE SET NULL,
    error_message       TEXT,
    received_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    processed_at        TIMESTAMPTZ,
    CONSTRAINT uq_webhook_gateway_event UNIQUE (gateway_provider, gateway_event_id)
);

-- -----------------------------------------------------------------------------
-- 10. insurance_policies (Canonical Entity: InsurancePolicy)
--     Patient 1 : N InsurancePolicy (sensitive IDs envelope-encrypted)
-- -----------------------------------------------------------------------------
CREATE TABLE insurance_policies (
    id                                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    patient_id                          UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    insurer_name                        VARCHAR(200) NOT NULL,
    insurer_code                        VARCHAR(64),         -- NPHIES / payer code
    policy_number_encrypted             BYTEA,               -- App-layer AEAD encrypted (NULL only if anonymized)
    policy_number_hash                  VARCHAR(64),         -- HMAC blind index
    member_id_encrypted                 BYTEA,               -- App-layer AEAD encrypted (NULL only if anonymized)
    member_id_hash                      VARCHAR(64),         -- HMAC blind index
    encryption_key_version              SMALLINT NOT NULL DEFAULT 1,
    plan_tier                           VARCHAR(100),
    copay_amount                        NUMERIC(12,2) CHECK (copay_amount IS NULL OR copay_amount >= 0),
    copay_percent                       NUMERIC(5,2) CHECK (copay_percent IS NULL OR copay_percent BETWEEN 0 AND 100),
    annual_deductible                   NUMERIC(12,2) CHECK (annual_deductible IS NULL OR annual_deductible >= 0),
    deductible_met                      NUMERIC(12,2) NOT NULL DEFAULT 0.00 CHECK (deductible_met >= 0),
    coverage_start_date                 DATE NOT NULL,
    coverage_end_date                   DATE NOT NULL,
    eligibility_status                  insurance_eligibility_status NOT NULL DEFAULT 'Unverified',
    eligibility_verified_at             TIMESTAMPTZ,
    eligibility_verified_by_staff_id    UUID REFERENCES staff_members(id) ON DELETE SET NULL,
    card_front_storage_key              TEXT,
    card_back_storage_key               TEXT,
    is_primary                          BOOLEAN NOT NULL DEFAULT TRUE,
    is_active                           BOOLEAN NOT NULL DEFAULT TRUE,
    anonymized_at                       TIMESTAMPTZ,
    created_at                          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT chk_insurance_coverage_dates CHECK (coverage_end_date >= coverage_start_date),
    CONSTRAINT chk_insurance_pii_or_anonymized CHECK (
        anonymized_at IS NOT NULL
        OR (
            policy_number_encrypted IS NOT NULL
            AND policy_number_hash IS NOT NULL
            AND member_id_encrypted IS NOT NULL
            AND member_id_hash IS NOT NULL
        )
    )
);

-- -----------------------------------------------------------------------------
-- 11. insurance_claims (Canonical Entity: InsuranceClaim)
--     Invoice 1 : 0..1 InsuranceClaim | InsurancePolicy 1 : N InsuranceClaim
--     UI-verified statuses: Submitted, Approved, Denied, Appealed
-- -----------------------------------------------------------------------------
CREATE TABLE insurance_claims (
    id                          UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id                   UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    invoice_id                  UUID NOT NULL UNIQUE,
    insurance_policy_id         UUID NOT NULL REFERENCES insurance_policies(id) ON DELETE RESTRICT,
    patient_id                  UUID NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
    submitted_by_staff_id       UUID REFERENCES staff_members(id) ON DELETE SET NULL,
    claim_number                VARCHAR(40) NOT NULL UNIQUE,
    external_claim_ref          VARCHAR(128),
    cpt_codes                   TEXT[] NOT NULL CHECK (cardinality(cpt_codes) > 0),
    icd10_codes                 TEXT[] NOT NULL CHECK (cardinality(icd10_codes) > 0),
    claimed_amount              NUMERIC(12,2) NOT NULL CHECK (claimed_amount > 0),
    approved_amount             NUMERIC(12,2) CHECK (approved_amount IS NULL OR approved_amount >= 0),
    patient_balance_transferred NUMERIC(12,2) NOT NULL DEFAULT 0.00 CHECK (patient_balance_transferred >= 0),
    status                      insurance_claim_status NOT NULL DEFAULT 'Submitted',
    denial_reason_code          VARCHAR(64),
    denial_reason_text          TEXT,
    appeal_notes                TEXT,
    appealed_at                 TIMESTAMPTZ,
    eob_document_storage_key    TEXT,
    submitted_at                TIMESTAMPTZ NOT NULL DEFAULT now(),
    adjudicated_at              TIMESTAMPTZ,
    created_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT fk_insurance_claims_clinic_invoice FOREIGN KEY (clinic_id, invoice_id) REFERENCES invoices(clinic_id, id) ON DELETE RESTRICT,
    CONSTRAINT chk_insurance_claims_denied_reason CHECK (
        status <> 'Denied' OR (denial_reason_text IS NOT NULL AND length(trim(denial_reason_text)) > 0)
    ),
    CONSTRAINT chk_insurance_claims_appealed_fields CHECK (
        status <> 'Appealed' OR (appealed_at IS NOT NULL AND appeal_notes IS NOT NULL)
    )
);

-- -----------------------------------------------------------------------------
-- 12. doctor_payouts (Canonical Entity: DoctorPayout — Hybrid Compensation 1:0..N)
--     Trigger in Migration 0009 blocks inserts for doctors with Salaried contract.
-- -----------------------------------------------------------------------------
CREATE TABLE doctor_payouts (
    id                          UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    clinic_id                   UUID NOT NULL REFERENCES clinics(id) ON DELETE RESTRICT,
    doctor_id                   UUID NOT NULL REFERENCES doctors(id) ON DELETE RESTRICT,
    payout_batch_number         VARCHAR(40) NOT NULL UNIQUE,
    period_start_date           DATE NOT NULL,
    period_end_date             DATE NOT NULL,
    completed_encounters_count  INTEGER NOT NULL DEFAULT 0 CHECK (completed_encounters_count >= 0),
    gross_consultation_revenue  NUMERIC(12,2) NOT NULL CHECK (gross_consultation_revenue >= 0),
    commission_rate_percent     NUMERIC(5,2) NOT NULL CHECK (commission_rate_percent > 0 AND commission_rate_percent <= 100),
    clinic_share_amount         NUMERIC(12,2) NOT NULL CHECK (clinic_share_amount >= 0),
    doctor_net_payout           NUMERIC(12,2) NOT NULL CHECK (doctor_net_payout >= 0),
    currency                    CHAR(3) NOT NULL DEFAULT 'SAR',
    status                      payout_status NOT NULL DEFAULT 'Draft',
    approved_by_staff_id        UUID REFERENCES staff_members(id) ON DELETE RESTRICT,
    approved_at                 TIMESTAMPTZ,
    transferred_at              TIMESTAMPTZ,
    bank_transfer_reference     VARCHAR(128),
    statement_pdf_storage_key   TEXT,
    created_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT chk_doctor_payouts_period CHECK (period_end_date >= period_start_date),
    CONSTRAINT chk_doctor_payouts_split_math CHECK (
        ROUND(clinic_share_amount + doctor_net_payout, 2) = gross_consultation_revenue
    ),
    CONSTRAINT uq_doctor_payouts_clinic_doctor_period UNIQUE (clinic_id, doctor_id, period_start_date, period_end_date)
);

COMMIT;
