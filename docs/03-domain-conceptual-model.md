# Bounded Contexts, Conceptual Data Model & State Machines — Version 1.2

**Project:** Smart Clinic & Telemedicine Platform  
**Scope:** Conceptual Domain Design — Zero-Orphan Baseline  
**Target Tools:** draw.io (via Antigravity MCP)  
**Naming Standard:** Strictly follows `02-glossary.md` Canonical Naming Guide.  
**Revision Notes (v1.2):** Aligned `DoctorPayout` cardinality to `Doctor 1 : 0..N DoctorPayout` to support hybrid clinic compensation (salaried staff doctors generate 0 payout statements; visiting/commission consultants receive periodic revenue-share payouts).  
**Revision Notes (v1.1):** Closed all orphan concepts (`ServicePricing`), promoted prose-referenced links (`Doctor -> AsyncConsultation`, `InsurancePolicy -> InsuranceClaim`, `AITranscript -> ClinicalNote`, `BreakGlassEvent -> AuditLog`) to explicit relationships, added multi-tenancy/clinical links (`Branch`, `StaffMember`, `Department`, `User`, `TriageIntake`, `ConsentRecord`), and added missing waiting-room/refund state transitions.

---

## 1. Bounded Contexts (7 Core Domains)

The platform is partitioned into seven decoupled bounded contexts so each domain owns its data and business invariants:

| # | Bounded Context | Responsibility | Core Conceptual Entities |
| --- | --- | --- | --- |
| 1 | **Identity & Tenancy** | Multi-clinic hierarchy, user accounts, roles, doctor verification, and patient/dependent profiles | `Clinic`, `Branch`, `Department`, `User`, `Patient`, `Doctor`, `StaffMember`, `ConsentRecord` |
| 2 | **Scheduling** | Doctor availability, hybrid visit slots, bookings, waitlists, and clinic room allocation | `ScheduleTemplate`, `ScheduleOverride`, `Room`, `Appointment`, `WaitlistEntry` |
| 3 | **Consultations & Media** | Virtual waiting room, live WebRTC/LiveKit rooms, multi-party invites, in-call chat, recordings, and async e-visits | `WaitingRoomEntry`, `VideoSession`, `SessionParticipant`, `ChatMessage`, `AsyncConsultation` |
| 4 | **EHR & Clinical Documentation** | Longitudinal patient history, encounters, immutable SOAP notes, amendments, diagnoses, referrals, and care plans | `Encounter`, `TriageIntake`, `ClinicalNote`, `NoteAmendment`, `Diagnosis`, `Allergy`, `MedicalAttachment`, `Referral`, `CarePlan` |
| 5 | **Prescriptions & Diagnostics** | Drug formulary, signed e-prescriptions with QR verification, pharmacy dispensing, and lab/imaging orders | `FormularyDrug`, `Prescription`, `PrescriptionItem`, `LabOrder`, `LabResult` |
| 6 | **Billing & Insurance** | Dynamic pricing, invoices, online payments, refunds, packages/subscriptions, insurance claims, and doctor payouts | `ServicePricing`, `SubscriptionPlan`, `Invoice`, `InvoiceItem`, `Payment`, `InsurancePolicy`, `InsuranceClaim`, `DoctorPayout` |
| 7 | **Engagement, AI & Compliance** | Multi-channel notifications, ratings/reviews, AI scribe/OCR artifacts, and immutable PHI audit logs | `Notification`, `Review`, `AITranscript`, `AuditLog`, `BreakGlassEvent` |

---

## 2. Conceptual Data Model (Entities & Relationships)

> **Rule:** This is a conceptual model—focus on business entities, relationships, and cardinalities (`1:1`, `1:N`, `M:N`). Physical PostgreSQL column types and indexes belong in Database Design.

### 2.1 Identity & Tenancy Relationships
- `Clinic` **1 : N** `Branch` — A clinic operates one or more physical or virtual branches.
- `Branch` **1 : N** `Department` — A branch organizes care into medical departments/specialties.
- `Clinic` **M : N** `Doctor` — Doctors can work across multiple clinics/branches (with per-branch assignment).
- `Department` **M : N** `Doctor` — Doctors practice within one or more medical departments/specialties.
- `Branch` **1 : N** `StaffMember` — Clinic staff (Nurse, Receptionist, Billing Specialist, Admin) are scoped to a branch.
- `User` **1 : 0..1** `Patient` — A user account may have a patient profile.
- `User` **1 : 0..1** `Doctor` — A user account may have a verified doctor profile (with license & credentials).
- `User` **1 : 0..1** `StaffMember` — A user account may belong to clinic staff (Nurse, Receptionist, Billing Specialist, Admin).
- `Patient` **1 : N** `Patient` (Dependent) — A primary patient account holder can manage dependent profiles (children, elderly).
- `Patient` **1 : N** `ConsentRecord` — A patient signs versioned digital consent forms (telemedicine, privacy, recording).

