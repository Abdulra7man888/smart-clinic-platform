# System Architecture, Security (RBAC/ReBAC) & API Contract Specification — Version 1.2

**Project:** Smart Clinic & Telemedicine Platform  
**Scope:** System Architecture, Security & API Contract  
**Status:** **Locked, Hardened & PG16 Verified Baseline (v1.2)** (December 21, 2026)  
**Revision Notes (v1.2 — Architecture & Security Readiness Hardening):** Authored & live-verified [`0012_runtime_outbox_and_rls_hardening.sql`](../db/migrations/0012_runtime_outbox_and_rls_hardening.sql) on PostgreSQL 16 (closing Patient cross-tenant RLS/write deadlock, staff/patient pre-auth login RLS via `auth_resolve_login_context()`, walk-in OTP claim via `auth_claim_walkin_patient()`, dedicated `app_worker` `NOBYPASSRLS` role via unspoofable `pg_has_role()`, Draft `ON DELETE CASCADE` trigger crashes, async signed Rx PDF write, nullable `medical_attachments` for `SCR-040`/`SCR-006`, nullable `ai_transcripts.transcript_encrypted` while `Transcribing`, voided-invoice re-issuance, `data_privacy_requests` tenant scoping, and internal auth on `patient_anonymize_pii()`); patched AsyncAPI v1.1.1 bidirectional envelopes & OpenAPI v1.1.1 parity; locked `AD-13` (Next.js M3 Web-First v1.0 + v1.1 Native Clients native SwiftUI/Kotlin) and `AD-14` (Moyasar primary v1.0 payment adapter + trait-based dev mocks).  
**Revision Notes (v1.1 — Principal Engineering Hardening Pass):** Resolved all 4 `app_runtime` (`NOBYPASSRLS`) pre-auth/webhook/walk-in RLS traps via narrow `SECURITY DEFINER` helpers, clinic-scoped webhook routes, and `patients.registered_clinic_id`; added the purely additive v1.0 Implementation migration manifest (`0012_runtime_outbox_and_rls_hardening.sql`); separated `PlatformAdmin` vs. Clinic `Admin`; attached `guestInviteToken` security to `SCR-006` live session endpoints; added missing state-machine endpoints (`Signed -> Dispensed`, `LabOrder` sample/result ingestion, AI Scribe `Discard`, consent revocation, GDPR erasure admin processing, `POST /webhooks/livekit`, and `POST /compliance/break-glass/lookup`); hardened `api/asyncapi.yaml` (`EventEnvelopeBase`/`channel` on all multiplexed frames, mid-call `auth.refresh`, bounded Redis Streams `XADD MAXLEN ~200` + `EXPIRE 300` replay); added `SELECT ... FOR UPDATE` payment hold-expiry race guard (`422 HOLD_EXPIRED` + auto-refund), `ETag`/`If-Match` (`412`) optimistic concurrency, `cancellation_policy_preview`, and consistent RFC 7807 `4xx` responses; simplified to a 4-crate Cargo workspace, direct PostgreSQL `outbox_events` (`FOR UPDATE SKIP LOCKED` + `LISTEN/NOTIFY` instant wake-up + 15–30s fallback poll), consolidated endpoints (`me` aliases + unified `/waiting-room`), and zero-crossing Page 1 Tier 4 diagram layout.  
**Baseline Alignment:** 100% aligned with `docs/00-srs.md` (v1.1), `docs/01-engineering-roadmap.md` (v1.1), `docs/02-glossary.md` (Canonical Naming), `docs/03-domain-conceptual-model.md` (v1.2 — 7 Bounded Contexts, 45 Canonical Entities, 69 Relationships, 4 State Machines), `docs/04-user-journeys.md` (v1.1 — Flows 1–6), `docs/05-information-architecture-screen-inventory.md` (v1.3 — 63 Canonical Screens), `docs/06-design-system-apple-hig.md` (v3.2) / `docs/06b-design-system-material3.md` (v1.0 — 43 Modals/Sheets & 10 Global States), and `docs/07-database-design.md` (v1.1 Locked — 59 PostgreSQL tables, 71 ENUMs, 117 indexes, `app_runtime` RLS).  
**Companion Deliverables:**
- Multi-Page Architecture Diagram: [`diagrams/system-architecture.drawio`](../diagrams/system-architecture.drawio) (3 pages: Zero-Crossing Deployment Topology, Security/RBAC/ReBAC/Break-Glass Flow, Critical Runtime Sequences)
- REST API Contract (OpenAPI 3.1.0): [`api/openapi.yaml`](../api/openapi.yaml)
- Real-Time WebSocket Contract (AsyncAPI 3.0.0): [`api/asyncapi.yaml`](../api/asyncapi.yaml)

---

## 1. Locked Architectural Decisions (v1.2 Hardened)

These architectural decisions extend database architectural decisions `AD-1`–`AD-6` and incorporate the v1.1 pragmatic simplifications:

| # | Decision Area | Locked Choice (v1.1) | Rationale & Database & Implementation Alignment |
| --- | --- | --- | --- |
| **AD-7** | **Backend Topology (v1.0)** | **Rust / Axum Modular Monolith — 4-Crate Cargo Workspace** (`clinic-domain` containing 7 strict `mod` Bounded Contexts, `clinic-infra`, `clinic-api`, `clinic-worker`) | Preserves single PostgreSQL ACID transaction boundaries across Scheduling (`GiST`), Billing (`invoices`), and Compliance (`audit_logs` + `break_glass_events`), eliminates Rust orphan-rule/cyclic-crate friction while maintaining strict `pub(crate)` bounded-context boundaries and separate deployable API/Worker binaries. |
| **AD-8** | **API & Real-Time Transport** | **REST (`/api/v1`, OpenAPI 3.1.0) + Authenticated WebSocket (`/ws/v1`, AsyncAPI 3.0.0)** | Clean HTTP caching, `ETag`/`If-Match` optimistic concurrency, RFC 7807 structured errors, native `Idempotency-Key` support, and bidirectional multiplexed WebSockets with `auth.refresh` mid-call token rotation and 5-minute missed-event replay. |
| **AD-9** | **Pagination Strategy** | **Hybrid:** Keyset / Cursor (`cursor` + `limit` over RFC 9562 UUIDv7) for high-volume feeds & timelines; optional Offset (`page` + `per_page`) for Admin/Billing tables | Exploits Database `AD-1` time-ordered UUIDv7 PKs for `O(1)` index seek on `audit_logs`, `notifications`, `chat_messages`, `follow_up_messages`, `encounters`, and `appointments`, while enabling page-jump table UX on `SCR-049`, `SCR-052`, `SCR-057`, `SCR-058`, and `SCR-060`. |
| **AD-10** | **Background Jobs & Async Reliability** | **Direct PostgreSQL Transactional Outbox (`outbox_events` + `FOR UPDATE SKIP LOCKED` + `LISTEN/NOTIFY` instant wake-up + 15–30s fallback poll)**; **Redis** reserved strictly for cache, GCRA rate limiting, and WS Pub/Sub + 5-min replay Streams | Eliminates redundant Outbox-to-Redis queue relay failure modes while keeping 100% ACID durability for ZATCA, webhooks, OTPs, Break-Glass alerts, waitlist backfill, and AI/OCR jobs. `LISTEN/NOTIFY` provides sub-50ms wake-up latency for OTPs and Break-Glass alerts, while the 15–30s fallback poll guarantees zero dropped jobs if a notify connection reconnects. |
| **AD-11** | **KMS & Field-Level Encryption (`NFR-2.1`)** | **Cloud KMS (AWS KMS / GCP KMS in KSA-resident region) + App-Layer AES-256-GCM Envelope Encryption** | Matches Database `AD-4` (`*_encrypted BYTEA`, `*_hash` HMAC-SHA256 blind indexes, `encryption_key_version`). Master KEKs remain hardware-bound in KSA-resident Cloud KMS (PDPL residency); short-TTL in-memory DEK caching (zeroized on drop) yields sub-millisecond Rust crypto with zero-downtime key rotation. |
| **AD-12** | **Break-Glass Emergency Policy (`NFR-1.3`)** | **30-minute default TTL (clinic-configurable `15–60` min via `clinics.break_glass_ttl_minutes`), early clinician revoke, strictly Read-Only EHR scope on `SCR-037B` + audit-logged `POST /compliance/break-glass/lookup`** | Solves the emergency patient discovery catch-22 safely via exact MRN/National-ID HMAC lookup, grants immediate Read-Only EHR access on `SCR-037B` with persistent red countdown banner, writes mandatory `1:1` Critical `AuditLog`, alerts Clinic `Admin` instantaneously via `LISTEN/NOTIFY` + WS, and blocks all clinical writes under Break-Glass. |
| **AD-13** | **Client Stack & Monorepo (`v1.0 Web-First` vs `v1.1 Native`)** | **Single Monorepo (`backend/`, `web/`, `db/`, `api/`, `docs/`, `diagrams/`); Web-First v1.0 in Next.js (React + TypeScript, Material Design 3 `06b` + EN/AR RTL + Light/Dark); Native SwiftUI (Apple HIG `06`) & Kotlin Compose (`06b`) in v1.1 Native Clients** | Enables full local build & verification on Windows for all 63 screens + public `SCR-005`/`SCR-006` links in v1.0 while keeping native Apple HIG and Android M3 clients cleanly decoupled behind the locked OpenAPI 3.1.1 + AsyncAPI 3.0.1 contracts. |
| **AD-14** | **Worker DB Role & External Adapters** | **Dedicated `app_worker` DB role (`NOBYPASSRLS` + `pg_has_role()` RLS helper); Moyasar primary v1.0 payment adapter; trait-based local mocks/emulators for KMS, ZATCA, NPHIES, Pharmacy, SMS/WhatsApp & AI/OCR** | Prevents `app_runtime` from spoofing worker privileges while letting `clinic-worker` execute cross-clinic sweepers & `clinic_id IS NULL` jobs safely; allows 100% deterministic local/CI testing and drop-in production KSA provider swaps via env vars. |

