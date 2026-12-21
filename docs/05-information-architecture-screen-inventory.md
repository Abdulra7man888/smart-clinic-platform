# Information Architecture, Sitemap & Master Screen Inventory — Version 1.3

**Project:** Smart Clinic & Telemedicine Platform  
**Scope:** Information Architecture, Role-Based Sitemaps & Master Screen Inventory  
**Target Tools:** FigJam + draw.io (`diagrams/information-architecture-sitemap.drawio` for Git version control) -> feeds directly into Figma Design Systems (Apple HIG & Material Design 3)  
**Naming Standard:** Strictly follows `02-glossary.md` Canonical Naming Guide and maps 100% to `00-srs.md` (v1.1) and `04-user-journeys.md` (v1.1, Flows 1–6).  
**Revision Notes (v1.3):** Aligned dual-platform responsive viewport matrix for Apple HIG (`iOS 393px`, `iPadOS 1024px`, `macOS 1440px`) and Material Design 3 (`Android 412px`, `Tablet 1024px`, `Desktop Web / Windows 1440px`), confirmed 18/18 Patient Portal coverage on Tablet (`1024px`), cleanly removed retired Staff Mobile Web wording from Revision Notes, clarified outer canvas wrapper convention for `SCR-xxx` spec headers in Figma, and updated DoD screen range to explicitly include `SCR-037B` (63 canonical screens).  
**Revision Notes (v1.2):** Added `SCR-037B — Patient Longitudinal Chart` (63 canonical screens total; target of Doctor `Open Chart` and Break-Glass emergency unlock with active red countdown banner), reframed `SCR-039` (*Consultation Activity & Payout Statements*) and `SCR-053` (*Financial Reports, VAT & Consultant Payouts*) for the Hybrid Clinic compensation model, retired Staff Mobile Web in favor of native role apps + Light & Dark modes, added Universal Account Menu popover (`SCR-008`, Light/Dark theme toggle, Sign Out) to Global Chrome, defined focused call chrome on `SCR-017`, clarified `SCR-046` administrative room check-out, and enumerated all mandatory clinical/operational modals.  
**Revision Notes (v1.1):** Added Role-Based Sitemaps & Global Chrome (Section 2), screen `Type` & responsive target metadata, missing SRS screens (`Guest Multi-Party Join`, `Patient Health Profile`, `Patient Insurance/Cards/Subscriptions`, `Patient Follow-Up Chat`, `Patient CarePlan & Handouts`, `Admin FormularyDrug & Clinical Templates`), fixed stray `Flow 7` references, merged redundant Nurse waiting queues, moved `Notification Center` to Shared, and folded `Multi-Party Invite Modal` into `SCR-031`.

---

## 1. Global UI State Matrix & Responsive Targets

### 1.1 Required UI States (Applied to Every Screen)
Every screen ID (`SCR-xxx`) designed in Figma must account for these states where applicable:
1. **Default (Populated):** Happy-path view with realistic clinical/operational data.
2. **Loading (Skeleton):** Non-blocking skeleton loaders or spinners during API/LiveKit initialization.
3. **Empty:** Helpful empty state with clear primary CTA (e.g., *"No upcoming appointments — Find a Doctor"*).
4. **Validation Error:** Inline field-level errors (e.g., invalid OTP, missing mandatory Break-Glass justification, missing allergy override reason).
5. **System / Conflict Error:** Actionable banners/modals for `409 Slot Conflict`, `403 Forbidden`, payment gateway decline, or server timeout.
6. **Offline / Reconnecting:** Persistent top banner and graceful fallback (e.g., LiveKit audio-only fallback and auto-reconnect overlay).
7. **RTL / Arabic Layout:** Mirrored layout, Arabic typography, and directional icon flipping across all workspaces (`NFR-4.1`).