### 2.2 Scheduling Relationships
- `Doctor` **1 : N** `ScheduleTemplate` — A doctor defines recurring weekly availability rules.
- `Branch` **1 : N** `ScheduleTemplate` — Each recurring availability template is scoped to a specific branch.
- `Doctor` **1 : N** `ScheduleOverride` — A doctor defines date-specific exceptions (holidays, blocked hours, extra shifts).
- `Branch` **1 : N** `Room` — A branch has physical rooms for in-person hybrid visits.
- `Branch` **1 : N** `Appointment` — Every appointment (virtual or in-person) belongs to a clinic branch.
- `Patient` **1 : N** `Appointment` — A patient books many appointments over time.
- `Doctor` **1 : N** `Appointment` — A doctor has many scheduled appointments (non-overlapping invariant).
- `Room` **0..1 : N** `Appointment` (optional) — In-person appointments reserve a physical room; virtual visits do not.
- `Appointment` **0..1 : N** `Appointment` (Follow-up) — Follow-up or recurring bookings can link back to an originating appointment.
- `Patient` **1 : N** `WaitlistEntry` — A patient can join waitlists for earlier slots.
- `Doctor` **1 : N** `WaitlistEntry` — Waitlist entries target a specific doctor's schedule.

### 2.3 Consultations & Media Relationships
- `Appointment` **1 : 0..1** `WaitingRoomEntry` — A checked-in appointment enters the virtual waiting room queue.
- `Appointment` **1 : 0..1** `VideoSession` — A virtual appointment spawns a LiveKit video/audio session.
- `VideoSession` **1 : N** `SessionParticipant` — Tracks participants (Patient, Doctor, optional Specialist/Interpreter/Caregiver).
- `User` **1 : N** `SessionParticipant` — Identifies the authenticated user participating in a live session.
- `VideoSession` **1 : N** `ChatMessage` — In-call text messages and shared files.
- `User` **1 : N** `ChatMessage` — Identifies the sender of each in-call message or shared file.
- `ConsentRecord` **0..1 : N** `VideoSession` (optional) — Explicit two-party recording consent gating recorded video sessions.
- `Patient` **1 : N** `AsyncConsultation` — Store-and-forward e-visits submitted by a patient.
- `Doctor` **1 : N** `AsyncConsultation` — Store-and-forward e-visits assigned to a doctor for asynchronous review.

### 2.4 EHR & Clinical Documentation Relationships
- `Appointment` **1 : 0..1** `Encounter` — When a scheduled consultation occurs, it creates one clinical Encounter.
- `AsyncConsultation` **1 : 0..1** `Encounter` — An asynchronous e-visit produces a clinical Encounter for longitudinal EHR continuity.
- `Appointment` **1 : 0..1** `TriageIntake` — Pre-visit questionnaire, chief complaint, and vitals collected at check-in prior to admission.
- `Encounter` **1 : 0..1** `TriageIntake` — Links the completed pre-visit triage record into the clinical Encounter.
- `StaffMember` **0..1 : N** `TriageIntake` (optional) — A Nurse/Medical Assistant may review intake and record vitals.
- `Encounter` **1 : N** `ClinicalNote` — Structured SOAP notes authored during the encounter (immutable once signed).
- `ClinicalNote` **1 : N** `NoteAmendment` — Append-only corrections linked to a signed ClinicalNote.
- `Encounter` **1 : N** `Diagnosis` — ICD-10 coded diagnoses recorded during the encounter.
- `Patient` **1 : N** `Allergy` — Longitudinal allergy and adverse reaction baseline (triggers clinical safety alerts during prescribing).
- `Encounter` **1 : N** `MedicalAttachment` — Uploaded lab PDFs, imaging scans, or clinical documents.
- `Encounter` **1 : N** `Referral` — Specialist referrals issued during the encounter.
- `Department` **0..1 : N** `Referral` (optional) — Internal referrals target a clinic department/specialty (external referrals store external destination details).
- `Encounter` **1 : 0..1** `CarePlan` — Ongoing treatment plan and follow-up goals.

### 2.5 Prescriptions & Diagnostics Relationships
- `Encounter` **1 : N** `Prescription` — Digitally signed e-prescriptions issued during an encounter.
- `Prescription` **1 : N** `PrescriptionItem` — Individual medication lines (dosage, frequency, duration, refills); checked against `Allergy` records.
- `FormularyDrug` **1 : N** `PrescriptionItem` — Links each prescribed line to the standardized drug formulary.
- `Encounter` **1 : N** `LabOrder` — Diagnostic lab or imaging orders placed by the doctor.
- `LabOrder` **1 : N** `LabResult` — Ingested lab results (PDF/structured) with abnormal-value flags.

