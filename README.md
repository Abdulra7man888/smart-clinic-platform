# Smart Clinic & Telemedicine Platform

**Al-Shifa Medical Group** — An enterprise-grade, multi-clinic outpatient operations and telemedicine platform built for **strict clinical data integrity, zero double-booking, HIPAA/GDPR/PDPL compliance, bilingual EN/AR (RTL) UX, and high-concurrency real-time care delivery**.

[![CI](https://github.com/Abdulra7man888/smart-clinic-platform/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Abdulra7man888/smart-clinic-platform/actions/workflows/ci.yml)
![Release](https://img.shields.io/badge/release-v1.0.0-0D9488)
![Backend](https://img.shields.io/badge/backend-Rust%20%2B%20Axum%20%2B%20SQLx-DEA584)
![Frontend](https://img.shields.io/badge/frontend-Next.js%2015%20%2B%20Material%203-000000)
![Database](https://img.shields.io/badge/database-PostgreSQL%2016%20RLS%20%2B%20Redis%207-336791)

### v1.0.0 Delivery Snapshot

| Capability | Delivered |
| --- | --- |
| **REST API (`api/openapi.yaml`)** | **253 / 253 endpoints live** (0 stub routes, strict contract validation) |
| **Real-Time WebSockets (`api/asyncapi.yaml`)** | **9 / 9 channels live** (Redis Pub/Sub fan-out + 5-min Streams replay) |
| **Web Frontend (`web/`)** | **63 / 63 Material Design 3 screens live** (Light/Dark, bilingual EN/AR RTL) |
| **Background Workers (`clinic-worker`)** | **10 / 10 jobs live** (`LISTEN/NOTIFY` outbox + scheduled sweepers) |
| **Database Schema (`db/migrations/`)** | **59 tables + outbox**, 72 ENUMs, 120 indexes, GiST exclusions, `NOBYPASSRLS` RLS |
| **Automated Verification (CI)** | **84 Rust unit tests**, **17 live PG16 + Redis E2E suites**, **69 Vitest tests** (18 files) |

---

## 1. Project Overview & Problem Statement

Outpatient clinics and remote healthcare providers routinely suffer from operational fragmentation—juggling separate phone calendars, generic video links, photographed prescriptions, manual spreadsheets, and disconnected billing systems.

This platform unifies the entire clinical and operational lifecycle into one secure, multi-tenant system solving four core healthcare problems:

- **Fragmented Patient Journeys:** Replaces disconnected phone bookings, generic video calls, paper prescriptions, and manual bank transfers with one seamless end-to-end journey (self & family/dependent care).
- **Scheduling Friction & Double-Bookings:** Eliminates overlapping doctor slots, physical room collisions, and timezone errors using database-enforced PostgreSQL **GiST exclusion constraints** (`EXCLUDE USING gist`), automatic buffers, payment holds, and waitlist backfill.
- **Disconnected Clinical History:** Gives clinicians a unified longitudinal EHR timeline across encounters, vitals/triage, immutable signed SOAP notes, amendments, ICD-10 diagnoses, allergies, lab biomarkers, and drug-allergy safety alerts.
- **Compliance, Security & Audit Gaps:** Enforces **RBAC + Relationship-Based Access Control (ReBAC)**, least-privilege **PostgreSQL Row-Level Security (`NOBYPASSRLS`)**, **Break-Glass emergency access** with mandatory `1:1` Critical audit logging, field-level **AES-256-GCM** PHI encryption, and **ZATCA Fatoora** VAT e-invoicing.

---

## 2. Tech Stack & Versions

| Layer | Technology | Version | Purpose |
| --- | --- | --- | --- |
| **Backend Language** | Rust (Edition 2021) | `1.100.0` | High-performance, memory-safe 4-crate modular monolith (`clinic-domain`, `clinic-infra`, `clinic-api`, `clinic-worker`) |
| **HTTP & WebSocket** | Axum + Tokio + Tower-HTTP | `0.7.9` / `1.55` / `0.6.11` | Stateless REST (`/api/v1`, 253 operations) & multiplexed WebSocket (`/ws/v1`, 9 channels) |
| **Database Driver** | SQLx (`postgres`, `tls-rustls`) | `0.8.6` | Async PostgreSQL queries, PgBouncer-safe `RlsDb` transaction guard (`SET LOCAL app.*`) |
| **Primary Database** | PostgreSQL (`btree_gist`, `pgcrypto`, `pg_trgm`, `citext`) | `16` (`postgres:16-alpine`) | 59 domain tables + `outbox_events`, 72 ENUMs, 120 indexes, GiST exclusions, monthly partitioned `audit_logs`, RLS |
| **Connection Pooler** | PgBouncer (`transaction` mode) | `1.23.1` | High-concurrency connection multiplexing with `MAX_PREPARED_STATEMENTS: 100` |
| **Cache & Real-Time** | Redis | `7` (`redis:7-alpine`) | GCRA rate limiting, cross-pod WebSocket Pub/Sub fan-out, bounded 5-min Streams replay, JTI revocation |
| **Real-Time Media** | LiveKit WebRTC SFU | `latest` | DTLS-SRTP encrypted 1-on-1 & multi-party video/audio, audio-only fallback, consented recording |
| **Object Storage** | MinIO (Local) / S3-Compatible (Prod) | `latest` | Private encrypted storage for PDFs, DICOM/lab uploads, signatures, quarantine → ClamAV clean promotion |
| **Frontend Web (v1.0)** | Next.js + React + TypeScript + Tailwind CSS | `15` / `19.0` / `5.7.2` / `4.3` | Material Design 3 web app (63 live screens, Light/Dark, EN/AR RTL), Vitest `5.1`, TanStack Query `5.62` |
| **API Contracts** | OpenAPI / AsyncAPI / `openapi-typescript` | `3.1.1` / `3.0.1` / `7.4.4` | Single-source REST & WebSocket specs with automated TypeScript codegen and CI contract validation |
| **Integrations** | Moyasar, ZATCA Fatoora, NPHIES, Mailpit, ClamAV | — | Trait-based adapter layer (Moyasar primary v1.0 payment gateway; deterministic local mocks in dev) |

---

## 3. Prerequisites & Dependencies

Ensure the following tools are installed before running the project locally:

- **Docker Desktop** (`24+` with `docker compose` v2) — runs PostgreSQL 16, PgBouncer, Redis 7, MinIO, LiveKit, and Mailpit
- **Rust Toolchain** (`rustc` & `cargo` `1.85+`, verified on `1.100.0`)
  - *Windows:* Visual Studio Build Tools with **Desktop development with C++** (`link.exe`)
  - *Linux/macOS:* `build-essential` / Xcode Command Line Tools
- **Node.js** (`20+` LTS) & **pnpm** (`9+`) — for the Next.js Material Design 3 frontend (`web/`)
- **Python** (`3.12+`) & **PyYAML** (`pip install pyyaml`) — for OpenAPI/AsyncAPI/route contract validation
- **Git** (`2.40+`)

---

## 4. Installation & Startup Guide (Step-by-Step)

### One-Command Full-Stack Docker Option
To run the **entire platform inside Docker containers** (PostgreSQL 16, PgBouncer, Redis 7, MinIO, LiveKit, Mailpit, Rust `clinic-api`, Rust `clinic-worker`, and Next.js `web`):
```powershell
Copy-Item .env.example .env
docker compose up -d postgres redis minio livekit mailpit
.\db\scripts\apply_migrations.ps1
.\db\scripts\seed_dev.ps1   # Optional bilingual demo data (password: ClinicDemo!2026)
docker compose --profile app up -d --build
```
Then open `http://localhost:3000` (API at `http://localhost:8080/api/v1/health/ready`, Mailpit UI at `http://localhost:8025`).

### Manual Local Development Startup (Step-by-Step)

### Step 1: Clone & Configure Environment
```powershell
git clone https://github.com/Abdulra7man888/smart-clinic-platform.git
cd smart-clinic-platform
Copy-Item .env.example .env
```

### Step 2: Start Core Infrastructure Services
Start PostgreSQL 16, Redis 7, MinIO (S3), LiveKit SFU, and Mailpit:
```powershell
docker compose up -d postgres redis minio livekit mailpit
```
*(Optional malware scanner profile: `docker compose --profile security up -d`)*

### Step 3: Apply Database Migrations (`0001`–`0012`) & Optional Demo Seed Data
Creates all 59 domain tables, `outbox_events`, 72 ENUMs, GiST constraints, triggers, RLS policies, and `NOBYPASSRLS` login roles (`clinic_api_user` → `app_runtime`, `clinic_worker_user` → `app_worker`):
```powershell
.\db\scripts\apply_migrations.ps1
.\db\scripts\seed_dev.ps1   # Optional: loads idempotent bilingual demo clinic & 6 role accounts
```

### Step 4: Start PgBouncer (Transaction Pooling)
Start PgBouncer after Step 3 so `clinic_api_user` is already provisioned:
```powershell
docker compose up -d pgbouncer
```

### Step 5: Run the Rust Backend (`clinic-api` & `clinic-worker`)
In Terminal 1 (API server on `http://localhost:8080`):
```powershell
cargo run --manifest-path backend/Cargo.toml --bin clinic-api
```
In Terminal 2 (Outbox `LISTEN/NOTIFY` + background sweepers):
```powershell
cargo run --manifest-path backend/Cargo.toml --bin clinic-worker
```
Verify liveness & readiness:
- `GET http://localhost:8080/api/v1/health/live`
- `GET http://localhost:8080/api/v1/health/ready`

### Step 6: Install & Run the Next.js Frontend (`web/`)
```powershell
cd web
pnpm install
pnpm run gen:api   # Generates TypeScript API types directly from api/openapi.yaml
pnpm run dev       # Runs on http://localhost:3000
```

---

## 5. Environment Variables Reference

All variables are documented with safe local placeholders in [`.env.example`](.env.example). **Never commit `.env` or real production secrets.**

| Variable | Required | Default / Safe Example | Description |
| --- | --- | --- | --- |
| `APP_ENV` | Yes | `development` | Runtime environment (`development` \| `staging` \| `production`) |
| `RUST_LOG` | No | `info,clinic_api=debug,sqlx=warn` | Structured JSON log filter (PHI-redacted allowlist) |
| `API_BIND_ADDR` | Yes | `0.0.0.0:8080` | Bind address for `clinic-api` HTTP & WebSocket server |
| `PUBLIC_BASE_URL` | Yes | `http://localhost:8080` | Public base URL for links and webhook callbacks |
| `POSTGRES_DB` | Yes | `smart_clinic` | PostgreSQL database name |
| `POSTGRES_OWNER_USER` / `PASSWORD` | Yes | `app_owner` / `dev_owner_password` | Schema owner used **only** for migrations (never runtime API) |
| `POSTGRES_API_USER` / `PASSWORD` | Yes | `clinic_api_user` / `dev_api_password` | `NOBYPASSRLS` login inheriting `app_runtime` |
| `POSTGRES_WORKER_USER` / `PASSWORD` | Yes | `clinic_worker_user` / `dev_worker_password` | `NOBYPASSRLS` login inheriting `app_worker` |
| `MIGRATION_DATABASE_URL` | Yes | `postgres://app_owner:...@localhost:5432/smart_clinic` | Direct PostgreSQL URL for running SQL migrations |
| `DATABASE_URL` | Yes | `postgres://clinic_api_user:...@localhost:6432/smart_clinic` | PgBouncer transaction-pool URL for `clinic-api` |
| `WORKER_DATABASE_URL` | Yes | `postgres://clinic_worker_user:...@localhost:5432/smart_clinic` | Direct PostgreSQL URL for `clinic-worker` (`LISTEN/NOTIFY`) |
| `REDIS_URL` | Yes | `redis://localhost:6379` | Redis 7 URL (rate limiting, WS Pub/Sub & 5-min Streams) |
| `JWT_ISSUER` | Yes | `smart-clinic-dev` | Issuer claim for Ed25519 Access JWTs |
| `JWT_ACCESS_TTL_SECONDS` | No | `900` | Access JWT lifetime (15 min; rotated mid-call via WS `auth.refresh`) |
| `JWT_REFRESH_TTL_SECONDS` | No | `2592000` | Rotating SHA-256 refresh token lifetime (30 days) |
| `KMS_PROVIDER` | Yes | `local_dev` | Envelope encryption provider (`local_dev` \| `aws_kms` \| `gcp_kms`) |
| `KMS_LOCAL_MASTER_KEY_HEX` | Dev only | 64-char hex placeholder | Local dev AES-256-GCM key emulator (replaced by Cloud KMS in prod) |
| `HMAC_BLIND_INDEX_KEY_HEX` | Yes | 64-char hex placeholder | Keyed HMAC-SHA256 key for searchable encrypted IDs (`*_hash`) |
| `S3_ENDPOINT` / `S3_REGION` / `S3_BUCKET` | Yes | `http://localhost:9000` / `me-central-1` / `smart-clinic-private` | Private S3 / MinIO bucket (presigned URLs only, public access blocked) |
| `S3_ACCESS_KEY` / `S3_SECRET_KEY` | Yes | `minioadmin` / `minioadmin_dev_secret` | Local MinIO credentials (IAM role in production) |
| `LIVEKIT_URL` / `API_KEY` / `API_SECRET` | Yes | `ws://localhost:7880` / `devkey` / `secret_...` | LiveKit WebRTC SFU server URL & token signing credentials |
| `PAYMENT_PRIMARY_PROVIDER` | Yes | `moyasar` | Primary payment gateway adapter (`moyasar` \| `hyperpay` \| `stripe`) |
| `MOYASAR_API_KEY` / `WEBHOOK_SECRET` | Sandbox/Prod | `sk_test_replace_me` / `whsec_dev_replace_me` | Moyasar API & per-clinic HMAC webhook verification secret |
| `ZATCA_ADAPTER_MODE` | No | `mock` | `mock` \| `sandbox` \| `production` (ZATCA Fatoora e-invoicing) |
| `NPHIES_ADAPTER_MODE` | No | `mock` | `mock` \| `sandbox` \| `production` (insurance eligibility & claims) |
| `PHARMACY_ADAPTER_MODE` | No | `mock` | `mock` \| `sandbox` \| `production` (e-dispensing) |
| `AI_SCRIBE_ADAPTER_MODE` / `LAB_OCR_ADAPTER_MODE` | No | `mock` | `mock` \| `sandbox` \| `production` (consented AI Scribe & Lab PDF OCR) |
| `CLAMAV_ADAPTER_MODE` | No | `mock` | `mock` \| `enabled` (quarantine malware scanning before `clinical/`) |
| `SMTP_HOST` / `SMTP_PORT` | No | `localhost` / `1025` | Local Mailpit SMTP (UI at `http://localhost:8025`) |
| `SMS_ADAPTER_MODE` / `WHATSAPP_ADAPTER_MODE` / `PUSH_ADAPTER_MODE` | No | `mock` | Multi-channel notification adapter modes |

---

## 6. Usage & Core Capabilities

Every authenticated user is automatically routed into a dedicated, RBAC/ReBAC-scoped workspace based on their role:

| Role | Workspace Route | Key Capabilities |
| --- | --- | --- |
| **Patient** | `/patient` (`SCR-010`–`027`) | Onboarding, OTP/MFA, digital consent, dependent/family profile switching, doctor discovery & local-timezone slot booking, online checkout, pre-visit triage & device check, virtual waiting room, LiveKit video/audio visits, async e-visits, longitudinal EHR timeline, e-prescriptions (PDF/QR), lab results & external PDF upload, invoices/VAT receipts, saved cards, insurance & subscriptions |
| **Doctor** | `/doctor` (`SCR-028`–`040`, `037B`) | Recurring schedules & overrides, waiting room admission, LiveKit split-workspace (video + screen share + multi-party invite + two-party consented recording + AI Scribe draft + SOAP charting), immutable note sign-off & append-only amendments, formulary eRx authoring with drug-allergy CDS warnings, lab ordering & abnormal biomarker review, care plans & referrals, ReBAC patient directory + Break-Glass emergency chart, activity & commission payout statements |
| **Nurse / MA** | `/nurse` (`SCR-041`–`043`) | Real-time 3-column triage readiness Kanban (*Needs Triage* / *Device Issues* / *Ready for Doctor*), bedside vitals verification, allergy baseline updates, care-plan outreach tasks |
| **Receptionist** | `/reception` (`SCR-044`–`048`) | Multi-doctor & room master calendar, phone/walk-in assisted booking, quick walk-in registration (with future OTP self-signup chart claim), in-clinic check-in & room board, waitlist backfill |
| **Billing Specialist** | `/billing` (`SCR-049`–`054`) | Idempotent invoice & payment ledger, failed capture retries, full/partial refunds & credit notes, NPHIES insurance eligibility & CPT/ICD-10 claim queue (appeal/re-bill), ZATCA 0%/15% VAT reports & accounting exports, hybrid consultant payout batches (`Salaried` doctors automatically excluded), pricing/plans/promos |
| **Admin** | `/admin` (`SCR-055`–`062`) | KPI dashboard, multi-clinic/branch/department/room setup (`PlatformAdmin` vs. Clinic `Admin` separated), doctor license verification & auto-expiry suspension, staff RBAC management, formulary & SOAP/triage templates, immutable PHI `AuditLog` explorer, Break-Glass post-incident review queue, compliance & retention settings |
| **Public / Guest** | `/verify-rx/[qrHash]`, `/guest-join/[token]` | Zero-PHI pharmacy e-prescription QR verification (`SCR-005`) and single-session scoped guest video join for specialists, interpreters, or caregivers (`SCR-006`) |

---

## 7. Architecture, Diagrams, Design Systems & Demo

### High-Level System Topology

```mermaid
flowchart LR
    Clients["Next.js M3 Web (v1.0)\n+ Native SwiftUI / Kotlin (v1.1)"] -->|TLS 1.3 REST & WS| Edge["WAF / Ingress LB"]
    Edge -->|/api/v1 & /ws/v1| Api["clinic-api\n(Rust / Axum)"]
    Api -->|app_runtime NOBYPASSRLS| PgB["PgBouncer\n(Transaction Pool)"]
    PgB --> PG[("PostgreSQL 16+\n59 Tables + Outbox + RLS + GiST")]
    PG -.->|LISTEN/NOTIFY + SKIP LOCKED| Worker["clinic-worker\n(app_worker NOBYPASSRLS)"]
    Api <--> Redis[("Redis 7\nGCRA · WS Pub/Sub · 5m Streams")]
    Api <--> LiveKit["LiveKit WebRTC SFU\n(DTLS-SRTP)"]
    Clients -.->|Direct Presigned PUT/GET| S3[("Private S3 / MinIO\nquarantine/ -> clinical/")]
    Worker --> Ext["Moyasar · ZATCA · NPHIES\nKMS · ClamAV · Comms · AI/OCR"]
```

### Interactive Design Systems & Diagrams
- **Material Design 3 Web Design System (63 screens · 334 frames · Light/Dark · EN/AR RTL):** [Open M3 Figma Design System](https://www.figma.com/design/bFjgUC4qjt60gn9QDoKdyV) · [Specification](docs/06b-design-system-material3.md)
- **Apple HIG Liquid Glass Design System (iOS/iPadOS/macOS · 334 frames):** [Open Apple HIG Figma Design System](https://www.figma.com/design/Ko0wu6kdwAbY4UgaXNKMTZ) · [Specification](docs/06-design-system-apple-hig.md)
- **User Journeys & Edge-Case Flows (FigJam):** [Open User Journeys Board](https://www.figma.com/board/lg6bMZfmgULIZJtMEdb7eT) · [Specification](docs/04-user-journeys.md)
- **Information Architecture & 63-Screen Sitemaps (FigJam):** [Open IA & Sitemaps Board](https://www.figma.com/board/KE1dzYXQTKw5ycooKuO5At) · [Specification](docs/05-information-architecture-screen-inventory.md)
- **Architecture & Domain Diagrams (`.drawio`):**
  - [System Architecture & Runtime Sequences](diagrams/system-architecture.drawio)
  - [Physical Database ERD (59 Tables)](diagrams/database-physical-erd.drawio)
  - [Domain Conceptual Model & State Machines](diagrams/domain-conceptual-model.drawio)
  - [End-to-End User Journeys & Edge Cases](diagrams/user-journeys.drawio)
  - [Information Architecture & Role Sitemaps](diagrams/information-architecture-sitemap.drawio)
- **v1.0.0 Engineering Highlights:**
  - **Zero Double-Booking:** Database-enforced PostgreSQL `EXCLUDE USING gist` slot/room collision guards + DST-safe `chrono-tz` sweep-line slot engine + Redis hold expiry & waitlist auto-backfill.
  - **Defense-in-Depth Multi-Tenancy:** Every API query executes inside a PgBouncer-safe `RlsDb` transaction (`SET LOCAL app.*`) under a `NOBYPASSRLS` role, paired with ReBAC care-relationship checks and mandatory 1:1 audited read-only Break-Glass overrides.
  - **Clinical & Financial Immutability:** Signed clinical notes (append-only amendments), signed e-prescriptions with drug-allergy/drug-drug safety checks and zero-PHI QR verification, halala-exact integer VAT arithmetic with ZATCA TLV QR codes, and `SECURITY DEFINER` GDPR/PDPL anonymization (`patient_anonymize_pii`).
  - **Resilient Asynchronous Pipelines:** Direct PostgreSQL transactional outbox (`LISTEN/NOTIFY` + `SKIP LOCKED`), ClamAV quarantine-to-clinical attachment promotion, consented AI Scribe & Lab PDF OCR, and cross-pod WebSocket replay via Redis Streams.

### Repository Structure
```text
├── api/          # OpenAPI 3.1.1 (253 REST ops) & AsyncAPI 3.0.1 (9 WS channels)
├── backend/      # 4-crate Rust workspace (clinic-domain, clinic-infra, clinic-api, clinic-worker)
├── db/           # 12 PostgreSQL 16 migrations, dev seed scripts, and RLS/trigger verification suite
├── diagrams/     # 5 multi-page draw.io architecture, ERD, journey, and IA diagrams
├── docs/         # Full engineering specifications (SRS, Roadmap, Glossary, Domain, UX, DB, Architecture)
├── scripts/      # Automated OpenAPI, AsyncAPI, route, and screen-parity CI validator
├── web/          # Next.js 15 Material Design 3 frontend (63 live screens, 18 Vitest suites)
└── .github/      # 5-job GitHub Actions CI (PG16 RLS, contracts, Rust, live E2E + Redis, Next.js + Vitest)
```

---

## 8. Running Tests & Quality Checks

Every quality gate below runs both locally and automatically on every push/PR in [`.github/workflows/ci.yml`](.github/workflows/ci.yml):

### 1. PostgreSQL 16 Migration, RLS & Trigger Verification Suite
Tests Patient cross-tenant isolation, pre-auth login resolvers, walk-in OTP claim, Draft `ON DELETE CASCADE`, async signed eRx PDF, Doctor/Guest attachments, GiST double-booking (`23P01`), expired license block, Salaried payout guard, Break-Glass `1:1` audit, immutable SOAP notes, Admin privacy tenant isolation, and unspoofable `app_worker` permissions:
```powershell
Get-Content .\db\tests\verify_migrations_and_rls.sql -Raw | docker exec -i smartclinic-postgres psql -v ON_ERROR_STOP=1 -U app_owner -d smart_clinic
```

### 2. Rust Workspace Formatting, Lint & Tests
Verifies formatting, zero Clippy warnings (`-D warnings`), zero `matchit` route conflicts across all 253 Axum operations, 9 WS channels, and 10 background worker jobs:
```powershell
cargo fmt --manifest-path backend/Cargo.toml --all -- --check
cargo clippy --manifest-path backend/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path backend/Cargo.toml --workspace
```

### 3. OpenAPI, AsyncAPI, Backend Route & Frontend Screen Parity Validator
```powershell
python scripts/validate_contracts.py
```

### 4. Frontend Type-Check, Vitest & Production Build (`web/`)
```powershell
pnpm --dir web run typecheck
pnpm --dir web run test
pnpm --dir web run build
```

### 5. Performance & Concurrency Load Tests (`scripts/load-test/`)
Measured locally via `grafana/k6` against release `clinic-api` → PgBouncer (transaction pool) → PostgreSQL 16 (`NOBYPASSRLS` RLS) + Redis 7:

| Benchmark | Workload | Measured Result |
| --- | --- | --- |
| **Sustained Mixed Load** (`api-load.js`) | 50 VUs over 40s (`15,969` requests, `397.8 req/s`) | **0 5xx errors**, **0.00% unexpected error rate**, overall `p95 = 9.72 ms`, `p99 = 13.41 ms` |
| **DST Slot Engine (Cached)** | `GET /discovery/doctors/{id}/slots` | `avg = 2.75 ms`, **`p95 = 4.55 ms`** |
| **Admin KPIs (`RlsDb` + PgBouncer)** | `GET /admin/analytics/kpis` | `avg = 11.45 ms`, **`p95 = 18.15 ms`** |
| **Partitioned Audit Logs (Keyset)** | `GET /admin/audit-logs?limit=25` | `avg = 8.59 ms`, **`p95 = 21.46 ms`** |
| **50× Double-Booking Contention** (`booking-contention.js`) | 50 simultaneous VUs booking the **exact same slot** | **1 `201 Created`**, **49 `409 SLOT_CONFLICT`**, **0 `5xx`**, **0 double-bookings** (completed in `0.3s`) |

Run both suites via Docker:
```powershell
docker run --rm --add-host=host.docker.internal:host-gateway -v "${PWD}/scripts/load-test:/scripts:ro" grafana/k6 run /scripts/api-load.js
docker run --rm --add-host=host.docker.internal:host-gateway -v "${PWD}/scripts/load-test:/scripts:ro" grafana/k6 run /scripts/booking-contention.js
```

---

## Documentation Index
- [Software Requirements Specification (SRS v1.1)](docs/00-srs.md)
- [Engineering Architecture & Delivery Roadmap](docs/01-engineering-roadmap.md)
- [Ubiquitous Language & Glossary](docs/02-glossary.md)
- [Conceptual Domain Model & State Machines](docs/03-domain-conceptual-model.md)
- [User Journeys & Edge-Case Flows](docs/04-user-journeys.md)
- [Information Architecture & 63-Screen Inventory](docs/05-information-architecture-screen-inventory.md)
- [Database Design Specification (PostgreSQL 16+)](docs/07-database-design.md)
- [System Architecture, RBAC/ReBAC & API Specification](docs/08-system-architecture.md)
- [Engineering Standards, Design Patterns & Algorithmic Trade-Offs](docs/09-engineering-standards.md)