### 1.2 Dual-Platform & Native Viewport Targets (Light & Dark Modes)
The platform ships two production design systems — **Apple HIG Liquid Glass** (`iOS 393px`, `iPadOS 1024px`, `macOS 1440px`) and **Material Design 3** (`Android 412px`, `Tablet 1024px`, `Desktop Web / Windows 1440px`) — with **Staff Mobile Web retired** (only unauthenticated public links `SCR-005` Pharmacy QR & `SCR-006` Guest Video Join open via lightweight browser/App Clip links):
- **Shared & Public Auth (`SCR-001` – `SCR-009`):** Mobile (`393px` iOS / `412px` Android M3), Tablet (`1024px`), and Desktop (`1440px`), native Light & Dark modes (`SCR-005` & `SCR-006` also accessible as instant public links).
- **Patient Portal (`SCR-010` – `SCR-027` — 18/18 screens):** **Mobile App (`393px` iOS / `412px` Android)** + **Tablet App (`1024px` — full 18/18 screens)** + **Desktop (`1440px` macOS App / M3 Desktop Web)** — Light & Dark modes.
- **Doctor Console (`SCR-028` – `SCR-040`, incl. `SCR-037B`):** **Desktop (`1440px`)** + **Doctor Companion Mobile App (`393px` iOS / `412px` Android)** (`SCR-028`, `030`, `031`, `033`, `034`, `037B`) — Light & Dark modes.
- **Nurse / Medical Assistant (`SCR-041` – `SCR-043`):** **Desktop (`1440px`)** + **Bedside Triage Tablet App (`1024px`)** — Light & Dark modes.
- **Receptionist (`SCR-044` – `SCR-048`), Billing Specialist (`SCR-049` – `SCR-054`) & Admin (`SCR-055` – `SCR-062`):** **Desktop-only (`1440px`)** — Light & Dark modes.

### 1.3 Global Application Chrome (Persistent Across Workspaces)
- **Top Bar:** Workspace Title (clean production header; in Figma spec canvases, `SCR-xxx` spec titles sit in a slim canvas header band directly above the rounded device bezel inside each screen wrapper frame for engineering traceability), **Profile / Dependent Switcher** (Patient Portal) OR **Clinic / Branch Switcher** (multi-branch Doctor & StaffMember), **EN / AR (RTL) Toggle**, **Global Notification Bell** (`SCR-009` with Light & Dark overlays), and **Universal Account Menu Popover** (Profile pill → `SCR-008` Account & Privacy, Light/Dark Theme Toggle, Sign Out).
- **Focused Live-Call Chrome (`SCR-017`):** During an active live video visit, hides standard Dependent Switcher / Sidebar navigation and guards exit with an explicit *"Leave Live Visit?"* confirmation dialog to prevent accidental hang-ups.
- **Persistent Banners:** Offline/Reconnecting banner, Active Break-Glass Session indicator (red top strip with countdown timer shown on `SCR-037B` during an active `BreakGlassEvent`), and Outdated Consent / Expiring License warnings.

---

## 2. Role-Based Sitemaps & Navigation Hierarchy

### 2.1 Shared & Public Entry Points
```text
Public / Unauthenticated
├── Sign In & SSO (SCR-001)
├── Sign Up, OTP & MFA (SCR-002)
├── Password Reset (SCR-003)
├── Public eRx QR Verification Portal (SCR-005)
└── Guest / Multi-Party Consultation Join (SCR-006)

Authenticated Shared Overlays & Settings
├── Digital Consent Gate (SCR-004)  [intercepts on login/booking if version outdated]
├── 403 Forbidden & Clinician Break-Glass Prompt (SCR-007)  [Break-Glass CTA visible ONLY to authorized clinicians]
├── Account Settings, MFA, Sessions & Privacy/Export (SCR-008)
└── Global Notification Center Drawer/Page (SCR-009)
```

