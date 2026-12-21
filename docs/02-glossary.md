# Smart Clinic & Telemedicine Platform

**Project Glossary, Terminology & Abbreviations Dictionary — Version 1.0**


Purpose: This document defines the Ubiquitous Language, domain terminology, and technical abbreviations used across the Smart Clinic & Telemedicine Platform. It is written so that non-medical team members, engineers, designers, and AI tools (such as Antigravity and MCP agents) share the exact same understanding and naming conventions.


## 1. Healthcare & Clinical Terminology


| Term / Abbr. | Full Name / Category | Plain-Language Definition & Project Context |
| --- | --- | --- |
| Telemedicine | Remote Clinical Care | Delivering medical consultations, diagnoses, and follow-ups remotely using video, audio, or secure messaging. |
| Appointment | Scheduled Booking | A reserved time slot between a Patient and a Doctor (virtual or in-person). An Appointment precedes an Encounter. |
| Encounter | Clinical Visit / Session | The actual medical interaction that takes place during an Appointment, where clinical notes, diagnoses, and prescriptions are recorded. |
| Triage | Pre-Visit Assessment | Collecting a patient's symptoms, severity, and basic vitals before the consultation so the doctor is prepared. |
| Chief Complaint | Primary Reason for Visit | The main symptom or concern the patient reports for booking the consultation (e.g., 'persistent cough for 5 days'). |
| Vitals | Vital Signs | Core body measurements such as blood pressure (BP), heart rate, temperature, respiratory rate, and weight. |
| SOAP Note | Subjective, Objective, Assessment, Plan | A standard structured format doctors use to write clinical notes: what the patient says (S), measurable findings (O), diagnosis (A), and treatment steps (P). |
| Amendment | Clinical Record Correction | A linked, versioned addition to a signed clinical note. Signed medical records are never overwritten; mistakes are corrected via amendments. |
| Longitudinal Record | Chronological Health History | A unified timeline of a patient's entire medical history across all visits, labs, diagnoses, allergies, and prescriptions. |
| E-Prescription (eRx) | Electronic Prescription | A structured, digitally signed medication order issued by a doctor, rendered as a tamper-evident PDF with a verification QR code. |
| Formulary | Approved Drug Catalog | A structured database of medications, strengths, and dosage forms used to prevent typos when doctors write prescriptions. |
| E-Dispensing | Electronic Pharmacy Fulfillment | Sending an e-prescription directly to a pharmacy's system via API so the patient can pick up or receive medication. |
| Referral | Specialist Recommendation | A formal clinical order sending a patient to another specialist (inside or outside the clinic) for further evaluation. |
| Care Plan | Ongoing Treatment Plan | A structured set of goals, medications, lifestyle instructions, and follow-up dates assigned to a patient. |
| E-Visit (Async) | Asynchronous Consultation | A store-and-forward visit where a patient submits symptoms/photos and a doctor reviews and responds later without a live video call. |
| Clinical Alert | Decision Support Warning | An automated safety warning shown to a doctor (e.g., prescribing a drug the patient is allergic to, or a dangerous drug-drug interaction). |
| Ambient Scribe | AI Clinical Transcription | An AI feature that listens to a consented consultation and drafts a structured SOAP note for the doctor to review and sign. |


## 2. Medical Standards & Coding Abbreviations


| Term / Abbr. | Full Name / Category | Plain-Language Definition & Project Context |
| --- | --- | --- |
| EHR | Electronic Health Record | A comprehensive digital medical record designed to be shared across clinics and care providers over a patient's lifetime. |
| EMR | Electronic Medical Record | A digital version of a patient's chart within a single clinic. In this project, we use EHR as the primary term. |
| PHI | Protected Health Information | Any health-related data that can identify a specific patient (e.g., name, national ID, diagnoses, lab results, prescriptions). Requires strict security and audit logging. |
| FHIR | Fast Healthcare Interoperability Resources | A global healthcare data standard (by HL7) that separates administrative data (Patient, Appointment) from clinical data (Encounter, Condition, MedicationRequest). |
| HL7 | Health Level Seven International | The international organization that develops healthcare data exchange standards, including FHIR. |
| ICD-10 | International Classification of Diseases, 10th Rev. | The standard global coding system for medical diagnoses (e.g., J06.9 for acute upper respiratory infection). |
| CPT | Current Procedural Terminology | Standard medical codes describing procedures and services rendered, used primarily for billing and insurance claims. |
| DICOM | Digital Imaging and Communications in Medicine | The standard file format for medical imaging scans such as X-rays, MRIs, and CT scans. |
| Rx | Medical Prescription | Traditional shorthand for a medication prescription. |


