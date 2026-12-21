# Smart Clinic & Telemedicine Platform

**Software Requirements Specification (SRS) — Version 1.1**


| Document Version | 1.1 (Audited Unified Scope) |
| --- | --- |
| Date | December 20, 2026 |
| System Type | Smart Clinic & Telemedicine Platform |
| Status | Baseline Requirements Specification |


## 1. Executive Summary & Problem Statement


The Smart Clinic & Telemedicine Platform unifies outpatient clinic operations and remote healthcare delivery into a single, secure system. It eliminates the operational fragmentation where scheduling, video consultations, clinical documentation, e-prescriptions, diagnostics, and billing are scattered across disconnected tools.

- **PRB-1 — Fragmented Patient Journeys:** Patients often book by phone, join generic video links, receive photos of handwritten prescriptions, and pay via separate transfers.
- **PRB-2 — Scheduling Friction:** Manual calendars cause double-bookings, timezone errors, and high no-show rates without automated reminders or buffer enforcement.
- **PRB-3 — Disconnected Clinical History:** Doctors lack a unified, chronological view of allergies, diagnoses, prior prescriptions, and lab reports during consultations.
- **PRB-4 — Compliance & Audit Gaps:** Generic tools lack relationship-based access control, immutable clinical notes, verifiable e-prescriptions, and PHI audit trails.

## 2. User Roles & Responsibilities


| Role | Primary Focus | Key Capabilities |
| --- | --- | --- |
| Patient | Self-care & family care | Registration, dependent profiles, booking, video/async visits, medical records, e-prescriptions, billing. |
| Doctor | Clinical care delivery | Availability management, consultation queue, video visits, SOAP notes, diagnoses, e-prescriptions, lab orders, referrals. |
| Nurse / Medical Assistant | Pre-visit triage | Pre-call intake review, recording vitals, managing waiting-room readiness, assisting with care plans. |
| Receptionist | Front-desk operations | Phone/walk-in booking, check-in, rescheduling, waitlist management, clinic queue coordination. |
| Billing Specialist | Revenue & insurance | Invoicing, refunds, insurance eligibility, CPT/ICD-10 claim submission, reconciliation, VAT reporting, and optional consultant payouts. |
| Admin | Governance & platform | Clinic/branch setup, doctor credential verification, role management, analytics, immutable audit log review. |


## 3. Functional Requirements (Version 1.1)


### 3.1 Patient Intake, Profiles & Consent

- **FR-1.1 — Registration & Identity Verification:** Patients sign up, verify email/phone, and optionally capture national ID or passport details.
- **FR-1.2 — Demographics & Medical Baseline:** Manage contact info, emergency contacts, allergies, chronic conditions, surgical/family history, and immunizations.
- **FR-1.3 — Family & Dependent Profiles:** Allow one primary account holder to manage profiles, appointments, and records for children or elderly dependents.
- **FR-1.4 — Digital Consent Management:** Capture and version telemedicine consent, privacy policies, and recording consent prior to care.
- **FR-1.5 — Pre-Visit Triage & Vitals:** Collect dynamic pre-visit questionnaires, chief complaint, symptom severity, and self-reported vitals (BP, temperature, weight) before consultations.

### 3.2 Scheduling & Clinic Operations

- **FR-2.1 — Doctor Discovery:** Search and filter doctors by specialty, language, clinic branch, availability, ratings, and consultation fee.
- **FR-2.2 — Availability & Overrides:** Doctors define recurring weekly schedules, slot durations, buffer times between visits, and date-specific exceptions (holidays, leave).
- **FR-2.3 — Hybrid Visit Types:** Support virtual video visits, audio-only visits, and in-person clinic appointments with physical room/resource assignment.
- **FR-2.4 — Booking & Policies:** Real-time slot booking in the user's local timezone with configurable cancellation/rescheduling windows, late-cancel fees, and no-show detection.
- **FR-2.5 — Waitlists & Follow-Ups:** Automated waitlist notifications when slots open, plus direct follow-up and recurring appointment booking from an encounter.
- **FR-2.6 — Multi-Clinic Tenancy:** Support multiple clinic branches, departments/specialties, per-clinic branding, and doctors assigned across branches.
- **FR-2.7 — Doctor Onboarding & Verification:** Admin workflow to verify medical licenses, credentials, specialties, and track license expiration dates.

