# Phase 2: Complete User Journeys & Edge-Case Flows — Version 1.1

**Project:** Smart Clinic & Telemedicine Platform  
**Phase:** Phase 2 (User Journeys, Swimlanes & Failure/Recovery Flows)  
**Target Tools:** FigJam (via Figma MCP) + draw.io (`diagrams/phase2-user-journeys.drawio` for Git version control)  
**Baseline Alignment:** Strictly follows `00-srs.md` (v1.1), `02-glossary.md` (Canonical Naming), and `03-phase1-conceptual-model.md` (v1.2 Hybrid Compensation Baseline).  
**Revision Notes (v1.1):** Updated Flow 5 for hybrid clinic compensation (salaried staff doctors vs. commission/visiting consultants + ZATCA 0%/15% VAT e-invoicing) and Flow 6 Break-Glass emergency landing on `SCR-037B` Longitudinal Patient Chart with active red countdown banner.

---

## 1. Role Coverage Matrix

Every one of the six platform roles has explicit happy-path and error/recovery flows mapped across six cohesive end-to-end journeys:

| Flow # | Journey Name | Participating Roles | Core Canonical Entities Touched | Key Edge / Failure Scenarios |
| --- | --- | --- | --- | --- |
| **Flow 1** | Patient Onboarding, Dependents & Consent | `Patient` | `User`, `Patient`, `Allergy`, `ConsentRecord`, `Notification`, `AuditLog` | Expired/invalid OTP, duplicate account, outdated consent version, minor/dependent governance |
| **Flow 2** | Doctor Discovery, Hybrid Booking, Waitlist & Payment | `Patient`, `Receptionist`, `Doctor` | `Clinic`, `Branch`, `Department`, `Doctor`, `ScheduleTemplate`, `ScheduleOverride`, `Room`, `ServicePricing`, `Appointment`, `WaitlistEntry`, `Invoice`, `Payment`, `Notification` | Double-booking conflict (GiST exclusion), payment timeout/failure, late cancellation vs. free cancellation, no-show & waitlist backfill |
| **Flow 3** | Pre-Visit Triage, Waiting Room, Live Video & Async E-Visits | `Patient`, `Nurse / Medical Assistant` (`StaffMember`), `Doctor` | `Appointment`, `TriageIntake`, `WaitingRoomEntry`, `VideoSession`, `SessionParticipant`, `ChatMessage`, `ConsentRecord`, `AITranscript`, `AsyncConsultation`, `Encounter` | Camera/mic denied, poor bandwidth audio fallback, mid-call drop & reconnect, unrecoverable abort, waiting-room no-show/leave, two-party recording consent declined |
| **Flow 4** | Clinical Documentation (EHR), E-Prescriptions & Diagnostics | `Doctor`, `Patient` | `Encounter`, `ClinicalNote`, `NoteAmendment`, `Diagnosis`, `Allergy`, `MedicalAttachment`, `Referral`, `CarePlan`, `FormularyDrug`, `Prescription`, `PrescriptionItem`, `LabOrder`, `LabResult`, `Review` | Drug-allergy / drug-drug alert override, post-signature correction (`NoteAmendment`), `Prescription` revocation & re-issue, `LabOrder` cancellation, abnormal lab urgent alert |
| **Flow 5** | Billing, Insurance Claims, Refunds & Doctor Payouts | `Billing Specialist` (`StaffMember`), `Patient`, `Doctor` | `ServicePricing`, `SubscriptionPlan`, `Invoice`, `InvoiceItem`, `Payment`, `InsurancePolicy`, `InsuranceClaim`, `DoctorPayout`, `Notification`, `AuditLog` | Duplicate payment webhook (idempotency), insurance ineligibility/claim denial, partial copay settlement, full/partial refund, pre-payment void |
| **Flow 6** | Clinic Governance, Verification, RBAC/ReBAC & Break-Glass | `Admin` (`StaffMember`), `Doctor`, `StaffMember` | `Clinic`, `Branch`, `Department`, `Room`, `Doctor`, `StaffMember`, `User`, `Patient`, `AuditLog`, `BreakGlassEvent`, `Notification` | Rejected/expired doctor license (auto-suspend slots), unauthorized ReBAC PHI access denied (`403`), Break-Glass emergency override + mandatory Admin audit review |

---

## 2. Detailed Journey Specifications