### 2.2 Patient Portal Sitemap (Bottom Nav on Mobile / Sidebar or Rail on Tablet & Desktop)
```text
Patient Portal [Global Chrome: Dependent Profile Switcher | EN/AR | Notifications]
├── Home -> Patient Dashboard (SCR-010)
├── Find Care
│   ├── Doctor Discovery & Search (SCR-011)
│   └── Doctor Profile & Local-TZ Slot Picker (SCR-012) -> Booking Checkout & Payment (SCR-013)
├── Visits
│   ├── My Appointments & Cancel/Reschedule Policy (SCR-014)
│   │   ├── Pre-Visit Triage & Device Check (SCR-015)
│   │   ├── Virtual Waiting Room (SCR-016)
│   │   └── Live Video Consultation Room — Patient (SCR-017)
│   ├── Async E-Visit Submission & Thread (SCR-018)
│   └── Post-Visit Follow-Up Chat & Review (SCR-019)
├── Health Records
│   ├── Longitudinal EHR Timeline (SCR-020)
│   ├── CarePlan, Medication Reminders & Handouts (SCR-021)
│   ├── E-Prescriptions & Signed PDF/QR Viewer (SCR-022)
│   └── Lab Orders, Results & External PDF Upload (SCR-023)
├── Billing
│   ├── Billing, Invoices & VAT Receipts (SCR-024)
│   └── Insurance Policies, Saved Cards & Subscriptions (SCR-025)
└── Profile
    ├── Health Profile & Medical Baseline (SCR-026)
    └── Family & Dependent Profiles (SCR-027)
```

### 2.3 Doctor Console Sitemap (Left Sidebar — Desktop-First)
```text
Doctor Console [Global Chrome: Clinic/Branch Switcher | Availability Toggle | EN/AR | Notifications]
├── Dashboard -> Doctor Dashboard & Daily Queue (SCR-028)
├── Schedule -> Schedule Templates & Overrides (SCR-029)
├── Consultations
│   ├── Waiting Room Queue & Admit Drawer (SCR-030)
│   ├── Live Consultation Split-Workspace (SCR-031) [includes Multi-Party Invite Modal]
│   │   ├── ClinicalNote Sign-Off & NoteAmendment (SCR-032)
│   │   ├── E-Prescription Authoring & Safety Modal (SCR-033)
│   │   └── CarePlan & Specialist Referral Drawer (SCR-036)
│   ├── Async E-Visit Review Queue (SCR-035)
│   └── Post-Visit Follow-Up Chat Inbox (SCR-038)
├── Diagnostics -> LabOrder Placement & LabResult Review (SCR-034)
├── Patients
│   ├── Patient Directory — ReBAC-Scoped (SCR-037) [out-of-scope -> Local Break-Glass Modal (SCR-007)]
│   └── Patient Longitudinal Chart (SCR-037B) [normal ReBAC open + Active Break-Glass red countdown banner mode]
├── Activity & Payouts -> Consultation Activity & Payout Statements (SCR-039) [Salaried + Commission Hybrid]
└── Credentials -> Doctor Profile, License & Digital Signature (SCR-040)
```

### 2.4 Nurse / Medical Assistant Workspace Sitemap
```text
Nurse / MA Workspace [Global Chrome: Branch Switcher | EN/AR | Notifications]
├── Triage & Waiting Room Readiness Board (SCR-041)
│   └── TriageIntake & Vitals Editor (SCR-042)
└── CarePlan Follow-Up Tasks (SCR-043)
```

### 2.5 Receptionist Workspace Sitemap
```text
Receptionist Workspace [Global Chrome: Branch Switcher | EN/AR | Notifications]
├── Master Calendar -> Multi-Doctor Master Calendar (SCR-044)
├── Book Visit -> Phone / Walk-In Assisted Booking (SCR-045)
├── Check-In -> In-Clinic Check-In & Room Board (SCR-046)
├── Waitlist -> Waitlist & Cancellation Manager (SCR-047)
└── Patients -> Quick Patient Registration (SCR-048)
```