### 3.3 Video, Audio & Asynchronous Consultations

- **FR-3.1 — Virtual Waiting Room:** Patients check in before their slot, see queue position and estimated wait time, and wait until admitted by the doctor.
- **FR-3.2 — Encrypted Live Video & Audio:** 1-on-1 real-time video/audio consultations with screen sharing (for labs/imaging), in-call text chat, and file sharing.
- **FR-3.3 — Multi-Party Sessions:** Invite additional participants into a live call (e.g., specialist for second opinion, medical interpreter, or family caregiver).
- **FR-3.4 — Network Resilience & Device Check:** Pre-call camera/mic/bandwidth test, automatic audio-only fallback on poor connections, and seamless reconnection handling.
- **FR-3.5 — Consented Call Recording:** Optional encrypted session recording strictly gated by explicit two-party consent.
- **FR-3.6 — Asynchronous Consultations (E-Visits):** Store-and-forward consultations where patients submit symptoms and photos and doctors respond asynchronously.

### 3.4 Electronic Health Records (EHR) & Clinical Documentation

- **FR-4.1 — Longitudinal Patient Timeline:** Unified chronological view of encounters, diagnoses, medications, lab results, procedures, and uploaded documents.
- **FR-4.2 — Structured Clinical Notes:** Specialty-specific documentation templates (e.g., SOAP notes) with ICD-10 diagnosis coding.
- **FR-4.3 — Immutable Signed Records:** Once signed by a doctor, clinical notes are locked; corrections must be appended as versioned, linked amendments.
- **FR-4.4 — Care Coordination & Referrals:** Create structured care plans and issue internal or external specialist referrals.
- **FR-4.5 — Clinical Decision Alerts:** Automated warnings for drug-allergy conflicts and drug-drug interactions during documentation and prescribing.

### 3.5 E-Prescriptions & Diagnostic Orders

- **FR-5.1 — Structured E-Prescriptions:** Author medication orders with drug name, strength, dosage, frequency, duration, refill rules, and instructions backed by a drug formulary.
- **FR-5.2 — Signed PDF & QR Verification:** Generate digitally signed, tamper-evident PDF prescriptions containing a cryptographic QR code for pharmacy verification.
- **FR-5.3 — Pharmacy Integration:** Support patient pharmacy selection and optional e-dispensing API integration.
- **FR-5.4 — Lab & Imaging Orders:** Doctors issue diagnostic test orders, track order status, ingest PDF or structured results, and view automated abnormal-value flags.

### 3.6 Billing, Insurance & Financial Management

- **FR-6.1 — Dynamic Pricing & Invoicing:** Configure fees by doctor, specialty, or visit type; generate itemized invoices and downloadable receipts.
- **FR-6.2 — Online Payments & Holds:** Integrate online payment gateways with support for pre-visit deposits/holds, saved payment methods, refunds, and promo codes.
- **FR-6.3 — Subscriptions & Packages:** Support monthly care memberships and bundled multi-visit packages.
- **FR-6.4 — Insurance & Claims:** Capture insurance policies, verify eligibility, calculate copays/deductibles, generate CPT/ICD-10 claims, and track claim status.
- **FR-6.5 — Financial Reporting, VAT Compliance & Optional Consultant Payouts:** Support hybrid clinic compensation models (salaried staff doctors and configurable commission/visiting consultants). Handle VAT/tax e-invoicing (0% eligible medical care / 15% standard VAT), export accounting ledgers, and—when commission splits apply—calculate consultant revenue shares and generate payout statements.