---

## 2. Logical & Deployment Architecture

### 2.1 Cargo Workspace & Modular Monolith Structure (4 Crates · 7 Bounded Context Modules)

```text
smart-clinic-backend/
├── Cargo.toml
├── crates/
│   ├── clinic-domain/               # Core domain logic, UUIDv7, RFC 7807 errors, RLS TxGuard, Audit emitter
│   │   └── src/
│   │       ├── shared/              # AuthClaims, ProblemDetails, OptimisticLock (ETag), OutboxEvent
│   │       ├── identity_tenancy/    # BC1 (14 tables): clinics, branches, departments, users, patients, doctors, staff, consents, privacy
│   │       ├── scheduling/          # BC2 (5 tables): schedule_templates, schedule_overrides, rooms, appointments, waitlist_entries
│   │       ├── consultations_media/ # BC3 (6 tables): waiting_room_entries, video_sessions, session_participants, chat, async, follow_up
│   │       ├── ehr_clinical/        # BC4 (12 tables): encounters, triage, clinical_notes, amendments, diagnoses, allergies, attachments, referrals, care_plans
│   │       ├── prescriptions_labs/  # BC5 (5 tables): formulary_drugs, prescriptions, prescription_items, lab_orders, lab_results
│   │       ├── billing_insurance/   # BC6 (12 tables): service_pricings, plans, promos, invoices, payments, webhooks, insurance, doctor_payouts
│   │       └── engagement_compliance/ # BC7 (5 tables): notifications, reviews, ai_transcripts, audit_logs, break_glass_events
│   ├── clinic-infra/                # PgBouncer/SQLx repos, Redis (cache/GCRA/WS PubSub+Streams), Cloud KMS AEAD, LiveKit, S3+ClamAV, Moyasar/HyperPay/Stripe, ZATCA, NPHIES, Pharmacy, Comms, AI/OCR
│   ├── clinic-api/                  # Binary: Axum HTTP (/api/v1) + WebSocket (/ws/v1) server
│   └── clinic-worker/               # Binary: Direct PG outbox_events (LISTEN/NOTIFY + SKIP LOCKED + 15-30s fallback) & cron sweepers
└── db/migrations/                   # Locked Core Schema (0001..0011) + Runtime Hardening (0012_runtime_outbox_and_rls_hardening.sql)
```

**Module Isolation Rules:**
1. Each bounded-context module inside `clinic-domain` owns write mutations exclusively to its assigned PostgreSQL tables (covering all **59/59 locked core domain tables**).
2. Synchronous cross-context operations pass the active RLS-configured `&mut sqlx::Transaction<'_, Postgres>` through typed module service functions inside a single PostgreSQL ACID boundary (e.g., GiST appointment insert + invoice creation + audit log + `outbox_events` insert).
3. Asynchronous cross-context and external side effects commit an `outbox_events` row in the same transaction; a lightweight `AFTER INSERT` trigger fires `pg_notify('outbox_events_channel', NEW.topic)` so `clinic-worker` wakes up immediately upon commit.

### 2.2 Infrastructure & Runtime Topology

| Layer | Component | Responsibility & Production Hardening |
| --- | --- | --- |
| **Clients** | Apple HIG Native (`iOS` / `iPadOS` / `macOS`), Material Design 3 (`Android` / `Tablet` / `Desktop Web`), Public Links (`SCR-005`, `SCR-006`) | TLS 1.3 only, certificate pinning on native apps, UTC-to-local rendering, full `en`/`ar` RTL mirroring, offline-tolerant read cache + `ETag`/`If-Match` sync + idempotent retry queue. |
| **Edge / Ingress** | WAF + Cloud Load Balancer / API Gateway | TLS 1.3 termination, DDoS protection, WebSocket upgrade (`/ws/v1`), strict HSTS / CSP / CORS, webhook route filtering (`/webhooks/*`), direct-to-S3 presigned PUT bypass for binary attachments. |
| **Compute (API)** | Stateless `clinic-api` pods (Rust / Axum / Tokio) | Horizontally auto-scaled behind LB. Connects to PostgreSQL strictly through PgBouncer as `app_runtime` (`NOBYPASSRLS`). Multiplexed WebSockets bridged across pods via Redis Pub/Sub + bounded 5-min Streams. |
| **Compute (Workers)** | `clinic-worker` pods (Rust / Tokio / SQLx) | Connects as dedicated least-privilege `app_worker` (`NOBYPASSRLS`, no `DELETE` on clinical/financial/audit tables, unspoofable `pg_has_role()` RLS access). Maintains a dedicated direct PostgreSQL connection (bypassing PgBouncer transaction pool) for `LISTEN outbox_events_channel`, executes jobs via pooled `FOR UPDATE SKIP LOCKED` claims + 15–30s fallback poll, and runs scheduled cron sweepers. |
| **Database** | PostgreSQL 16+ Primary + Read Replica behind **PgBouncer (Transaction Pooling)** | Primary handles OLTP writes, `app_runtime` RLS (`SET LOCAL app.*`), GiST exclusions, partitioned `audit_logs`, and `outbox_events`. Read replica serves non-PHI Admin KPI aggregates (`SCR-055`) via `app_readonly_analytics`. AES-256 disk encryption + PITR WAL backups in KSA. |
| **Cache & Real-Time** | Redis 7+ Cluster (TLS + AUTH) | Strictly scoped to: (1) GCRA rate limiting & OTP resend throttling, (2) WebSocket cross-pod Pub/Sub fan-out, (3) bounded 5-minute WebSocket replay Streams (`XADD MAXLEN ~200` + `EXPIRE 300`), and (4) short-lived revoked JTI / Break-Glass revocation cache. |
| **Media SFU** | **LiveKit WebRTC SFU** (KSA-resident + TURN/TLS 443) | Mandatory **DTLS-SRTP** encryption (`NFR-2.1`), short-lived scoped room JWTs (≤15 min TTL), simulcast + automatic `AudioOnlyFallback`, multi-party guest admission (`SCR-006`), signed webhooks (`POST /webhooks/livekit`), and Egress recording strictly gated by two active `SessionRecording` `ConsentRecord` rows (`FR-3.5`). |
| **Object Storage** | **Private S3-Compatible Storage** (KSA, SSE-KMS, versioning, public access blocked) | Stores signed eRx PDFs, ZATCA invoice PDFs, lab PDFs, DICOM/symptom attachments, doctor licenses/signatures, EOB documents, GDPR/PDPL exports, and consented recordings. Uploads use short-lived Presigned PUT (≤5m) into `quarantine/`, client calls `POST /attachments/{id}/confirm-upload`, ClamAV + magic-byte MIME worker updates `scan_status` (`PendingScan -> Clean | Infected`) and promotes clean objects to `clinical/`. Downloads use Presigned GET (≤3m) strictly after RBAC/ReBAC + `scan_status = 'Clean'` + `PHIRead` audit check. |
| **Key Management** | **Cloud KMS (KSA Region)** | Hardware-backed KEKs with annual rotation and IAM separation from DBAs. `clinic-api`/`clinic-worker` unwrap DEKs per `encryption_key_version`, cache in memory (15-min TTL, `zeroize` on drop), and perform local AES-256-GCM AEAD + HMAC-SHA256 blind indexing. |

### 2.3 External System Adapters & Inbound Webhooks