### 2.6 Billing Specialist Workspace Sitemap
```text
Billing Workspace [Global Chrome: Clinic/Branch Switcher | EN/AR | Notifications]
├── Ledger -> Invoices & Payment Ledger (SCR-049)
│   └── Payment Failure, Refund & Void Drawer (SCR-050)
├── Insurance
│   ├── InsurancePolicy & Eligibility Verification (SCR-051)
│   └── InsuranceClaim Queue — CPT/ICD-10 (SCR-052)
├── Reports & Payouts -> Financial Reports, VAT & Consultant Payouts (SCR-053)
└── Pricing -> ServicePricing & SubscriptionPlans (SCR-054)
```

### 2.7 Admin Governance & Compliance Sitemap
```text
Admin Dashboard [Global Chrome: Clinic Switcher | EN/AR | Notifications]
├── Overview -> Clinic Operations & KPI Dashboard (SCR-055)
├── Organization -> Multi-Clinic, Branch, Dept & Room Setup (SCR-056)
├── People & Access
│   ├── Doctor Verification & License Expiry Queue (SCR-057)
│   └── StaffMember & RBAC/ReBAC Role Management (SCR-058)
├── Clinical Catalog -> FormularyDrug & Clinical Templates Manager (SCR-059)
├── Compliance
│   ├── Immutable PHI AuditLog Explorer (SCR-060)
│   └── Break-Glass Emergency Review Queue (SCR-061)
└── Settings -> System Settings & Compliance Policies (SCR-062)
```

---

## 3. Master Screen Inventory (63 Screens Across 7 Workspaces)

### 3.1 Shared, Auth & Public (`SCR-001` – `SCR-009`)
| Screen ID | Screen / Modal Name | Type | Mapped Flow | Key Elements & Required Edge States |
| --- | --- | --- | --- | --- |
| `SCR-001` | Sign In & SSO | Page | Flow 1 | Email/Phone + Password, SSO buttons, Duplicate-account redirect banner, Account locked error |
| `SCR-002` | Sign Up, OTP & Optional MFA | Page | Flow 1 | Registration form, 6-digit OTP input, Resend countdown, Invalid OTP / Lockout error, MFA setup |
| `SCR-003` | Password Reset | Page | Flow 1 | Request reset link/OTP, Set new password, Expired token error |
| `SCR-004` | Digital Consent Gate | Modal / Page | Flow 1 | Telemedicine & Privacy `ConsentRecord` viewer, Version mismatch ("Updated Consent Required") blocker |
| `SCR-005` | Public eRx QR Verification Portal | Page | Flow 4 | Public pharmacy lookup via QR hash; shows `Signed`, `Dispensed`, or `Revoked` verification states (no full PHI leak) with inline confirmation state |
| `SCR-006` | Guest / Multi-Party Consultation Join | Page | Flow 3 | Scoped invite landing page for invited Specialist, Medical Interpreter, or Family Caregiver (`SessionParticipant`): token validation, device check, privacy scope notice, consent checkbox & live join |
| `SCR-007` | 403 Forbidden & Clinician Break-Glass Prompt | Page / Modal | Flow 6 | Access denied state; **Break-Glass Emergency trigger shown ONLY to authorized clinicians** (hidden for Patient/Receptionist/Billing) with mandatory written justification form -> opens `SCR-037B` with active red countdown banner |
| `SCR-008` | Account Settings, MFA, Sessions & Privacy/Export | Page + Modal | Flow 1 / 6 | Language (EN/AR RTL), Timezone, Appearance (Light/Dark/System), Notification Channels (Email/SMS/Push/WhatsApp), Password & MFA setup toggle, Active Devices/Sessions list with per-device Revoke, Signed Consent History, GDPR/PDPL Data Export & Confirmed Right-to-Erasure request (`NFR-2.3`), Sign Out |
| `SCR-009` | Global Notification Center | Drawer / Page | All | Shared across all 6 roles: filterable `Notification` feed (reminders, waiting room, lab/Rx alerts, invoices, license/Break-Glass alerts), mark-read & deep links |