### 2.6 Billing & Insurance Relationships
- `Clinic` **1 : N** `ServicePricing` — Clinics configure fee schedules by doctor, specialty, or visit type.
- `ServicePricing` **0..1 : N** `InvoiceItem` (optional) — Invoice line items reference the configured pricing rule applied.
- `Clinic` **1 : N** `SubscriptionPlan` — Clinics define monthly care memberships and bundled multi-visit packages.
- `Patient` **M : N** `SubscriptionPlan` — Patients enroll in active care memberships or multi-visit packages.
- `SubscriptionPlan` **0..1 : N** `Invoice` (optional) — Membership renewals or package purchases generate itemized invoices.
- `Appointment` **1 : 0..1** `Invoice` — Itemized financial bill for the consultation (idempotent).
- `Invoice` **1 : N** `InvoiceItem` — Line items (consultation fee, lab fee, late-cancel fee, discount, VAT).
- `Invoice` **1 : N** `Payment` — Payment attempts, captures, holds, and refunds.
- `Patient` **1 : N** `InsurancePolicy` — Stored insurance coverage details.
- `Invoice` **1 : 0..1** `InsuranceClaim` — CPT/ICD-10 reimbursement claim generated for an invoice.
- `InsurancePolicy` **1 : N** `InsuranceClaim` — Claims submitted against a patient's active insurance policy.
- `Doctor` **1 : 0..N** `DoctorPayout` (optional — applies only to visiting/commission consultant contracts; salaried staff doctors generate `0` payout rows).
- `Clinic` **1 : 0..N** `DoctorPayout` — Consultant payout statements scoped to a clinic's financial ledger alongside VAT & accounting exports.

### 2.7 Engagement, AI & Compliance Relationships
- `User` **1 : N** `Notification` — Multi-channel alerts (Email, SMS, Push, WhatsApp).
- `Encounter` **1 : 0..1** `Review` — Post-visit patient rating and feedback for the doctor.
- `VideoSession` **1 : 0..1** `AITranscript` — Consented AI scribe transcription of a live session.
- `AITranscript` **1 : 0..1** `ClinicalNote` — AI transcript used to draft a structured SOAP note for doctor review and signature.
- `User` **1 : N** `AuditLog` — Immutable log of every PHI read, write, or export.
- `User` **1 : N** `BreakGlassEvent` — Emergency access override initiated by an authorized clinician with mandatory justification.
- `Patient` **1 : N** `BreakGlassEvent` — Identifies the patient whose restricted PHI record was accessed via break-glass.
- `BreakGlassEvent` **1 : 1** `AuditLog` — Every break-glass override writes a mandatory, high-priority immutable audit entry.

---

## 3. Core State Machines

### 3.1 Appointment & Consultation Lifecycle
- `PendingPayment` → `Scheduled` (payment/hold confirmed) OR `Cancelled` (payment timeout)
- `Scheduled` → `CheckedIn` (patient completes triage & enters waiting room)
- `Scheduled` → `Cancelled` (cancelled within/outside policy) OR `NoShow` (grace period expired)
- `CheckedIn` → `InProgress` (doctor admits patient; LiveKit room tokens minted)
- `CheckedIn` → `Cancelled` (patient leaves/cancels before admission) OR `NoShow` (unresponsive when called)
- `InProgress` → `Completed` (call ends; clinical notes/eRx finalized; invoice settled)
- `InProgress` → `Cancelled` (unrecoverable technical failure / aborted visit prior to completion)

### 3.2 Prescription Lifecycle
- `Draft` → `Signed` (doctor digitally signs; PDF + QR hash generated; becomes immutable)
- `Signed` → `Dispensed` (pharmacy fulfills via API or manual verification)
- `Signed` → `Revoked` (doctor cancels with reason; creates linked amendment/new Rx if needed)

### 3.3 LabOrder Lifecycle
- `Ordered` → `SampleCollected` → `ResultReceived` → `ReviewedByDoctor` (patient notified; abnormal flags highlighted)
- `Ordered` → `Cancelled`

### 3.4 Invoice Lifecycle
- `Draft` → `Issued` → `Paid` (full payment captured)
- `Issued` → `PartiallyPaid` (e.g., patient paid copay, awaiting insurance claim) → `Paid` (remaining balance/claim settled)
- `PartiallyPaid` → `Refunded` (partial payment/copay refunded if cancelled or adjusted)
- `Paid` → `Refunded` (full or partial refund)
- `Issued` → `Voided` (cancelled before payment)

---

## 4. Antigravity MCP Prompt (Copy-Ready for draw.io)

Use the prompt below inside **Antigravity** to generate the domain model diagrams in **draw.io**:

> Read `docs/03-domain-conceptual-model.md` and `docs/02-glossary.md`. Using the draw.io MCP tool, create a multi-page draw.io diagram file named `diagrams/domain-conceptual-model.drawio` with three clean, color-coded pages:
> 1. **Page 1 — Bounded Context Map**: Show the 7 bounded contexts as color-coded containers with their core entities inside and labeled arrows showing cross-context dependencies (e.g., Scheduling -> Consultations -> EHR -> Billing).
> 2. **Page 2 — Conceptual ERD**: Show all conceptual entities grouped by bounded context with crow's-foot cardinality arrows (`1:1`, `1:N`, `M:N`) matching Section 2. Do not include physical SQL column types.
> 3. **Page 3 — Core State Machines**: Draw the 4 state machine diagrams (Appointment/Consultation, Prescription, LabOrder, Invoice) with clear start/end nodes and labeled transition arrows matching Section 3.
> Ensure zero overlapping labels, clean orthogonal routing, and exact canonical entity names from `02-glossary.md`.