| Adapter / Webhook | Target Provider(s) | Pattern, Tenant Resolution & Failure Handling |
| --- | --- | --- |
| **Payment Gateways** | Moyasar, HyperPay (Mada / Apple Pay / STC Pay), Stripe | Outbound calls pass `payments.idempotency_key`. Inbound webhooks hit **clinic-scoped URL** `POST /webhooks/payments/{provider}/{clinicId}` verified with per-clinic HMAC secret + timestamp replay window, setting `SET LOCAL app.current_clinic_id = clinicId` cleanly under `app_runtime` RLS. Persisted into `payment_webhook_events` (`UNIQUE (gateway_provider, gateway_event_id)`), returning `200 OK` immediately and reconciling inside an `outbox_events` worker. |
| **LiveKit Webhooks** | LiveKit SFU Server | Signed `POST /webhooks/livekit` verified via LiveKit API secret JWT + SHA-256 body digest. Resolves `clinic_id` from the deterministic room name prefix (`clinic_{clinic_uuid}_sess_{session_uuid}`) before opening the RLS transaction; updates `video_sessions` (`livekit_room_sid`, `started_at`, `ended_at`, `duration_seconds`, `recording_storage_key`), `session_participants` (`joined_at`, `left_at`), and enqueues AI Scribe transcription on Egress finish. |
| **ZATCA Fatoora (Wave 2) (Fatoora)** | Saudi ZATCA e-Invoicing Gateway | Generates UBL 2.1 XML + ECDSA stamp + Base64 TLV QR (`zatca_qr_tlv_base64`). Submits `SimplifiedTaxInvoice` (reporting ≤24h) and `TaxInvoice` / `CreditNote` / `DebitNote` (real-time clearance) via `outbox_events` with exponential backoff; alerts Billing/Admin if `Rejected`. |
| **Insurance & NPHIES** | Saudi NPHIES (HL7 FHIR R4) / Insurers | Sync eligibility check on `SCR-051` (3s timeout with graceful `Unverified` fallback); async CPT/ICD-10 claim submit, appeal, adjudication, and EOB PDF storage (`SCR-052`). |
| **Pharmacy e-Dispensing** | Wasfaty / Partner Pharmacy APIs | Outbound dispatch after `Prescription` transitions `Draft -> Signed`. Inbound clinic-scoped `POST /webhooks/pharmacy/dispensed/{clinicId}` (HMAC verified) or authenticated `POST /prescriptions/{id}/dispense` transitions `Signed -> Dispensed` with `dispensed_by_pharmacy_ref`. Public `SCR-005` reads exclusively via `verify_prescription_by_qr()`. |
| **External Lab Integration** | HL7/FHIR Partner Labs & Manual Ingestion | Inbound clinic-scoped `POST /webhooks/labs/{provider}/{clinicId}` (HMAC verified) or staff `POST /lab-orders/{id}/results` ingests structured biomarker `lab_results` rows, transitions `SampleCollected -> ResultReceived`, and fires urgent WS/Push alerts when `is_abnormal = true`. |
| **Multi-Channel Comms** | Email (SES/Postmark), SMS (Unifonic/Twilio), Push (APNs/FCM), WhatsApp | Unified `NotificationAdapter` driven by `outbox_events`. Respects `clinics.notification_channels_config` and `users.notification_preferences` (except mandatory `Urgent` Break-Glass, security, and critical-lab alerts). Bilingual `en`/`ar` rendering by `users.preferred_locale`. |
| **AI Ambient Scribe & Lab OCR** | KSA-Compliant ASR/LLM & Document OCR (Zero-Retention BAA) | Strictly opt-in: AI Scribe requires two verified `AIScribe` `ConsentRecord` IDs (`trg_01_ai_transcripts_consent`); transcript encrypted via AEAD; SOAP draft pushed via WS (`ai_scribe.draft_ready`) to `SCR-031` for human doctor review (`Apply` or `Discard`). Lab OCR processes `Clean` `LabReportPDF` files into structured `lab_results` with `ocr_confidence`. |

---

## 3. Runtime & Security Hardening Migration ([`0012_runtime_outbox_and_rls_hardening.sql`](../db/migrations/0012_runtime_outbox_and_rls_hardening.sql))

To keep the **59 core domain tables (`0001`–`0011`) strictly untouched** while resolving all runtime infrastructure additions and runtime security, RLS, and trigger hardening items, [`db/migrations/0012_runtime_outbox_and_rls_hardening.sql`](../db/migrations/0012_runtime_outbox_and_rls_hardening.sql) applies the following objects (live-verified on PostgreSQL 16):

| # | Additive / Hardening Object | Exact DDL / Purpose | Resolves |
| --- | --- | --- | --- |
| **1** | `clinics.break_glass_ttl_minutes` | `ALTER TABLE clinics ADD COLUMN break_glass_ttl_minutes SMALLINT NOT NULL DEFAULT 30 CHECK (break_glass_ttl_minutes BETWEEN 15 AND 60);` | P0 Schema Parity (`AD-12`, `SCR-062`) |
| **2** | `attachment_scan_status` + extended `medical_attachments` | `CREATE TYPE attachment_scan_status`, `DoctorLicense`/`DigitalSignature` enum values, `scan_status`/`scanned_at`, nullable `patient_id`/`uploaded_by_user_id`, `uploaded_by_participant_id`, `video_session_id`, `doctor_id` + ownership/uploader `CHECK`s | P0 Malware Quarantine Gate + `SCR-040` Doctor Credential & `SCR-006` Guest Uploads |
| **3** | Walk-in `patients.registered_clinic_id` + `auth_claim_walkin_patient()` | Relaxed `chk_patients_user_or_guardian`, updated `app_clinic_has_patient_relationship()`, and atomic OTP-verified walk-in chart claim helper | P0 Walk-In `SCR-048` + Future Self-Signup Claim (`SCR-002`) |
| **4** | `auth_resolve_refresh_session()`, `auth_resolve_login_context()`, `resolve_guest_invite()`, `break_glass_lookup_patient()` | Narrow `SECURITY DEFINER` resolvers (`SET search_path = pg_catalog, public`) granted to `app_runtime` | P0 Pre-Auth Login (`staff_members`/`patients`), `/auth/refresh`, `SCR-006` Guest, & `SCR-037` Break-Glass Lookup under RLS |
| **5** | `app_worker` role + hardened RLS overhaul | Dedicated `app_worker` (`NOBYPASSRLS` + `app_is_worker_role()` via `pg_has_role()`), strict `Patient` isolation even when `X-Clinic-Id` is set, Guest `app.current_video_session_id` isolation, tenant-scoped `data_privacy_requests`, and internal auth guard in `patient_anonymize_pii()` | P0-1 Patient RLS Isolation/Write Deadlock, P0-2 Worker Sweepers, P1-1 Admin Privacy Leak |
| **6** | Trigger & Index Fixes | Fixed Draft `ON DELETE CASCADE` crashes on `prescription_items`/`invoice_items`, one-time async `prescriptions.pdf_storage_key` write, nullable `ai_transcripts.transcript_encrypted` while `Transcribing`, voided-invoice re-issuance index, `UPDATE OF doctor_id` eligibility guard, `FOR UPDATE` follow-up limit serialization | P0-3 & P1-3/4 Constraint & Concurrency Reliability |
| **7** | `outbox_events` table + `notify_outbox_event()` trigger + RLS | Transactional outbox (`FOR UPDATE SKIP LOCKED` + `AFTER INSERT` `pg_notify('outbox_events_channel', NEW.topic)`); API `INSERT`-only, `app_worker` manages processing | `AD-10` Direct PG Outbox (`LISTEN/NOTIFY` + 15–30s fallback poll) |

---

## 4. Axum Request Pipeline, RLS Transaction Contract & Concurrency Guards

Every HTTP request to `/api/v1/*` traverses a deterministic Tower/Axum middleware stack:

```text
[1] RequestId (UUIDv7) + OpenTelemetry Span + PHI-Redacted Structured Logger
     ↓
[2] Security Headers (HSTS, X-Content-Type-Options, Frame-Options) + CORS + Body Limit
     ↓
[3] Redis GCRA Rate Limiter (per-IP for Public/Auth, per-User/Clinic for Authenticated, strict cap on Break-Glass lookup)
     ↓
[4] Header Parsing & Context Extraction:
      - Accept-Language: en | ar
      - X-Clinic-Id: UUID (active clinic workspace)
      - X-Patient-Profile-Id: UUID (dependent switching for Patients; defaults to self)
      - X-Break-Glass-Id: UUID (Read-Only EHR override on SCR-037B)
      - Idempotency-Key: string (mandatory on checkout, payment, refund, credit note, claim, payout)
      - If-Match: ETag weak/strong version tag on concurrent mutable clinical/ops resources
     ↓
[5] Authentication Extractor:
      - Public routes (SCR-005 QR, Auth login/signup/reset, Public discovery): bypass JWT
      - Pre-auth / Public RLS resolvers (/auth/refresh, SCR-006 invite): invoke SECURITY DEFINER resolver first
      - Webhook routes (/webhooks/payments/{provider}/{clinicId}, /webhooks/livekit, /webhooks/pharmacy/..., /webhooks/labs/...): verify provider HMAC/JWT signature
      - Guest routes (SCR-006 live session): verify Guest Invite JWT bound strictly to path video_session_id
      - Standard routes: verify EdDSA/RS256 Access JWT (15-min TTL) + Redis JTI revocation + MFA claim
     ↓
[6] Mandatory Consent Gate (SCR-004):
      - Verify latest active mandatory ConsentTemplate versions (Telemedicine, PrivacyPolicy) -> else HTTP 428
     ↓
[7] RBAC Guard (Static Role × Route Action; enforces PlatformAdmin vs Clinic Admin separation)
     ↓
[8] ReBAC & Break-Glass Policy Evaluator (for PHI / Patient-Scoped Resources):
      - Patient: self OR depth-1 guardian (app_can_access_patient_as_self_or_guardian)
      - Doctor / Nurse: active/historical care relationship with target patient in current clinic
        (enforced in Axum — PG RLS enforces clinic multi-tenancy; Axum ReBAC enforces doctor-to-patient isolation!)
        OR active unexpired break_glass_events row (strictly GET/Read-Only EHR endpoints ONLY)
      - On denial: write AuditLog (ReBACDenied403, Warning, Denied) -> return 403 ReBACForbidden
        (break_glass_eligible: true ONLY for Doctor/Nurse on patient chart endpoints)
     ↓
[9] PostgreSQL Transaction Guard (PgBouncer Transaction-Pool Safe):
      BEGIN;
      -- Connection pool logs in as role inheriting app_runtime (NOBYPASSRLS)
      SELECT set_config('app.current_clinic_id',      $1, true);
      SELECT set_config('app.current_user_id',        $2, true);
      SELECT set_config('app.current_role',           $3, true);
      SELECT set_config('app.current_patient_id',     $4, true);
      SELECT set_config('app.break_glass_patient_id', $5, true);
      SELECT set_config('app.is_platform_admin',      $6, true); -- TRUE only for verified PlatformAdmin JWT claim
     ↓
[10] Domain Handler (with ETag/If-Match check where applicable) + Synchronous PHI AuditLog + outbox_events Insert
     ↓
[11] COMMIT (triggers pg_notify('outbox_events_channel', topic) & auto-clears all SET LOCAL GUCs)
```