### 3.2 Patient Portal (`SCR-010` – `SCR-027`)
| Screen ID | Screen / Modal Name | Type | Mapped Flow | Key Elements & Required Edge States |
| --- | --- | --- | --- | --- |
| `SCR-010` | Patient Dashboard | Page | All | Next upcoming `Appointment` card (Check-In / Join CTA), Pending tasks (`TriageIntake`, Unpaid `Invoice`), Quick actions, Empty state |
| `SCR-011` | Doctor Discovery & Search | Page | Flow 2 | Filters (`Department`, `Branch`, Language, `ServicePricing`, Visit Type: Video/Audio/In-Person), Verified badge, Empty search state |
| `SCR-012` | Doctor Profile & Local-TZ Slot Picker | Page + Modal | Flow 2 | Bio, `Review` ratings, calendar in local timezone, Video vs. In-Person toggle, `409 Slot Conflict` refresh banner + `WaitlistEntry` modal |
| `SCR-013` | Booking Checkout & Payment | Page | Flow 2 / 5 | Summary, Promo code / `SubscriptionPlan` toggle, `InsurancePolicy` Copay vs. Self-Pay, Payment gateway form, Declined/Retry & Timeout states |
| `SCR-014` | My Appointments & Cancel/Reschedule Policy | Page + Modal | Flow 2 | Upcoming/Past/Cancelled tabs; Cancel/Reschedule modal showing Free Cancel Window vs. Late Fee policy |
| `SCR-015` | Pre-Visit Triage & Device Check | Page | Flow 3 | Dynamic `TriageIntake` form (chief complaint, symptom severity, self-reported vitals, file upload) + Cam/Mic/Bandwidth test with Unblock Guide & Audio-Only fallback |
| `SCR-016` | Virtual Waiting Room | Page + Modal | Flow 3 | Live `WaitingRoomEntry` queue position, estimated wait time, Nurse triage readiness badge, "Leave Queue" confirmation modal |
| `SCR-017` | Live Video Consultation Room — Patient | Page + Modals | Flow 3 | Focused call chrome (Leave-Call confirmation), LiveKit video/audio stage (`bg/mediaStage`), equalized controls (Mute/Cam/Audio-Only/Chat/End), **In-Call Chat & File Share Bottom Sheet/Panel**, **Two-Party Recording Consent Modal**, Poor network Audio-Only fallback, Reconnect overlay & Unrecoverable Abort/Refund state |
| `SCR-018` | Async E-Visit Submission & Thread | Page | Flow 3 | Submit `AsyncConsultation` (symptoms + photos), status badge, doctor clinical response thread |
| `SCR-019` | Post-Visit Follow-Up Chat & Review | Page + Modal | Flow 4 | Time/message-limited post-visit follow-up chat with `Doctor` + Star rating & feedback `Review` modal after `Completed` visit (`FR-7.2`) |
| `SCR-020` | Longitudinal EHR Timeline | Page | Flow 4 | Chronological feed of `Encounter`, `Diagnosis`, `Allergy`, `Referral`, and `MedicalAttachment` records with filters |
| `SCR-021` | CarePlan, Medication Reminders & Handouts | Page | Flow 4 | Active `CarePlan` goals & follow-up dates, medication adherence reminder schedule, and patient education handouts (`FR-4.4`, `FR-7.2`) |
| `SCR-022` | E-Prescriptions & Signed PDF/QR Viewer | Page | Flow 4 | Active/Past/Revoked `Prescription` list, `PrescriptionItem` dosage details, download tamper-evident PDF, QR verification code, pharmacy selector |
| `SCR-023` | Lab Orders, Results & External PDF Upload | Page + Modal | Flow 4 | `LabOrder` status tracker (`Ordered` -> `ReviewedByDoctor`), `LabResult` viewer with abnormal flags + Upload External Lab PDF/Imaging (`MedicalAttachment`) for AI OCR (`FR-5.4`, `FR-7.4`) |
| `SCR-024` | Billing, Invoices & VAT Receipts | Page | Flow 5 | `Invoice` list (`Issued`, `PartiallyPaid`, `Paid`, `Refunded`, `Voided`), Pay Now / Retry CTA, VAT receipt & EOB download |
| `SCR-025` | Insurance Policies, Saved Cards & Subscriptions | Page | Flow 5 | Add/manage `InsurancePolicy` details, saved payment methods, and active `SubscriptionPlan` memberships/multi-visit packages (`FR-6.2`, `FR-6.3`, `FR-6.4`) |
| `SCR-026` | Health Profile & Medical Baseline | Page + Modal | Flow 1 | Avatar, full contact/demographics (email, phone, DOB, biological sex, address), optional National ID/Passport, emergency contact, chronic conditions, surgical/family history, immunizations, editable `Allergy` baseline (`FR-1.2`), Account & Privacy (`SCR-008`), Theme/Notification prefs & Sign Out |
| `SCR-027` | Family & Dependent Profiles | Page + Modal | Flow 1 | Switch active dependent profile, guardian consent & insurance status per dependent, **Add/Edit Dependent Modal** with baseline `Allergy` and guardian consent (`FR-1.3`) |