## 3. Clinic Operations & Billing Terminology


| Term / Abbr. | Full Name / Category | Plain-Language Definition & Project Context |
| --- | --- | --- |
| Slot | Bookable Time Window | A discrete unit of a doctor's availability (e.g., 20 or 30 minutes) that a patient can reserve. |
| Buffer Time | Gap Between Appointments | Automatic padding (e.g., 5–10 minutes) between consecutive slots so doctors can finish notes before the next patient. |
| Override / Exception | Schedule Modification | A date-specific change to a doctor's recurring weekly schedule (e.g., blocking a holiday or adding extra hours on a Saturday). |
| Waitlist | Standby Queue | A list of patients waiting for an earlier slot; automatically notified if another patient cancels. |
| No-Show | Missed Appointment | When a patient fails to check in or join a scheduled consultation within the clinic's grace period. |
| Hybrid Visit | Virtual + In-Person Support | Supporting both remote video/audio consultations and physical in-clinic visits with room assignment in one scheduling engine. |
| Multi-Tenancy | Multi-Clinic Architecture | A single software deployment serving multiple independent clinics or branches while keeping their data, staff, and branding isolated. |
| Copay | Copayment | A fixed amount an insured patient pays out of pocket for a consultation, while insurance covers the remainder. |
| Deductible | Annual Out-of-Pocket Threshold | The amount an insured patient must pay each year before their insurance plan begins covering costs. |
| Claim | Insurance Reimbursement Request | A formal billing submission (with ICD-10 and CPT codes) sent to an insurer to get paid for a consultation. |
| EOB | Explanation of Benefits | A statement from an insurer detailing what was billed, what the insurer paid, and what the patient owes. |
| VAT / E-Invoicing | Value-Added Tax Electronic Invoice | Tax-compliant digital invoicing (e.g., ZATCA-style structured invoices) required by local financial regulations. |
| Idempotency | Safe Retry Guarantee | Ensuring that repeating the same operation (like a payment webhook or invoice creation) produces the exact same result without creating duplicates. |


## 4. Security, Privacy & Compliance Abbreviations


| Term / Abbr. | Full Name / Category | Plain-Language Definition & Project Context |
| --- | --- | --- |
| HIPAA | Health Insurance Portability and Accountability Act | US healthcare privacy and security law; widely used globally as a benchmark for protecting PHI. |
| GDPR | General Data Protection Regulation | European Union data privacy law governing consent, data export, and right to erasure. |
| PDPL | Personal Data Protection Law | Saudi Arabia's national data privacy regulation governing how personal and health data is collected, stored, and processed. |
| RBAC | Role-Based Access Control | Restricting system access based on a user's role (Patient, Doctor, Nurse, Receptionist, Billing, Admin). |
| ReBAC | Relationship-Based Access Control | Fine-grained access control based on relationships—e.g., a Doctor can only read medical records for Patients they have an active or past Encounter with. |
| Break-Glass | Emergency Access Override | A controlled mechanism allowing an authorized clinician to access a restricted patient record in an emergency, requiring a written reason and triggering an immediate audit alert. |
| Audit Log | Immutable Access Trail | An append-only security log recording every read, write, or export of PHI (who, what, when, and from where). |
| MFA / 2FA | Multi-Factor / Two-Factor Authentication | Requiring a second verification step (e.g., OTP or authenticator app) in addition to a password. |
| SSO | Single Sign-On | Allowing users to log in using an external identity provider (e.g., Google, Microsoft, or clinic enterprise login). |
| JWT | JSON Web Token | A digitally signed, compact token used to authenticate API requests and carry user identity/role claims. |
| TLS | Transport Layer Security | Encryption protocol protecting all web and API traffic in transit (HTTPS). |
| DTLS-SRTP | Datagram TLS / Secure Real-Time Transport | Standard encryption protocols securing WebRTC audio and video streams in transit. |