### 4.1 Critical Concurrency & Payment Hold-Expiry Race Guard (P2.2 & P2.3)
- **Payment Hold-Expiry Race Condition (`POST /invoices/{invoiceId}/payments` & `POST /webhooks/payments/{provider}/{clinicId}`):**
  1. Inside the PostgreSQL transaction, the payment handler executes `SELECT ... FROM appointments WHERE id = $1 FOR UPDATE` and `SELECT ... FROM invoices WHERE id = $2 FOR UPDATE` (consistent lock ordering: `appointments` → `invoices` to prevent deadlocks with the 1-minute hold sweeper).
  2. **Direct Capture Attempt:** If `appointments.status <> 'PendingPayment'` or `appointments.payment_hold_expires_at < now()` or `invoices.status = 'Voided'`, the transaction aborts cleanly and returns **`422 STATE_MACHINE_VIOLATION`** (`code: "HOLD_EXPIRED"`), prompting the patient to re-select a slot on `SCR-012`.
  3. **Delayed 3DS / Async Gateway Webhook:** If a gateway webhook confirms funds were captured *after* the 1-minute hold sweeper already cancelled the appointment and voided the invoice, the webhook worker records the payment, immediately enqueues an **automatic idempotent gateway refund** (`outbox_events` topic `billing.payment.auto_refund_expired_hold`), logs `RefundIssued`, and sends a bilingual `InvoiceReceipt` / `BookingConfirmation` notification explaining the slot hold expired and funds are being refunded automatically.
- **Optimistic Concurrency (`ETag` / `If-Match` → `412 Precondition Failed`):**
  - `GET` responses on concurrent mutable clinical & operational resources (`patients`, `triage_intakes`, `allergies`, unsigned `clinical_notes` drafts, `rooms`, `waitlist_entries`) return an `ETag` header computed from `W/"<updated_at_epoch_ms>"`.
  - `PATCH` mutations accept `If-Match`; if the current row's `updated_at` no longer matches, Axum rejects with **`412 PreconditionFailed`** (`CONCURRENT_MODIFICATION`), preventing silent lost updates between Patient & Nurse (`SCR-015`/`042`) or two Receptionists (`SCR-046`/`047`).

### 4.2 Authentication, Session Rotation & MFA (`NFR-1.1`)
- **Passwords:** Argon2id (`m=65536 KiB, t=3, p=4`), never logged or serialized.
- **Access Tokens:** Short-lived **EdDSA (Ed25519)** or **RS256** JWTs (`15 min` TTL) carrying `sub`, `sid`, `role`, `clinic_ids`, `is_platform_admin`, `patient_id`, `mfa`, `jti`, `iat`, `exp`. WebSocket clients refresh mid-call via `auth.refresh` without dropping active sessions.
- **Rotating Refresh Tokens:** 256-bit random tokens hashed (SHA-256) in `user_sessions.refresh_token_hash` (`30 day` sliding expiry). Resolved under `app_runtime` via `auth_resolve_refresh_session(hash)` (`SECURITY DEFINER`). Reuse of a rotated token revokes the entire session family and emits a `SecurityAlert` + `AuditLog` (`AuthFailed`, `High`).
- **Brute-Force Lockout (`SCR-001`):** 5 consecutive failed logins set `locked_until = now() + 15 min` (`423 AccountLocked`).
- **OTP & MFA (`SCR-002`, `SCR-003`, `SCR-008`):** 6-digit OTPs hashed in `auth_verification_tokens` (`VerificationPurpose` enum, `max_attempts = 5`, `10 min` TTL, `60s` resend cooldown); TOTP secrets & backup codes encrypted via Cloud KMS AEAD.

---

## 5. Complete RBAC + ReBAC Permission Matrix & Break-Glass Policy

### 5.1 Role-Based & Relationship-Based Access Matrix (`PlatformAdmin` vs. Clinic `Admin` Separated)

**Legend:** `C/R/U/D` = Create/Read/Update/Delete · `Self+Dep` = Primary Patient + depth-1 dependents · `CareRel` = Doctor/Nurse care relationship in active clinic · `BG-RO` = Time-boxed Break-Glass Read-Only (`SCR-037B`, Doctor/Nurse only) · `Clinic` = Scoped strictly to `app.current_clinic_id` · `—` = Denied (`403 Forbidden` + `ReBACDenied403` audit).

| Domain Resource (Backing Table) | `Public` | `Guest` (`SCR-006`) | `Patient` | `Doctor` | `Nurse` | `Receptionist` | `BillingSpecialist` | `Admin` (Clinic) | `PlatformAdmin` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **Auth / Sessions / Privacy** (`users`, `user_sessions`, `data_privacy_requests`) | Auth + `auth_resolve_refresh_session` | — | R/U Self, C Privacy Req | R/U Self | R/U Self | R/U Self | R/U Self | R/U Clinic Users, R/Process Clinic Erasure | Full Platform Governance |
| **Clinics Tenant Provisioning** (`clinics`) | R Active Public Branding | — | R Active Public Branding | R Own Clinics | R Own Clinics | R Own Clinics | R Own Clinics | R/U Own Clinic Settings Only (`SCR-062`) | **C/R/U All Clinics (`SCR-056`)** |
| **Branch / Dept / Room** (`branches`, `departments`, `rooms`) | R Active Catalog | — | R Active Catalog | R Clinic | R Clinic | R Clinic, U Room Status (`SCR-046`) | R Clinic | C/R/U/D Own Clinic (`SCR-056`) | Full Platform |
| **Patient Profile & Dependents** (`patients`) | — | — | C/R/U Self+Dep | R (CareRel \| BG-RO) | R/U Baseline (CareRel), R (BG-RO) | C Walk-In (`registered_clinic_id`), R/U Clinic Patients | R Billing Demographics (Clinic) | R/U Clinic Patients | Audit / Erasure Support |
| **Consent Templates & Records** (`consent_templates`, `consent_records`) | R Active Global | R Guest Privacy | R Templates, C/R/Revoke Self+Dep | C Own Rec/Scribe Consent, R (CareRel) | R (CareRel) | C Walk-In Consent (`SCR-048`) | — | C/R/U Clinic Templates, R Clinic Records | C/R/U Global Templates |
| **Doctor Profiles & Credentials** (`doctors`, `clinic_doctors`, `department_doctors`) | R Approved Discovery | — | R Approved Discovery | R/U Own Profile & Docs (`SCR-040`) | R Clinic | R Clinic | R Compensation Model (Clinic) | R/Verify/Reject Own Clinic Doctors (`SCR-057`), C/R/D `clinic_doctors` | Cross-Clinic Governance |
| **Staff & Roles** (`staff_members`) | — | — | — | R Clinic Colleagues (limited) | R Self | R Self | R Self | C/R/U Own Clinic (`SCR-058`) | Full Platform |
| **Schedules & Overrides** (`schedule_templates`, `schedule_overrides`) | R Free Slots | — | R Free Slots | C/R/U/D Own (`SCR-029`) | R Clinic | R Clinic (`SCR-044`) | — | C/R/U/D Own Clinic | — |
| **Appointments & Room Board** (`appointments`) | — | — | C/R/Cancel/Resched Self+Dep | R/Admit/Complete/Abort/NoShow Own | R/CheckIn Clinic | C/R/Resched/CheckIn/RoomCheckOut/NoShow (`SCR-044`–`046`) | R Clinic | R/Cancel Own Clinic | — |
| **Waitlist & Waiting Room** (`waitlist_entries`, `waiting_room_entries`) | — | — | C/R/Cancel Waitlist, R/Leave WR Self+Dep | R Own Queue / Admit / NoShow (`SCR-030`) | R/U Triage Board & Mark Ready (`SCR-041`) | C/R/U/Offer/Assign Waitlist (`SCR-047`), R WR | — | R Own Clinic | — |
| **Video Sessions & Multi-Party** (`video_sessions`, `session_participants`) | `resolve_guest_invite` (`SCR-006`) + LiveKit Webhook | Join/Reconnect/Mode Scoped `video_session_id` | Join/Mode/Consent Self+Dep (`SCR-017`) | Start/Join/Invite/Record/End/Abort (`SCR-031`) | — | — | — | R Metadata Only (no media) | — |
| **In-Call & Follow-Up Chat** (`chat_messages`, `follow_up_messages`) | — | C/R Scoped In-Call Chat | C/R Self+Dep (time/msg capped) | C/R Own Sessions/Encounters | — | — | — | — (PHI strict) | — |
| **Async E-Visits** (`async_consultations`) | — | — | C/R/Cancel Self+Dep (`SCR-018`) | R/Respond/Complete Own (`SCR-035`) | R Clinic | — | — | R Metadata (KPIs) | — |
| **Encounters & Triage** (`encounters`, `triage_intakes`) | — | — | C/R Triage Self+Dep, R Encounters | C/R/Finalize Own, R (CareRel \| BG-RO) | R/U Triage & Vitals (`SCR-042`), R (BG-RO) | — | R Coding Summary | R Metadata Only | — |
| **Clinical Notes & Amendments** (`clinical_notes`, `note_amendments`) | — | — | R Signed Notes & Amendments Self+Dep | C/U Draft, Sign, Append Amendment (`SCR-032`), R (CareRel \| BG-RO) | R (CareRel \| BG-RO) | — | R ICD-10 Summary | — (PHI strict) | — |
| **Diagnoses, Allergies, Attachments** (`diagnoses`, `allergies`, `medical_attachments`) | — | Presign Upload Scoped In-Call File | C/R/U Allergies & Uploads; R Diagnoses | C/R/U (CareRel), R (BG-RO) | C/R/U Allergies (CareRel), R (BG-RO) | — | R ICD-10 Only | — | — |
| **Referrals & Care Plans** (`referrals`, `care_plans`, `care_plan_tasks`) | — | — | R Self+Dep, U Own Reminder (`SCR-021`) | C/R/U (CareRel), R (BG-RO) | R/U Assigned Tasks (`SCR-043`), R (CareRel \| BG-RO) | R Internal Referrals | — | R Metadata | — |
| **Formulary & Clinical Templates** (`formulary_drugs`, `clinical_note_templates`, `triage_questionnaires`) | — | — | R Active Triage Forms | R Active Catalog | R Active Catalog | — | — | C/R/U/D Own Clinic (`SCR-059`) | C/R/U/D Global Catalog |
| **Prescriptions & eRx QR** (`prescriptions`, `prescription_items`) | R Minimal QR Verify (`SCR-005`) + Pharmacy Webhook | — | R Signed/PDF/QR, Select Pharmacy Self+Dep | C/U Draft, Sign, Revoke/Reissue (`SCR-033`), R (CareRel \| BG-RO) | R (CareRel \| BG-RO) | — | — | R Metadata | — |
| **Lab Orders & Results** (`lab_orders`, `lab_results`) | Lab Webhook | — | R Self+Dep, Upload External PDF (`SCR-023`) | C/Cancel/Review (`SCR-034`), R (CareRel \| BG-RO) | R/SampleCollected/Results (CareRel), R (BG-RO) | — | R CPT/Lab Fee Link | R Metadata | — |
| **Pricing, Plans, Promos** (`service_pricings`, `subscription_plans`, `promo_codes`) | R Active Fees/Plans | — | R Active, Enroll Plan (`SCR-025`) | R Own Fees | — | R Active Fees (`SCR-045`) | C/R/U/D Clinic (`SCR-054`) | C/R/U/D Own Clinic | — |
| **Invoices, Payments, Refunds, ZATCA** (`invoices`, `invoice_items`, `payments`, `saved_payment_methods`, `payment_webhook_events`) | Clinic-Scoped Payment Webhook | — | R/Pay Self+Dep, C/R/D Saved Cards (`SCR-024`, `025`) | — | — | C Checkout Link (`SCR-045`) | C/R/Issue/Refund/Void/CreditNote/VAT (`SCR-049`, `050`, `053`) | R Clinic Financial Reports | — |
| **Insurance Policies & Claims** (`insurance_policies`, `insurance_claims`) | — | — | C/R/U Self+Dep Policies, R EOB (`SCR-025`) | — | — | R Eligibility Summary | R/Verify Policy, C/Submit/Appeal/Rebill (`SCR-051`, `052`) | R Clinic Claims Summary | — |
| **Doctor Payouts (Hybrid `1:0..N`)** (`doctor_payouts`) | — | — | — | R Own Activity & Payouts (`SCR-039`; empty if `Salaried`) | — | — | C/R/Approve/Transfer (`SCR-053`; rejects `Salaried`) | R Own Clinic Payouts | — |
| **Notifications & Reviews** (`notifications`, `reviews`) | R Published Reviews | — | R/MarkRead Self, C Review (`SCR-019`) | R/MarkRead Self, R Own Reviews | R/MarkRead Self | R/MarkRead Self | R/MarkRead Self | R/MarkRead Self, R Clinic Notifications | — |
| **AI Transcripts** (`ai_transcripts`) | — | — | — (Consent via `consent_records`) | Start/R/Apply/Discard Own Session (`SCR-031`) | — | — | — | — (PHI strict) | — |
| **Audit Logs & Break-Glass** (`audit_logs`, `break_glass_events`) | — | — | — (Own export via `SCR-008`) | Lookup, C Break-Glass + Early Revoke Own (`SCR-007`/`037B`) | Lookup, C Break-Glass + Early Revoke Own (`SCR-007`/`037B`) | — | — | R Clinic Audit (`SCR-060`), R/Review Clinic Break-Glass (`SCR-061`) | R Global/Null-Clinic Audit Logs |