### Flow 1: Patient Onboarding, Dependent Profiles & Digital Consent
**SRS Coverage:** FR-1.1, FR-1.2, FR-1.3, FR-1.4, NFR-1.1, NFR-2.2, NFR-2.3  
**Roles:** `Patient`

#### Happy Path
1. **Register / SSO:** User signs up with email/phone + password or SSO/OAuth (`User` created).
2. **Verify Identity & MFA:** System sends OTP verification via SMS/Email (`Notification`). User confirms OTP and optionally enables MFA/2FA.
3. **Complete Baseline Profile:** System creates `Patient` profile (`User 1:0..1 Patient`); patient captures demographics, optional national ID/passport, emergency contacts, chronic conditions, and baseline `Allergy` records.
4. **Optional Dependent Profiles:** Primary account holder adds dependent profiles (children or elderly) via `Patient 1:N Patient` (Dependent) and records each dependent's baseline `Allergy` and medical history.
5. **Versioned Digital Consent:** Patient reviews and signs telemedicine consent and privacy policy (HIPAA/GDPR/PDPL), creating immutable versioned `ConsentRecord` entries.
6. **Onboarding Complete:** `AuditLog` records profile/consent creation; patient is unlocked to book consultations.

#### Error & Edge-Case Paths
- **Duplicate Email/Phone:** System blocks duplicate registration and prompts login or password recovery without leaking PHI.
- **OTP Expired / Invalid:** System displays remaining attempts, allows throttled OTP resend, and locks temporarily on brute-force threshold.
- **Outdated Consent Version:** On login or booking, if a newer policy version is active, system intercepts and requires signing a new `ConsentRecord` before proceeding.
- **Dependent Access Control:** Dependents do not require separate credentials; primary `Patient` manages bookings, consents, and records under explicit guardian linkage.

---

### Flow 2: Doctor Discovery, Hybrid Booking, Waitlist & Payment
**SRS Coverage:** FR-2.1, FR-2.2, FR-2.3, FR-2.4, FR-2.5, FR-6.1, FR-6.2, FR-7.1, NFR-3.1, NFR-3.2, NFR-4.1  
**Roles:** `Patient`, `Receptionist` (`StaffMember`), `Doctor`

#### Happy Path
1. **Discovery & Slot Lookup:** `Patient` (or `Receptionist` on a phone/walk-in call) filters verified `Doctor` profiles by `Department`/specialty, `Branch`, language, rating (`Review`), and `ServicePricing`. System computes available slots from `ScheduleTemplate`, `ScheduleOverride`, buffer times, and existing bookings, rendered in the user's local timezone (stored in UTC).
2. **Visit Type & Resource Selection:** User selects visit mode—Virtual Video, Audio-Only, or In-Person (`Branch` + optional `Room` allocation)—and optionally links a follow-up `Appointment`.
3. **Slot Lock (`PendingPayment`):** System attempts atomic insert into `Appointment` guarded by PostgreSQL **GiST exclusion constraint** (preventing overlapping doctor or room intervals). `Appointment` enters `PendingPayment` and creates an idempotent `Invoice` (`Draft → Issued`).
4. **Payment Hold / Capture:** Patient pays via online gateway, saved payment method, promo code, or active `SubscriptionPlan` (`Payment` captured).
5. **Booking Confirmed (`Scheduled`):** `Appointment` transitions `PendingPayment → Scheduled`. System queues multi-channel `Notification` confirmation plus 24h and 15m reminders.

#### Error & Edge-Case Paths
- **Double-Booking Race Condition (GiST Conflict):** Two users select the exact same slot concurrently. Database rejects the second insert cleanly (`409 Conflict`). System refreshes live slots and offers nearest alternatives or one-click enrollment in `WaitlistEntry`.
- **Payment Failed / Hold Timeout:** Gateway declines card or 10–15 min hold timer expires. System transitions `Appointment` `PendingPayment → Cancelled`, marks `Invoice` `Issued → Voided`, releases the slot, and triggers waitlist notifications if applicable.
- **Cancellation (Within vs. Outside Policy):**
  - *Within free window:* `Appointment` (`Scheduled → Cancelled`), `Room` released, full refund (`Paid → Refunded`) or void (`Issued → Voided`), `WaitlistEntry` patients notified automatically.
  - *Late cancellation:* Configurable late-cancel fee applied as an `InvoiceItem`; remaining deposit refunded idempotently.