## 5. Software Architecture, Media & Design Terminology


| Term / Abbr. | Full Name / Category | Plain-Language Definition & Project Context |
| --- | --- | --- |
| WebRTC | Web Real-Time Communication | Browser and mobile standard for low-latency live video, audio, and data streaming. |
| SFU | Selective Forwarding Unit | A media server architecture (like LiveKit) that receives video streams and forwards them efficiently to participants, enabling multi-party calls and adaptive quality. |
| LiveKit | Open-Source WebRTC SFU Platform | The real-time video/audio infrastructure used to manage consultation rooms, short-lived access tokens, and encrypted media tracks. |
| Bounded Context | Domain-Driven Design Boundary | A logical boundary grouping closely related features and data (e.g., Scheduling vs. Billing) so modules stay decoupled. |
| Conceptual Model | High-Level Domain Diagram | An abstract diagram showing business entities and how they relate, without database-specific column types or SQL details. |
| ERD | Entity-Relationship Diagram | A visual diagram of database tables, columns, primary/foreign keys, and relationships (Logical = normalized structure; Physical = PostgreSQL-specific types and indexes). |
| GiST Exclusion | PostgreSQL Exclusion Constraint | A database-level constraint (EXCLUDE USING gist) that mathematically prevents overlapping time ranges, eliminating double-booking race conditions. |
| State Machine | Finite State Lifecycle | A strict set of allowed statuses and transitions (e.g., Scheduled -> CheckedIn -> InProgress -> Completed) that prevents invalid states. |
| OpenAPI | REST API Specification Standard | A machine-readable contract (YAML/JSON) defining all HTTP endpoints, request/response schemas, and error codes. |
| WebSocket | Full-Duplex Real-Time Connection | A persistent connection between client and server used for instant updates like waiting-room status and in-call chat. |
| Presigned URL | Temporary Secure File Link | A short-lived, cryptographically signed link to upload or download private files (lab PDFs, prescriptions) from S3-compatible object storage. |
| OCR | Optical Character Recognition | Extracting machine-readable text and structured values from scanned images or PDF lab reports. |
| i18n | Internationalization | Designing the software to support multiple languages (e.g., English and Arabic) without code changes. |
| RTL | Right-to-Left Layout | UI layout mirroring required for Arabic and other right-to-left scripts. |
| WCAG | Web Content Accessibility Guidelines | International standards ensuring the UI is usable by people with visual, motor, or cognitive disabilities. |
| SRS | Software Requirements Specification | The formal baseline document listing all functional and non-functional requirements of the system. |
| MCP | Model Context Protocol | A standard protocol allowing AI coding/design agents (like Antigravity) to connect directly to external tools such as Figma, Miro, draw.io, and GitHub. |


## 6. Canonical Naming Guide for AI Tools


To prevent naming drift across Miro flows, Figma screens, draw.io diagrams, PostgreSQL tables, and Rust / Next.js / Native client code, all human contributors and AI tools (Antigravity, Nano Banana 3, MCP agents) must use these exact canonical names:


| Canonical Name | Avoid Using | Meaning in This Project |
| --- | --- | --- |
| Clinic / Branch | Hospital, Tenant, Org | The healthcare organization (Clinic) and its physical or virtual locations (Branch). |
| Patient | Customer, Client, Member | The person receiving medical care (including Dependent profiles). |
| Doctor | Physician, Provider, Clinician | A licensed medical practitioner conducting consultations and signing records. |
| Appointment | Booking, Reservation, Meeting | The scheduled time slot before and after the visit. |
| Encounter | Session, Call, Visit Record | The clinical record created when a consultation actually occurs. |
| ClinicalNote | DoctorNote, Chart, Summary | The structured, immutable SOAP note attached to an Encounter. |
| Prescription | Rx, MedOrder, Script | The signed e-prescription containing one or more medication line items. |
| LabOrder | TestRequest, Diagnostic | A doctor's order for laboratory or imaging tests. |
| Invoice | Bill, Charge, Statement | The itemized financial document generated for an Appointment or package. |
| AuditLog | ActivityLog, History, Trace | The immutable compliance log of all PHI reads, writes, and break-glass events. |