### 5.2 Break-Glass Emergency Discovery & Override Protocol (`AD-12`, `SCR-037` → `SCR-007` → `SCR-037B` → `SCR-061`)
1. **Emergency Patient Discovery (`POST /api/v1/compliance/break-glass/lookup`):** Clinicians (`Doctor`/`Nurse` only, strictly rate-limited `10/min` & audit-logged) supply exact `mrn` or `national_id` (hashed via HMAC blind index). The `SECURITY DEFINER` function `break_glass_lookup_patient()` returns minimal `{ patient_id, mrn, patient_initials, has_care_relationship }` without exposing clinical PHI.
2. **ReBAC Denial (`403`):** If `has_care_relationship == false` (or clinician directly requests `GET /patients/{id}/chart`), Axum writes `ReBACDenied403` (`Warning`) and returns `403 ReBACForbidden` with `break_glass_eligible: true` (always `false` for non-clinicians).
3. **Activation (`POST /api/v1/compliance/break-glass`):** Validates `Doctor`/`Nurse` role and `length(trim(clinical_justification)) >= 15`. Computes `expires_at = now() + clinics.break_glass_ttl_minutes` (default `30m`, configurable `15–60m`). In one ACID transaction: inserts Critical `audit_logs` (`BreakGlassOverride`) + `1:1` `break_glass_events` (verified by `trg_01_break_glass_invariants`) + `outbox_events` (`compliance.break_glass.triggered` → `LISTEN/NOTIFY` instant wake-up → WS `clinic.{clinicId}.compliance_alerts` + Push/Email/SMS to Clinic Admins).
4. **Read-Only EHR Access (`SCR-037B`) & Write Guard:** Clinician passes `X-Break-Glass-Id` on GET-only EHR endpoints; Axum verifies active/unexpired/unrevoked, sets `SET LOCAL app.break_glass_patient_id`, logs `PHIRead`, and emits `X-Break-Glass-Expires-At`. Any mutation (`POST`/`PUT`/`PATCH`/`DELETE`) returns `403 BREAK_GLASS_READ_ONLY`.
5. **Early Revoke & Mandatory Admin Review (`SCR-061`):** Clinician may end early via `POST /compliance/break-glass/{id}/revoke`. Clinic `Admin` inspects justification + `1:1` Critical `AuditLog` + session `PHIRead` events on `SCR-061` and seals review (`ReviewedApproved` | `FlaggedViolation`).

---

## 6. Background Workers (`clinic-worker`) & Observability

### 6.1 Direct PostgreSQL Outbox Worker & Scheduled Sweepers (`AD-10`)
`clinic-worker` listens on `LISTEN outbox_events_channel` (instant wake-up on commit) plus a **15–30s fallback polling loop**, claiming batches atomically via:
```sql
SELECT * FROM outbox_events
WHERE status IN ('Pending', 'Retry') AND next_attempt_at <= now()
ORDER BY created_at ASC
FOR UPDATE SKIP LOCKED
LIMIT 50;
```

| Worker / Job | Trigger / Cadence | Backing Index / Table | Idempotency & Failure Strategy |
| --- | --- | --- | --- |
| **Transactional Outbox Consumer** | `LISTEN outbox_events_channel` (instant) + `20s` fallback poll | `outbox_events` (`FOR UPDATE SKIP LOCKED`) | Topic router dispatches OTPs, Break-Glass alerts, ZATCA, webhooks, waitlist offers, notifications, AV scan, AI Scribe & Lab OCR. Exponential backoff up to `max_attempts = 10` -> `DeadLetter` + SRE alert. |
| **Payment Hold Expiry Sweeper** | Every `1 min` | `idx_appointments_pending_payment_timeout` | Locks `appointments` → `invoices` `FOR UPDATE`, transitions expired `PendingPayment -> Cancelled`, voids unpaid `Draft`/`Issued` invoices, enqueues `scheduling.slot.released` for Waitlist worker. |
| **Doctor License Expiry Sweeper** | Daily `00:05 UTC` (+ 30d/7d warnings) | `idx_doctors_license_expiry` | Transitions `Approved -> Expired`, notifies Doctor (`SCR-040`) & Admin (`SCR-057`), logs `LicenseSuspended` (bookings already hard-blocked at midnight by `trg_01_appointments_doctor_eligibility`). |
| **Waitlist Auto-Backfill & Expiry** | Outbox `scheduling.slot.released` + every `1 min` | `idx_waitlist_active_match` | Selects highest-priority `Active` `WaitlistEntry`, sets `Notified` (`offer_expires_at = +30m`), dispatches deep link; rolls over to next patient on expiry. |
| **Reminder & Adherence Dispatcher** | Every `1 min` | `appointments`, `care_plan_tasks`, `notifications` | Enqueues `Reminder24h`, `Reminder15m`, and `MedicationReminder` deduplicated by `(reference_entity_id, category)`. |
| **ZATCA Fatoora (Wave 2) Clearance Worker** | Outbox `billing.invoice.issued` / `credit_note.issued` | `idx_invoices_zatca_pending` | Builds UBL 2.1 XML + ECDSA stamp + TLV QR, submits to Fatoora; retries (`10s -> 1m -> 5m -> 30m -> 2h`); alerts Billing/Admin if `Rejected`. |
| **Payment Webhook & Auto-Refund** | Outbox from `POST /webhooks/payments/{provider}/{clinicId}` | `payment_webhook_events` | Reconciles captures/refunds atomically under `FOR UPDATE` locks; auto-refunds late 3DS captures on expired holds; marks duplicates `DuplicateIgnored`. |
| **Attachment ClamAV & Lab OCR** | Outbox from `POST /attachments/{id}/confirm-upload` | `medical_attachments` (`scan_status = 'PendingScan'`) | Validates magic-byte MIME + SHA-256, runs ClamAV, updates `scan_status` (`Clean` -> move to `clinical/`; `Infected` -> delete from `quarantine/` & alert); runs OCR on `Clean` `LabReportPDF` -> writes `lab_results` + abnormal alerts. |
| **AI Ambient Scribe Worker** | LiveKit `egress_ended` webhook -> Outbox | `ai_transcripts` (`status = 'Transcribing'`) | Verifies 2 active `AIScribe` consents, transcribes EN/AR audio, encrypts transcript (AEAD), saves `draft_soap_json`, sets `DraftReady`, pushes WS `ai_scribe.draft_ready` to `SCR-031`. |
| **Audit Partition Maintainer** | Monthly (1st `01:00 UTC`) + hourly monitor | `ensure_audit_log_partition()`, `audit_logs_default` | Pre-creates partitions 3 months ahead; pages SRE/Admin if `audit_logs_default` row count > 0. |