- **No-Show Detection:** Patient fails to check in within clinic grace period. System transitions `Scheduled → NoShow`, applies clinic no-show fee policy, logs event, and notifies `Receptionist`/`Doctor`.
- **Waitlist Slot Release:** When any `Appointment` is cancelled or rescheduled, system notifies matching `WaitlistEntry` patients in queue order with a time-boxed booking link.

---

### Flow 3: Pre-Visit Triage, Waiting Room, Live Video & Async E-Visits
**SRS Coverage:** FR-1.5, FR-3.1, FR-3.2, FR-3.3, FR-3.4, FR-3.5, FR-3.6, FR-7.3, FR-7.4, NFR-2.1, NFR-3.3  
**Roles:** `Patient`, `Nurse / Medical Assistant` (`StaffMember`), `Doctor`

#### Happy Path (Live Virtual / Hybrid Consultation)
1. **Pre-Visit Triage & Device Check:** Before slot time, `Patient` submits `TriageIntake` (chief complaint, symptom severity, self-reported vitals) and runs automated camera, mic, and bandwidth checks. Optional AI Intake summarizes questionnaire for clinicians.
2. **Check-In (`CheckedIn`):** `Appointment` transitions `Scheduled → CheckedIn`; system creates `WaitingRoomEntry` showing live queue position and ETA via WebSocket.
3. **Nurse Triage Review:** `Nurse / Medical Assistant` (`StaffMember`) reviews `TriageIntake`, records verified vitals, flags urgent findings, and marks patient ready.
4. **Doctor Admission (`InProgress`):** `Doctor` admits patient from waiting room. System transitions `Appointment` `CheckedIn → InProgress`, creates `VideoSession` (for virtual visits) and `Encounter` (linking `TriageIntake`), and mints short-lived scoped **LiveKit** tokens for authorized `SessionParticipant` records.
5. **Encrypted Consultation:** Live DTLS-SRTP video/audio session runs with screen sharing, in-call `ChatMessage` (with presigned file attachments), optional multi-party invite (Specialist, Interpreter, Caregiver → added as `SessionParticipant`), optional two-party consented recording (`ConsentRecord`), and optional AI Ambient Scribe (`AITranscript`).
6. **Session End:** Doctor ends call, revoking active media tokens and proceeding directly to Flow 4 clinical sign-off.

#### Happy Path (Asynchronous E-Visit)
1. **Submit E-Visit:** `Patient` submits `AsyncConsultation` with symptoms, history, and uploaded photos (`MedicalAttachment`).
2. **Doctor Async Review:** Assigned `Doctor` reviews asynchronously, creates a linked `Encounter`, responds with clinical advice, and optionally issues a `Prescription` or `LabOrder` (Flow 4).

#### Error & Edge-Case Paths
- **Camera / Mic Permission Denied:** Pre-call check detects blocked browser/OS media permission; shows step-by-step unblock guide and allows explicit fallback to **Audio-Only** mode or phone bridge.
- **Poor Network / Mid-Call Drop:** LiveKit detects packet loss → automatically degrades video to **Audio-Only** fallback. On disconnect, client auto-reconnects with a fresh short-lived token into the same `VideoSession` within the reconnect window.
- **Unrecoverable Technical Failure:** If connection cannot be restored before clinical completion, doctor aborts session (`InProgress → Cancelled`), triggering automatic refund or priority reschedule policy.
- **Two-Party Recording Consent Declined:** Recording and `AITranscript` remain strictly disabled unless both `Patient` and `Doctor` record active consent (`ConsentRecord`).
- **Waiting-Room Abandonment / Unresponsive:** Patient leaves queue (`CheckedIn → Cancelled`) or does not respond when admitted (`CheckedIn → NoShow`), releasing doctor schedule and applying policy.

---

### Flow 4: Clinical Documentation (EHR), E-Prescriptions & Diagnostic Orders
**SRS Coverage:** FR-4.1, FR-4.2, FR-4.3, FR-4.4, FR-4.5, FR-5.1, FR-5.2, FR-5.3, FR-5.4, FR-7.2, FR-7.3, FR-7.4, NFR-2.2  
**Roles:** `Doctor`, `Patient`