### 3.7 Patient Engagement, Notifications & AI Capabilities

- **FR-7.1 — Multi-Channel Notifications:** Automated alerts via email, SMS, push notifications, and WhatsApp for bookings, 24h/15m reminders, waiting-room admission, prescriptions, labs, and invoices.
- **FR-7.2 — Post-Visit Engagement:** Doctor ratings and reviews, medication adherence reminders, patient education handouts, and time/message-limited post-visit follow-up chat.
- **FR-7.3 — AI Ambient Clinical Scribe:** Real-time call transcription to automatically draft structured SOAP notes for doctor review and signature.
- **FR-7.4 — AI Intake & Document OCR:** Summarize pre-visit triage questionnaires for doctors and extract structured values from uploaded lab report PDFs.

## 4. Non-Functional Requirements


### 4.1 Security, Identity & Access Control

- **NFR-1.1 — Authentication:** Support JWT/refresh tokens or secure sessions, Multi-Factor Authentication (MFA), SSO/OAuth, and active device/session revocation.
- **NFR-1.2 — RBAC & Relationship-Based Access (ReBAC):** Enforce role boundaries and ensure doctors only access records of patients with whom they have an active or historical care relationship.
- **NFR-1.3 — Break-Glass Emergency Access:** Allow authorized clinicians to override access restrictions in emergencies with mandatory written justification and immediate audit alerts.

### 4.2 Privacy, Compliance & Data Governance

- **NFR-2.1 — Encryption:** Enforce TLS in transit, encryption at rest, DTLS-SRTP for WebRTC media, and field-level encryption for sensitive PHI.
- **NFR-2.2 — Immutable Audit Logging:** Log every read, create, update, and export of PHI with actor ID, role, timestamp, IP, action, and target resource.
- **NFR-2.3 — Regulatory Readiness:** Support data export, retention policies, versioned consent, and right-to-erasure workflows aligned with HIPAA, GDPR, and PDPL.

### 4.3 Reliability, Concurrency & Data Integrity

- **NFR-3.1 — Double-Booking Prevention:** Enforce non-overlapping doctor time slots at the database level (e.g., PostgreSQL GiST exclusion constraints).
- **NFR-3.2 — Idempotent Financial Operations:** Guarantee that retried payment webhooks or encounter completions never create duplicate invoices or charges.
- **NFR-3.3 — Media Quality & Availability:** Maintain low-latency encrypted video via an SFU architecture with graceful degradation and reconnect recovery.

### 4.4 Platform, Internationalization & Observability

- **NFR-4.1 — Localization & Timezones:** Full i18n support including RTL/Arabic layouts, WCAG accessibility, and strict UTC storage with local timezone rendering.
- **NFR-4.2 — Integrations & Observability:** Provide webhooks/APIs for external systems, structured logging, distributed tracing, metrics, and automated encrypted backups.

## 5. Core Consultation Lifecycle


Every consultation follows a strict state machine to guarantee consistency across scheduling, video access, clinical documentation, and billing:

- **0. PendingPayment:** Slot (and physical room, if in-person) is atomically locked via PostgreSQL GiST exclusion constraint while checkout/payment hold completes; times out to `Cancelled` if unpaid.
- **1. Scheduled:** Payment or hold is confirmed; confirmation and 24h/15m reminders are queued; no video room token is active.
- **2. CheckedIn:** Patient completes pre-visit triage and enters the virtual waiting room; doctor receives real-time notification.
- **3. InProgress:** Doctor admits the patient; short-lived scoped video room tokens are minted for authorized participants.
- **4. Completed:** Call ends; doctor signs immutable SOAP notes and e-prescription; system triggers invoice finalization and patient summary.
- **5. Cancelled / NoShow:** Slot is released (notifying waitlist if enabled); cancellation fee, void, or refund policy is applied idempotently.