### 6.2 Observability & PHI-Zero Logging (`NFR-4.2`)
- **Strict Structured Log Allowlist:** Logs contain only opaque metadata (`request_id`, `trace_id`, `clinic_id`, `user_id`, `role`, `http_method`, `route_template`, `status_code`, `latency_ms`, `error_code`). Bodies, query strings with PII, JWTs, `Authorization` headers, and SQL bind values are never logged.
- **OpenTelemetry + Prometheus:** W3C `traceparent` across `clinic-api` → PostgreSQL → Redis → `clinic-worker` → External adapters; `/metrics` (internal port) tracks HTTP latency, PgBouncer pool saturation, GiST `409` rate, `outbox_events` lag/DLQ count, ZATCA failures, Break-Glass count, and `audit_logs_default` gauge.
- **Health Probes:** `GET /health/live` (process liveness) & `GET /health/ready` (PgBouncer/PG, Redis, Cloud KMS DEK health).

---

## 7. Standardized Error Contract (RFC 7807) & PostgreSQL Mapping

All error responses return `Content-Type: application/problem+json` localized (`en`/`ar` per `Accept-Language`):

| HTTP Status | Canonical `code` | Trigger / PostgreSQL SQLSTATE | Actionable Client Recovery Payload |
| --- | --- | --- | --- |
| `400` | `VALIDATION_ERROR` | Input validation failure | `field_errors: [{ field, code, message }]` |
| `401` | `UNAUTHORIZED` | Missing/expired/revoked JWT or invalid credentials | `reason: "TOKEN_EXPIRED" \| "MFA_REQUIRED" \| "SESSION_REVOKED"` |
| `403` | `REBAC_FORBIDDEN` | RBAC or ReBAC care-relationship denial | `break_glass_eligible: bool`, `target_patient_id` (clinicians only) |
| `403` | `BREAK_GLASS_READ_ONLY` | Clinician attempted write mutation under Break-Glass | `active_break_glass_id`, `expires_at` |
| `404` | `RESOURCE_NOT_FOUND` | Missing resource or RLS-filtered ID | Standard RFC 7807 `request_id` |
| `409` | `SLOT_CONFLICT` | PostgreSQL **`23P01`** (`excl_appointments_doctor_no_overlap` / `room_no_overlap`) | `conflict_type`, `suggested_slots[]`, `waitlist_eligible: true` |
| `409` | `IDEMPOTENCY_CONFLICT` | Reused `Idempotency-Key` with mismatched payload or concurrent lock (`23505`) | `idempotency_key`, `existing_resource_id` |
| `409` | `DUPLICATE_ACCOUNT` | Partial unique email/phone conflict (`23505`) | Safe redirect hint to `SCR-001` / `SCR-003` (zero PHI) |
| `412` | `CONCURRENT_MODIFICATION` | `If-Match` ETag mismatch on concurrent clinical/ops update | `current_etag`, prompt client refresh/merge |
| `422` | `STATE_MACHINE_VIOLATION` | DB trigger `23514` (`check_violation`) or `HOLD_EXPIRED` | `entity_type`, `current_status`, `attempted_action`, `rule_ref` |
| `423` | `ACCOUNT_LOCKED` | Brute-force login/OTP threshold reached | `locked_until`, `retry_after_seconds` |
| `428` | `CONSENT_UPDATE_REQUIRED` | Mandatory `ConsentTemplate` version not signed (`SCR-004`) | `pending_templates[]` |
| `429` | `RATE_LIMITED` | Redis GCRA quota exceeded | `Retry-After` header + `retry_after_seconds` |

---

## 8. Complete 63-Screen, 43-Modal & 59-Table Traceability Matrix

### 8.1 All 63 Canonical Screens (`SCR-001`–`SCR-062` + `SCR-037B`)