### 3.3 Doctor Console (`SCR-028` – `SCR-040`)
| Screen ID | Screen / Modal Name | Type | Mapped Flow | Key Elements & Required Edge States |
| --- | --- | --- | --- | --- |
| `SCR-028` | Doctor Dashboard & Daily Queue | Page | Flow 3 / 4 | Today's `Appointment` schedule, live `WaitingRoomEntry` alerts, Urgent Abnormal `LabResult` alert banner, License expiry warning |
| `SCR-029` | Schedule Templates & Overrides | Page | Flow 2 | Weekly recurring `ScheduleTemplate` editor (slot duration, buffer time, `Branch`) + `ScheduleOverride` date-exception calendar |
| `SCR-030` | Waiting Room Queue & Admit Drawer | Page + Drawer | Flow 3 | `CheckedIn` patients with Nurse `TriageIntake` & AI intake summary, "Admit & Start LiveKit Call" CTA, Mark `NoShow` action |
| `SCR-031` | Live Consultation Split-Workspace | Page + Modals | Flow 3 / 4 | Split view: LiveKit video/screen-share (`bg/mediaStage`) + **In-Call Chat & File Share Drawer/Panel** + **Multi-Party Call Invite Modal** (`SessionParticipant`) + **Two-Party Recording Consent Toggle/Modal** + `Patient` Timeline/`Allergy` + AI Scribe `AITranscript` Draft (`Apply`/`Discard`) + Structured SOAP `ClinicalNote` + ICD-10 `Diagnosis` + Abort/Reconnect handling |
| `SCR-032` | ClinicalNote Sign-Off & NoteAmendment | Drawer / Modal | Flow 4 | Final SOAP review & immutable digital signature lock; post-sign "Append `NoteAmendment`" modal with mandatory reason & audit timestamp |
| `SCR-033` | E-Prescription Authoring & Safety Modal | Drawer + Modal | Flow 4 | `FormularyDrug` search, `PrescriptionItem` dosage/refills, **Allergy/Drug Conflict Warning Modal** (Edit or Log Clinical Override Justification), Sign PDF+QR, Revoke/Reissue |
| `SCR-034` | LabOrder Placement & LabResult Review | Page + Drawer | Flow 4 | Place/Cancel `LabOrder`; review AI OCR extracted values with highlighted Abnormal flags, Priority Review queue & "Mark `ReviewedByDoctor`" CTA |
| `SCR-035` | Async E-Visit Review Queue | Page | Flow 3 | Pending `AsyncConsultation` queue, symptom/photo viewer, create `Encounter`, draft response & issue eRx/labs |
| `SCR-036` | CarePlan & Specialist Referral Drawer | Drawer | Flow 4 | Author ongoing `CarePlan` goals, issue internal (`Department`) or external `Referral`, schedule direct follow-up `Appointment` |
| `SCR-037` | Patient Directory — ReBAC-Scoped | Page + Modal | Flow 6 | Searchable directory of treated `Patient` records (`Open Chart` -> `SCR-037B`); attempting out-of-scope patient triggers local **Break-Glass Emergency Modal** (`SCR-007` -> `SCR-037B` with active red countdown banner) |
| `SCR-037B` | Patient Longitudinal Chart (Doctor EHR) | Page | Flow 4 / 6 | Unified chronological patient history (encounters, signed notes + Append Amendment CTA, allergies, active prescriptions, lab trends, uploaded PDFs); displays persistent red **Active Break-Glass Banner** with countdown when opened via emergency override |
| `SCR-038` | Post-Visit Follow-Up Chat Inbox | Page | Flow 4 | Time/message-limited secure post-visit patient messaging threads with reply composer (`FR-7.2`) |
| `SCR-039` | Consultation Activity & Payout Statements | Page | Flow 5 | Hybrid compensation view: monthly completed visit volume & clinical activity summary for all doctors, plus revenue-share `DoctorPayout` statements & downloadable PDFs when on a commission/visiting consultant contract (salaried indicator for staff physicians) |
| `SCR-040` | Doctor Profile, License & Credentials | Page + Modal | Flow 6 | Public profile preview (avatar, bio, experience, languages, specialties, fee), digital signature setup, availability toggle, upload/re-submit medical license & specialty certificates (`Pending`, `Approved`, `Rejected`, `Expired`), Account Settings & Sign Out |