#### Happy Path
1. **Longitudinal Timeline Review:** Inside `Encounter`, `Doctor` views chronological `Patient` history: `Allergy` baseline, prior `Diagnosis`, medications, `LabResult`, and `MedicalAttachment` files.
2. **Structured Documentation:** Doctor reviews optional AI-drafted SOAP note (`AITranscript → ClinicalNote`), edits specialty template, assigns ICD-10 `Diagnosis` codes, creates optional `CarePlan` and internal/external `Referral` (to `Department` or external specialist), and attaches documents.
3. **Immutable Clinical Sign-Off:** Doctor digitally signs `ClinicalNote`; record becomes **immutable** (locked against overwrite; `AuditLog` recorded).
4. **E-Prescription Authoring & Safety Checks:** Doctor creates `Prescription` (`Draft`) with `PrescriptionItem` lines backed by `FormularyDrug`. Automated Clinical Decision Support checks each line against `Patient` `Allergy` records and active medications.
5. **Signed PDF + QR & Dispensing:** Doctor digitally signs `Prescription` (`Draft → Signed`); system generates tamper-evident PDF + cryptographic QR verification hash, notifies `Patient`, and optionally transmits via e-dispensing API. Pharmacy verifies and fulfills (`Signed → Dispensed`).
6. **Lab & Imaging Orders:** Doctor places `LabOrder` (`Ordered`). Lab collects sample (`SampleCollected`), ingests PDF or structured `LabResult` (`ResultReceived`) with optional AI OCR extraction and automated abnormal-value flags. Doctor reviews (`ReviewedByDoctor`), notifying `Patient`.
7. **Encounter Finalization (`Completed`):** `Appointment` transitions `InProgress → Completed`, triggering Flow 5 invoice finalization, patient visit summary `Notification`, time-limited follow-up chat, and optional post-visit `Review`.

#### Error & Edge-Case Paths
- **Drug-Allergy / Drug-Drug Interaction Alert:** Safety engine fires high-severity warning before signing. Doctor must either swap/remove the `PrescriptionItem` or enter a mandatory clinical override reason (permanently recorded in `AuditLog`).
- **Correction After Clinical Note Sign-Off:** Because signed `ClinicalNote` records are immutable, doctor appends a linked, versioned `NoteAmendment` with reason and timestamp—original text is never mutated.
- **Prescription Revocation / Correction:** If an error is found after signing (before dispensing), doctor revokes (`Signed → Revoked`) with mandatory reason, invalidating the QR verification hash, and creates a linked replacement `Prescription`.
- **LabOrder Cancellation:** Doctor or patient cancels test before specimen collection (`Ordered → Cancelled`).
- **Critical Abnormal Lab Result:** Automated flag highlights out-of-range values in doctor inbox with urgent `Notification`, prompting immediate follow-up `Appointment` or care plan update.

---

### Flow 5: Billing, Insurance Claims, Refunds & Doctor Payouts
**SRS Coverage:** FR-6.1, FR-6.2, FR-6.3, FR-6.4, FR-6.5, FR-7.1, NFR-3.2, NFR-2.2  
**Roles:** `Billing Specialist` (`StaffMember`), `Patient`, `Doctor`

#### Happy Path
1. **Idempotent Invoice Generation:** Triggered by booking (`Appointment`), membership renewal (`SubscriptionPlan`), or completed services (`LabOrder`/consultation). System resolves `ServicePricing`, generates itemized `Invoice` (`Draft → Issued`) with `InvoiceItem` lines and VAT/tax e-invoice fields using an **idempotency key**.
2. **Insurance Eligibility & Copay Split:** If `Patient` has an active `InsurancePolicy`, `Billing Specialist` (or automated check) verifies eligibility and calculates copay/deductible.
3. **Payment Capture:**
   - *Self-Pay:* Patient pays full balance (`Payment` captured) → `Invoice` transitions `Issued → Paid`.
   - *Insured:* Patient pays copay → `Invoice` transitions `Issued → PartiallyPaid`; `Billing Specialist` submits CPT/ICD-10 `InsuranceClaim` linked to `Invoice` and `InsurancePolicy`. When insurer approves and remits EOB payment, `Invoice` transitions `PartiallyPaid → Paid`.
4. **Receipts & VAT Accounting:** System applies statutory VAT rules (0% eligible citizen healthcare / 15% standard VAT), sends downloadable VAT-compliant receipt (`Notification`), and logs financial event in `AuditLog`.
5. **Financial Reports & Optional Consultant Payouts (Hybrid Model):** On settlement cycle, `Billing Specialist` exports clinic VAT/accounting ledgers for all encounters. If a `Doctor` operates under a commission/visiting consultant contract (rather than salaried staff), system computes configured revenue shares and generates `DoctorPayout` statements for approval and transfer.