| Screen ID | Screen Name | REST Endpoints (`api/openapi.yaml` v1.1) | WebSocket Channels (`api/asyncapi.yaml` v1.1) |
| --- | --- | --- | --- |
| `SCR-001` | Sign In & SSO | `POST /auth/login`, `POST /auth/sso/exchange`, `POST /auth/mfa/verify`, `POST /auth/refresh` | — |
| `SCR-002` | Sign Up, OTP & Optional MFA | `POST /auth/register`, `POST /auth/otp/verify`, `POST /auth/otp/resend`, `POST /auth/mfa/setup`, `POST /auth/mfa/confirm` | — |
| `SCR-003` | Password Reset | `POST /auth/password-reset/request`, `POST /auth/password-reset/confirm` | — |
| `SCR-004` | Digital Consent Gate | `GET /consents/pending`, `POST /consents/records` | — |
| `SCR-005` | Public eRx QR Verification | `GET /public/prescriptions/verify/{qrHash}` | — |
| `SCR-006` | Guest / Multi-Party Join | `GET /public/guest-invites/{token}`, `POST /public/guest-invites/{token}/join`, `POST /video-sessions/{id}/token`, `POST /video-sessions/{id}/mode`, `GET/POST /video-sessions/{id}/chat`, `POST /attachments/presign-upload` | `video_session.{sessionId}` |
| `SCR-007` | 403 Forbidden & Break-Glass | `POST /compliance/break-glass/lookup`, `POST /compliance/break-glass` | — |
| `SCR-008` | Account Settings, MFA & Privacy | `GET/PATCH /users/me`, `POST /auth/mfa/setup`, `DELETE /auth/mfa`, `GET /users/me/sessions`, `DELETE /users/me/sessions/{sessionId}`, `GET /consents/records`, `POST /consents/records/{id}/revoke`, `POST/GET /privacy/requests`, `GET /privacy/requests/{id}/download-url`, `POST /auth/logout` | — |
| `SCR-009` | Global Notification Center | `GET /notifications`, `POST /notifications/{id}/read`, `POST /notifications/read-all` | `user.{userId}.notifications` |
| `SCR-010` | Patient Dashboard | `GET /patients/me/dashboard`, `GET /appointments`, `GET /invoices` | `user.{userId}.notifications` |
| `SCR-011` | Doctor Discovery & Search | `GET /discovery/doctors`, `GET /discovery/branches`, `GET /discovery/departments` | — |
| `SCR-012` | Doctor Profile & Slot Picker | `GET /discovery/doctors/{doctorId}`, `GET /discovery/doctors/{doctorId}/slots`, `GET /discovery/doctors/{doctorId}/reviews`, `POST /waitlist` | — |
| `SCR-013` | Booking Checkout & Payment | `POST /appointments/checkout`, `POST /promo-codes/validate`, `POST /invoices/{invoiceId}/payments`, `GET /saved-payment-methods`, `GET /patients/{patientId}/subscriptions` | — |
| `SCR-014` | My Appointments & Policies | `GET /appointments`, `GET /appointments/{id}`, `POST /appointments/{id}/reschedule`, `POST /appointments/{id}/cancel` | `user.{userId}.notifications` |
| `SCR-015` | Pre-Visit Triage & Device Check | `GET /triage/questionnaires`, `POST /appointments/{id}/triage`, `POST /appointments/{id}/check-in`, `POST /attachments/presign-upload`, `POST /attachments/{id}/confirm-upload` | — |
| `SCR-016` | Virtual Waiting Room | `GET /appointments/{id}/waiting-room`, `POST /appointments/{id}/waiting-room/leave` | `waiting_room.{appointmentId}` |
| `SCR-017` | Live Video Room — Patient | `POST /video-sessions/{id}/token`, `POST /video-sessions/{id}/recording-consent`, `POST /video-sessions/{id}/mode`, `GET/POST /video-sessions/{id}/chat`, `POST /attachments/presign-upload`, `POST /attachments/{id}/confirm-upload` | `video_session.{sessionId}` |
| `SCR-018` | Async E-Visit Submission | `GET/POST /async-consultations`, `GET /async-consultations/{id}`, `POST /async-consultations/{id}/cancel`, `POST /attachments/presign-upload`, `POST /attachments/{id}/confirm-upload` | `user.{userId}.notifications` |
| `SCR-019` | Post-Visit Follow-Up & Review | `GET/POST /encounters/{id}/follow-up-messages`, `POST /encounters/{id}/review` | `follow_up.{encounterId}` |
| `SCR-020` | Longitudinal EHR Timeline | `GET /patients/{patientId}/timeline`, `GET /encounters/{id}`, `GET /attachments/{id}`, `GET /attachments/{id}/download-url` | — |
| `SCR-021` | CarePlan, Reminders & Handouts | `GET /patients/{patientId}/care-plans`, `PATCH /care-plan-tasks/{taskId}` | — |
| `SCR-022` | E-Prescriptions & PDF/QR | `GET /patients/{patientId}/prescriptions`, `GET /prescriptions/{id}/pdf-url`, `PATCH /prescriptions/{id}/pharmacy` | — |
| `SCR-023` | Lab Orders, Results & Upload | `GET /patients/{patientId}/lab-orders`, `GET /lab-orders/{id}/results`, `POST /attachments/presign-upload`, `POST /attachments/{id}/confirm-upload`, `POST /patients/{patientId}/external-lab-uploads` | `user.{userId}.notifications` |
| `SCR-024` | Billing, Invoices & VAT Receipts | `GET /invoices`, `GET /invoices/{id}`, `GET /invoices/{id}/pdf-url`, `POST /invoices/{id}/payments`, `GET /insurance-claims/{id}/eob-url` | — |
| `SCR-025` | Insurance, Cards & Subscriptions | `GET/POST /patients/{patientId}/insurance-policies`, `PATCH /patients/{patientId}/insurance-policies/{policyId}`, `GET/POST /saved-payment-methods`, `DELETE /saved-payment-methods/{id}`, `GET /discovery/subscription-plans`, `GET/POST /patients/{patientId}/subscriptions`, `POST /patient-subscriptions/{id}/cancel` | — |
| `SCR-026` | Health Profile & Baseline | `GET/PATCH /patients/{patientId}`, `GET/POST /patients/{patientId}/allergies`, `PATCH/DELETE /patients/{patientId}/allergies/{allergyId}` | — |
| `SCR-027` | Family & Dependent Profiles | `GET/POST /patients/me/dependents`, `PATCH /patients/{patientId}`, `POST /consents/records` | — |
| `SCR-028` | Doctor Dashboard & Queue | `GET /doctors/me/dashboard`, `GET /appointments`, `GET /waiting-room`, `GET /lab-orders?abnormal_only=true` | `doctor.{doctorId}.queue`, `user.{userId}.notifications` |
| `SCR-029` | Schedule Templates & Overrides | `GET/POST /doctors/{doctorId}/schedule-templates`, `PATCH/DELETE /doctors/{doctorId}/schedule-templates/{id}`, `GET/POST /doctors/me/schedule-overrides`, `DELETE /doctors/me/schedule-overrides/{id}` | — |
| `SCR-030` | Waiting Room & Admit Drawer | `GET /waiting-room`, `GET /appointments/{id}/triage`, `POST /appointments/{id}/admit`, `POST /appointments/{id}/no-show` | `doctor.{doctorId}.queue`, `waiting_room.{appointmentId}` |
| `SCR-031` | Live Consultation Split-Workspace | `POST /video-sessions/{id}/token`, `POST /video-sessions/{id}/participants/invite`, `POST /video-sessions/{id}/recording-consent`, `POST /video-sessions/{id}/ai-scribe/start`, `GET /video-sessions/{id}/ai-transcript`, `POST /video-sessions/{id}/ai-transcript/discard`, `POST /video-sessions/{id}/end`, `POST /video-sessions/{id}/abort`, `GET/POST /video-sessions/{id}/chat`, `GET /patients/{id}/chart`, `POST /encounters/{id}/clinical-notes`, `PATCH /clinical-notes/{id}`, `POST /encounters/{id}/diagnoses`, `POST /encounters/{id}/finalize` | `video_session.{sessionId}` |
| `SCR-032` | ClinicalNote Sign-Off & Amend | `POST /clinical-notes/{id}/sign`, `GET/POST /clinical-notes/{id}/amendments` | — |
| `SCR-033` | E-Prescription Authoring & CDS | `GET /formulary/drugs`, `POST /prescriptions/cds-check`, `POST /encounters/{id}/prescriptions`, `POST /prescriptions/{id}/items`, `POST /prescriptions/{id}/sign`, `POST /prescriptions/{id}/revoke`, `POST /prescriptions/{id}/dispense` | — |
| `SCR-034` | LabOrder & LabResult Review | `GET/POST /encounters/{id}/lab-orders`, `POST /lab-orders/{id}/cancel`, `POST /lab-orders/{id}/sample-collected`, `GET/POST /lab-orders/{id}/results`, `POST /lab-orders/{id}/review` | `user.{userId}.notifications` |
| `SCR-035` | Async E-Visit Review Queue | `GET /async-consultations?assigned_to=me`, `GET /async-consultations/{id}`, `POST /async-consultations/{id}/respond` | `user.{userId}.notifications` |
| `SCR-036` | CarePlan & Referral Drawer | `POST/PATCH /encounters/{id}/care-plan`, `POST /encounters/{id}/referrals`, `POST /appointments/follow-up` | — |
| `SCR-037` | Patient Directory (ReBAC) | `GET /doctors/me/patients`, `POST /compliance/break-glass/lookup`, `GET /patients/{patientId}/chart` | — |
| `SCR-037B` | Patient Longitudinal Chart | `GET /patients/{patientId}/chart`, `POST /compliance/break-glass/{id}/revoke` | — |
| `SCR-038` | Post-Visit Follow-Up Inbox | `GET /doctors/me/follow-up-threads`, `GET/POST /encounters/{id}/follow-up-messages`, `POST /encounters/{id}/follow-up-messages/read` | `follow_up.{encounterId}` |
| `SCR-039` | Activity & Payout Statements | `GET /doctors/me/activity-summary`, `GET /doctors/me/payouts`, `GET /doctor-payouts/{id}/statement-url` | — |
| `SCR-040` | Doctor Profile & Credentials | `GET/PATCH /doctors/me`, `POST /doctors/me/credentials/submit`, `POST /attachments/presign-upload`, `POST /attachments/{id}/confirm-upload` | — |
| `SCR-041` | Nurse Triage Readiness Board | `GET /waiting-room`, `PATCH /waiting-room/{entryId}/status` | `branch.{branchId}.triage_board` |
| `SCR-042` | TriageIntake & Vitals Editor | `GET/PATCH /appointments/{id}/triage`, `POST /waiting-room/{entryId}/mark-ready`, `GET/POST /patients/{patientId}/allergies`, `PATCH /patients/{patientId}/allergies/{allergyId}`, `POST /lab-orders/{id}/sample-collected` | `branch.{branchId}.triage_board`, `waiting_room.{appointmentId}` |
| `SCR-043` | CarePlan Follow-Up Tasks | `GET /care-plan-tasks`, `PATCH /care-plan-tasks/{taskId}` | — |
| `SCR-044` | Multi-Doctor Master Calendar | `GET /scheduling/calendar`, `GET /rooms`, `GET /doctors/{doctorId}/schedule-templates` | `branch.{branchId}.room_board` |
| `SCR-045` | Phone / Walk-In Booking | `GET /patients/search`, `GET /discovery/doctors/{id}/slots`, `POST /appointments/assisted-book`, `POST /invoices/{id}/send-payment-link` | — |
| `SCR-046` | In-Clinic Check-In & Room Board | `GET /rooms/board`, `PATCH /rooms/{roomId}/status`, `POST /appointments/{id}/check-in`, `POST /appointments/{id}/assign-room`, `POST /appointments/{id}/checkout-room`, `POST /appointments/{id}/no-show` | `branch.{branchId}.room_board` |
| `SCR-047` | Waitlist & Cancellation Manager | `GET /waitlist`, `POST /waitlist/{id}/offer-slot`, `POST /waitlist/{id}/book`, `POST /waitlist/{id}/cancel` | `branch.{branchId}.room_board` |
| `SCR-048` | Quick Patient Registration | `POST /patients/walk-in`, `POST /consents/records` | — |
| `SCR-049` | Invoices & Payment Ledger | `GET /invoices`, `GET /invoices/{id}`, `GET /payments` | — |
| `SCR-050` | Payment Failure, Refund & Void | `POST /invoices/{id}/payments/retry`, `POST /payments/{id}/refund`, `POST /invoices/{id}/credit-notes`, `POST /invoices/{id}/void`, `POST /invoices/{id}/fee-items` | — |
| `SCR-051` | Insurance Eligibility Check | `GET /insurance-policies/queue`, `POST /insurance-policies/{id}/verify-eligibility` | — |
| `SCR-052` | InsuranceClaim Queue | `GET/POST /insurance-claims`, `POST /insurance-claims/{id}/appeal`, `POST /insurance-claims/{id}/rebill-patient`, `POST /insurance-claims/{id}/adjudicate` | — |
| `SCR-053` | Financial Reports, VAT & Payouts | `GET /billing/reports/vat-ledger`, `GET /billing/reports/vat-export`, `GET/POST /doctor-payouts`, `POST /doctor-payouts/{id}/approve`, `POST /doctor-payouts/{id}/mark-transferred` | — |
| `SCR-054` | ServicePricing & Subscriptions | `GET/POST /service-pricings`, `PATCH/DELETE /service-pricings/{id}`, `GET/POST /subscription-plans`, `PATCH /subscription-plans/{id}`, `GET/POST /promo-codes`, `PATCH/DELETE /promo-codes/{id}` | — |
| `SCR-055` | Clinic Operations & KPIs | `GET /admin/analytics/kpis` | — |
| `SCR-056` | Multi-Clinic, Branch & Room Setup | `GET/POST /admin/clinics`, `PATCH /admin/clinics/{clinicId}/settings`, `GET/POST /admin/branches`, `PATCH /admin/branches/{id}`, `GET/POST /admin/departments`, `PATCH /admin/departments/{id}`, `GET/POST /admin/rooms`, `PATCH/DELETE /admin/rooms/{id}` | — |
| `SCR-057` | Doctor Verification & License Queue | `GET /admin/doctors/verification-queue`, `POST /admin/doctors/{doctorId}/approve`, `POST /admin/doctors/{doctorId}/reject` | `user.{userId}.notifications` |
| `SCR-058` | StaffMember & RBAC Management | `GET/POST /admin/staff-members`, `PATCH /admin/staff-members/{id}`, `GET/POST /admin/clinic-doctors`, `DELETE /admin/clinic-doctors/{id}` | — |
| `SCR-059` | Formulary & Clinical Templates | `GET/POST /admin/formulary-drugs`, `PATCH /admin/formulary-drugs/{id}`, `GET/POST /admin/clinical-note-templates`, `PATCH/DELETE /admin/clinical-note-templates/{id}`, `GET/POST /admin/triage-questionnaires`, `PATCH/DELETE /admin/triage-questionnaires/{id}` | — |
| `SCR-060` | Immutable PHI AuditLog Explorer | `GET /admin/audit-logs`, `GET /admin/audit-logs/export`, `GET /admin/privacy-requests`, `POST /admin/privacy-requests/{id}/process` | — |
| `SCR-061` | Break-Glass Review Queue | `GET /admin/break-glass-events`, `GET /admin/break-glass-events/{id}`, `POST /compliance/break-glass/{id}/review` | `clinic.{clinicId}.compliance_alerts` |
| `SCR-062` | System Settings & Compliance | `GET/PATCH /admin/clinics/{clinicId}/settings`, `GET/POST /admin/consent-templates` | — |