### 3.4 Nurse / Medical Assistant Workspace (`SCR-041` – `SCR-043`)
| Screen ID | Screen / Modal Name | Type | Mapped Flow | Key Elements & Required Edge States |
| --- | --- | --- | --- | --- |
| `SCR-041` | Nurse Triage & Waiting Room Readiness Board | Page | Flow 3 | Unified real-time queue of `CheckedIn` patients with filter tabs (*Needs Triage* / *Device Issues* / *Ready for Doctor*), wait-time alerts & AI intake highlights |
| `SCR-042` | TriageIntake & Vitals Editor | Drawer / Page | Flow 3 | Record/verify BP, HR, Temp, Weight, Chief Complaint, `Allergy` baseline; flag urgent symptoms and mark "Ready for Doctor" |
| `SCR-043` | CarePlan Follow-Up Tasks | Page | Flow 4 | Assigned `CarePlan` follow-up check-ins and medication adherence outreach queue |

### 3.5 Receptionist Workspace (`SCR-044` – `SCR-048`)
| Screen ID | Screen / Modal Name | Type | Mapped Flow | Key Elements & Required Edge States |
| --- | --- | --- | --- | --- |
| `SCR-044` | Multi-Doctor Master Calendar | Page | Flow 2 | Day/Week view across `Doctor` schedules, virtual slots, and physical clinic `Room` allocations |
| `SCR-045` | Phone / Walk-In Assisted Booking | Page | Flow 2 | Quick `Patient` lookup, doctor/slot picker, `409 Slot Conflict` handling, payment/invoice link dispatch |
| `SCR-046` | In-Clinic Check-In & Room Board | Page + Modal | Flow 2 / 3 | Check in walk-in/hybrid patients, assign physical `Room`, administrative **Check Out & Free Room** (clinical completion belongs to Doctor), confirmed `NoShow` action |
| `SCR-047` | Waitlist & Cancellation Manager | Page | Flow 2 | Active `WaitlistEntry` queue, manual or auto-fill slot assignment when cancellations occur |
| `SCR-048` | Quick Patient Registration | Drawer / Page | Flow 1 / 2 | Front-desk onboarding for walk-in `Patient` profiles with `ConsentRecord` capture |