#### Error & Edge-Case Paths
- **Duplicate Payment Webhook / Encounter Completion Retry:** Idempotency key check detects previously processed event and returns existing `Invoice`/`Payment` state without creating duplicate charges.
- **Payment Gateway Failure:** Declined card or timeout marks `Payment` attempt failed; `Invoice` stays `Issued` and prompts patient to retry with another payment method.
- **Insurance Claim Denied / Partially Adjusted:** Insurer rejects or reduces `InsuranceClaim`. `Billing Specialist` either submits corrected claim appeal (fixing CPT/ICD-10 coding) or transfers uncovered balance to patient invoice.
- **Full or Partial Refund:** Eligible cancellation, aborted call, or billing dispute triggers gateway refund (`Paid → Refunded` or `PartiallyPaid → Refunded`) with audit trail and updated credit note.
- **Pre-Payment Cancellation:** Unpaid invoice cancelled before capture transitions `Issued → Voided`.

---

### Flow 6: Clinic Governance, Verification, RBAC/ReBAC & Break-Glass Emergency Access
**SRS Coverage:** FR-2.6, FR-2.7, NFR-1.1, NFR-1.2, NFR-1.3, NFR-2.2, NFR-2.3  
**Roles:** `Admin` (`StaffMember`), `Doctor`, `StaffMember`

#### Happy Path (Multi-Clinic Setup & Doctor Verification)
1. **Tenant & Resource Provisioning:** `Admin` creates/configures `Clinic`, `Branch` locations, `Department` specialties, physical `Room` inventory, `ServicePricing`, `SubscriptionPlan` catalog, and `StaffMember` role assignments.
2. **Doctor Credential Onboarding:** New `Doctor` submits medical license, credentials, and specialty certificates. `Admin` verifies authenticity and records license expiration date → `Doctor` becomes discoverable and bookable.
3. **Continuous RBAC + ReBAC Enforcement:** On every PHI request, authorization middleware verifies: (a) authenticated `User` role (RBAC) and (b) active or historical care relationship (`Appointment` / `Encounter` / `Branch` assignment — ReBAC). Every PHI read, create, update, and export appends an immutable `AuditLog` record.

#### Error & Edge-Case Paths
- **Doctor License Rejected or Expired:**
  - *Rejected:* `Admin` rejects verification with reason; `Doctor` remains unlisted and receives `Notification` to resubmit documents.
  - *Expired:* Automated daily check flags expired license → suspends new slot bookings immediately, alerts `Admin` and `Doctor` (`Notification`), and requires re-verification before reactivation.
- **Unauthorized PHI Access (ReBAC Denied):** A clinician or staff member attempts to open a `Patient` chart with no care relationship. System blocks request (`403 Forbidden`) and writes a security `AuditLog` entry.
- **Break-Glass Emergency Access:**
  1. Clinician faces a life-safety emergency requiring immediate access to a restricted `Patient` chart outside normal ReBAC scope.
  2. Clinician initiates **Break-Glass Override** and enters mandatory written clinical justification (blocked if empty).
  3. System grants time-boxed emergency read access to the patient's Longitudinal Chart (`SCR-037B`) with a persistent red **Active Break-Glass Banner** and countdown timer, creates a `BreakGlassEvent` linked to `User` (actor) and `Patient` (target), writes a mandatory **`1:1` high-priority `AuditLog`** entry, and fires an immediate real-time alert `Notification` to `Admin`.
  4. `Admin` conducts mandatory post-incident audit review of the `BreakGlassEvent` and `AuditLog` trail for regulatory compliance (HIPAA/GDPR/PDPL).

---

## 3. Definition of Done Verification (Phase 2)
- [x] All 6 user roles (`Patient`, `Doctor`, `Nurse / Medical Assistant`, `Receptionist`, `Billing Specialist`, `Admin`) mapped end-to-end.
- [x] All required happy paths covered: registration/verification, dependents, discovery & hybrid booking, payment & refunds, pre-visit triage, waiting room, live video + async e-visits, SOAP charting, e-prescriptions, lab orders, insurance claims, payouts, and clinic governance.
- [x] All required error & edge-case recovery paths explicitly defined: double-booking conflict, payment failure/timeout, camera/mic denied, mid-call network drop/reconnect, no-show & late cancellation, drug-allergy alert, signed note amendment, prescription revocation, insurance claim denial, license expiry, ReBAC denial, and break-glass emergency access.
- [x] Exact canonical entity names from `02-glossary.md` and state transitions from `03-phase1-conceptual-model.md` (v1.2).