### 8.2 Operational Modals, Sheets & Overlays (43/43 Traced)

| Workspace | Modals / Sheets / Overlays | Backing Endpoints / Events |
| --- | --- | --- |
| **Shared & Auth (12)** | Universal Account Menu, Notification Drawer, Branch/Clinic Switcher, Dependent Switcher, Digital Consent Gate, 403/Break-Glass Lookup & Justification Sheet, MFA Setup Modal, Active Session Revoke Confirm, GDPR Export Status Sheet, Right-to-Erasure Re-Auth Confirm, Sign Out Confirm, Language/Theme Popover | `/users/me`, `/consents/*`, `/compliance/break-glass/*`, `/auth/mfa/*`, `/users/me/sessions/*`, `/privacy/requests`, `/notifications` |
| **Patient Portal (10)** | Join Waitlist Sheet (`SCR-012`), 409 Slot Conflict Sheet, Cancel/Reschedule Policy Modal (`cancellation_policy_preview`), Leave Waiting Room Confirm, Leave Live Call Confirm, In-Call Chat & File Share Sheet, Two-Party Recording Consent Modal, Post-Visit Review Modal, External Lab PDF Upload Sheet, Add/Edit Dependent & Allergy Modals | `/waitlist`, `/appointments/{id}`, `/appointments/{id}/cancel\|reschedule`, `/appointments/{id}/waiting-room/leave`, `/video-sessions/{id}/chat\|recording-consent`, `/encounters/{id}/review`, `/attachments/*`, `/patients/{id}/external-lab-uploads`, `/patients/me/dependents`, `/patients/{id}/allergies` |
| **Doctor Console (7)** | Admit Patient Drawer, Multi-Party Call Invite Modal, Two-Party Recording & AI Scribe Consent Modal, In-Call Chat Drawer, ClinicalNote Sign-Off & Append Amendment Modal, E-Rx Drug-Allergy CDS Override Modal, CarePlan & Specialist Referral Drawer | `/appointments/{id}/admit`, `/video-sessions/{id}/participants/invite`, `/video-sessions/{id}/recording-consent`, `/video-sessions/{id}/ai-scribe/start`, `/video-sessions/{id}/ai-transcript/discard`, `/clinical-notes/{id}/sign\|amendments`, `/prescriptions/cds-check`, `/prescriptions/{id}/sign\|revoke`, `/encounters/{id}/care-plan\|referrals` |
| **Nurse & Receptionist (4)** | Vitals & Urgent Flag Drawer, Assign Physical Room Modal, Check-Out & Free Room Confirm, Confirm No-Show Modal | `/appointments/{id}/triage`, `/waiting-room/{id}/mark-ready`, `/appointments/{id}/assign-room\|checkout-room\|no-show` |
| **Billing Specialist (4)** | Payment Refund & Credit Note Drawer, Void Unpaid Invoice Modal, Denied Claim Appeal / Re-Bill Patient Modal, Consultant Payout Batch Approval Modal | `/payments/{id}/refund`, `/invoices/{id}/credit-notes\|void`, `/insurance-claims/{id}/appeal\|rebill-patient`, `/doctor-payouts/{id}/approve` |
| **Admin Governance (6)** | Add Clinic/Branch/Room Modal, Approve/Reject Doctor License Modal, Provision Staff & Role Scope Modal, Add Formulary/Template Modal, Break-Glass Post-Incident Review Drawer, Publish Consent Template Version Modal | `/admin/clinics\|branches\|rooms`, `/admin/doctors/{id}/approve\|reject`, `/admin/staff-members`, `/admin/clinic-doctors`, `/admin/formulary-drugs\|clinical-note-templates`, `/compliance/break-glass/{id}/review`, `/admin/consent-templates` |

### 8.3 Complete 59-Table Ownership Across `clinic-domain` Bounded Context Modules

- **`identity_tenancy` (14):** `clinics`, `branches`, `departments`, `users`, `patients`, `doctors`, `staff_members`, `clinic_doctors`, `department_doctors`, `consent_templates`, `consent_records`, `user_sessions`, `auth_verification_tokens`, `data_privacy_requests`.
- **`scheduling` (5):** `schedule_templates`, `schedule_overrides`, `rooms`, `appointments`, `waitlist_entries`.
- **`consultations_media` (6):** `waiting_room_entries`, `video_sessions`, `session_participants`, `chat_messages`, `async_consultations`, `follow_up_messages`.
- **`ehr_clinical` (12):** `clinical_note_templates`, `triage_questionnaires`, `encounters`, `triage_intakes`, `clinical_notes`, `note_amendments`, `diagnoses`, `allergies`, `medical_attachments`, `referrals`, `care_plans`, `care_plan_tasks`.
- **`prescriptions_labs` (5):** `formulary_drugs`, `prescriptions`, `prescription_items`, `lab_orders`, `lab_results`.
- **`billing_insurance` (12):** `service_pricings`, `subscription_plans`, `patient_subscriptions`, `promo_codes`, `saved_payment_methods`, `invoices`, `invoice_items`, `payments`, `payment_webhook_events`, `insurance_policies`, `insurance_claims`, `doctor_payouts`.
- **`engagement_compliance` (5):** `notifications`, `reviews`, `ai_transcripts`, `audit_logs`, `break_glass_events`.
- *(Runtime Infrastructure Table in `0012`: `outbox_events` owned by `clinic-infra`/`clinic-worker`.)*

---

## 9. Architecture & Contract Exit Gate Checklist (**Locked & Approved**)

- [x] All 4 **P0** production-breaking RLS/security/schema issues resolved (`0012` additive manifest, `SECURITY DEFINER` pre-auth/guest/lookup helpers, clinic-scoped webhooks, `PlatformAdmin` vs Clinic `Admin`, `guestInviteToken` on `SCR-006`).
- [x] All 4 **P1** functional/state-machine/WebSocket gaps closed (`Signed -> Dispensed`, `LabOrder` sample/result/webhook, AI Scribe `Discard`, consent revoke, GDPR erasure admin processing, `POST /webhooks/livekit`, Break-Glass lookup, multiplexed WS envelopes + `auth.refresh` + bounded Redis Streams replay).
- [x] All 5 **P2** contract hygiene items resolved (consistent RFC 7807 `4xx` responses, `SELECT ... FOR UPDATE` hold-expiry race guard + auto-refund, `ETag`/`If-Match` `412`, `cancellation_policy_preview`, `VerificationPurpose` & `POST /admin/clinic-doctors` 201 schema).
- [x] All 4 pragmatic simplifications applied (4-crate Cargo workspace, direct PG `outbox_events` with `LISTEN/NOTIFY` + `SKIP LOCKED` + 15–30s fallback poll, consolidated `me`/waiting-room endpoints, zero-crossing Page 1 diagram).
- [x] **User Review & Lock Approval Completed** — System architecture and API contracts locked & verified on PostgreSQL 16; ready for Milestone 1 implementation.