### 3.6 Billing Specialist Workspace (`SCR-049` – `SCR-054`)
| Screen ID | Screen / Modal Name | Type | Mapped Flow | Key Elements & Required Edge States |
| --- | --- | --- | --- | --- |
| `SCR-049` | Invoices & Payment Ledger | Page | Flow 5 | Filter `Invoice` by status (`Issued`, `PartiallyPaid`, `Paid`, `Refunded`, `Voided`), `Payment` log & idempotency key audit |
| `SCR-050` | Payment Failure, Refund & Void Drawer | Drawer | Flow 5 | Retry failed capture, issue full/partial refund (`Paid`/`PartiallyPaid` -> `Refunded`), apply late-cancel/`NoShow` fee, void unpaid invoice |
| `SCR-051` | InsurancePolicy & Eligibility Verification | Page | Flow 5 | Verify `Patient` `InsurancePolicy` coverage, copay, and annual deductible rules |
| `SCR-052` | InsuranceClaim Queue — CPT/ICD-10 | Page + Modal | Flow 5 | Submit `InsuranceClaim`, track insurer EOB status, Denied claim modal (**Appeal Claim** or **Re-Bill Patient**) |
| `SCR-053` | Financial Reports, VAT & Consultant Payouts | Page + Modal | Flow 5 | ZATCA VAT tax ledger (`0%` eligible citizen care / `15%` standard VAT) & accounting CSV/PDF exports for all clinics, plus optional `DoctorPayout` approval batch for visiting/commission consultants (salaried doctors excluded automatically) |
| `SCR-054` | ServicePricing & SubscriptionPlans | Page | Flow 5 / 6 | Configure `ServicePricing` by `Doctor`/`Department`/visit type, promo codes, and `SubscriptionPlan` catalog |

### 3.7 Admin Governance & Compliance (`SCR-055` – `SCR-062`)
| Screen ID | Screen / Modal Name | Type | Mapped Flow | Key Elements & Required Edge States |
| --- | --- | --- | --- | --- |
| `SCR-055` | Clinic Operations & KPI Dashboard | Page | Flow 6 | Operational KPIs: completed visits, no-show rate, revenue, average wait times, active clinics/branches |
| `SCR-056` | Multi-Clinic, Branch, Dept & Room Setup | Page | Flow 6 | Provision `Clinic`, `Branch`, `Department`, physical `Room`, and per-clinic branding |
| `SCR-057` | Doctor Verification & License Expiry Queue | Page | Flow 6 | Review credentials, Approve/Reject with reason, view auto-suspended expired licenses |
| `SCR-058` | StaffMember & RBAC/ReBAC Role Management | Page | Flow 6 | Provision `StaffMember` accounts, assign roles (`Nurse`, `Receptionist`, `Billing Specialist`, `Admin`), manage `Branch` scoping |
| `SCR-059` | FormularyDrug & Clinical Templates Manager | Page | Flow 3 / 4 | Manage `FormularyDrug` catalog, specialty SOAP `ClinicalNote` templates, and dynamic `TriageIntake` questionnaires (`FR-1.5`, `FR-4.2`, `FR-5.1`) |
| `SCR-060` | Immutable PHI AuditLog Explorer | Page | Flow 6 | Filterable, read-only log of all PHI reads, writes, exports, allergy overrides, and `403 Forbidden` events |
| `SCR-061` | Break-Glass Emergency Review Queue | Page | Flow 6 | Real-time alerts for `BreakGlassEvent`, inspect written clinical justification & `1:1` `AuditLog`, mark post-incident review complete |
| `SCR-062` | System Settings & Compliance Policies | Page | Flow 1 / 6 | Manage `ConsentRecord` versions, cancellation/NoShow windows, notification channels (Email/SMS/Push/WhatsApp), i18n/RTL & retention policies |

---

## 4. Definition of Done Verification
- [x] Role-based sitemaps & navigation hierarchy defined for all 6 roles + shared auth/public entry points.
- [x] Global app chrome (Dependent Switcher, Branch Switcher, EN/AR RTL, Notifications, Break-Glass banner) specified.
- [x] 100% of user journey happy paths and error/recovery flows mapped to concrete screens (63 canonical screens: `SCR-001` – `SCR-062` + `SCR-037B`) with explicit `Type` and dual-platform responsive targets.
- [x] Zero stray flow references, zero redundant screens, and strict canonical entity naming from `02-glossary.md`.
