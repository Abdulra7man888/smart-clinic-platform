# Smart Clinic & Telemedicine Platform (Al-Shifa Medical Group)

Unified outpatient clinic operations and telemedicine platform built on **PostgreSQL 16+**, **Rust / Axum (4-crate modular monolith)**, **LiveKit WebRTC SFU**, and **Next.js (Material Design 3 Web-First v1.0)** with native **SwiftUI (Apple HIG)** and **Kotlin/Compose (Android M3)** clients planned for Phase 8.

## Monorepo Layout

```text
├── api/          # Locked OpenAPI 3.1.1 (208 paths, 253 ops) & AsyncAPI 3.0.1 (9 WS channels)
├── backend/      # 4-crate Rust workspace (clinic-domain, clinic-infra, clinic-api, clinic-worker)
├── db/
│   ├── migrations/   # 0001..0011 (Locked Phase 5) + 0012 (Phase 6 runtime & RLS hardening)
│   ├── scripts/      # apply_migrations.ps1 (PostgreSQL 16 + NOBYPASSRLS role provisioning)
│   └── tests/        # verify_migrations_and_rls.sql (automated PG16 RLS & trigger test suite)
├── diagrams/     # 5 multi-page draw.io architecture, ERD, journey & IA diagrams
├── docs/         # Locked Phase 0–6 specifications (SRS, Playbook, Glossary, Phases 1–6)
├── web/          # Next.js (React + TypeScript) Material Design 3 Web App (Phase 7)
├── docker-compose.yml
└── .env.example
```

## Quick Start (Local Development)

1. Copy `.env.example` to `.env`:
   ```powershell
   Copy-Item .env.example .env
   ```
2. Start local infrastructure (PostgreSQL 16, PgBouncer, Redis 7, MinIO, LiveKit, Mailpit):
   ```powershell
   docker compose up -d postgres redis minio livekit mailpit
   ```
3. Apply SQL migrations `0001`–`0012` and provision `NOBYPASSRLS` roles (`clinic_api_user` -> `app_runtime`, `clinic_worker_user` -> `app_worker`):
   ```powershell
   .\db\scripts\apply_migrations.ps1
   ```
4. Start PgBouncer (now that `clinic_api_user` is provisioned) and run the live PostgreSQL 16 RLS/trigger verification suite:
   ```powershell
   docker compose up -d pgbouncer
   Get-Content .\db\tests\verify_migrations_and_rls.sql -Raw | docker exec -i smartclinic-postgres psql -v ON_ERROR_STOP=1 -U app_owner -d smart_clinic
   ```
5. Verify the 4-crate Rust backend workspace:
   ```powershell
   cargo check --manifest-path backend/Cargo.toml
   ```

## Locked Architectural Decisions Summary

- **AD-1..AD-6 (Phase 5):** RFC 9562 UUIDv7 PKs, explicit `clinic_id` + composite FKs + PostgreSQL RLS (`app_runtime` `NOBYPASSRLS`), cryptographic PII anonymization (`patient_anonymize_pii()`), app-layer AES-256-GCM + HMAC blind indexes, monthly partitioned `audit_logs`, UTC `TIMESTAMPTZ` + EN/AR localization.
- **AD-7..AD-14 (Phase 6):** 4-crate Rust/Axum workspace, REST + multiplexed WebSocket (`/ws/v1`), Hybrid cursor/offset pagination, direct PostgreSQL `outbox_events` (`LISTEN/NOTIFY` + `SKIP LOCKED` + 20s fallback poll), Cloud KMS AEAD, 30m default Read-Only Break-Glass (`SCR-037B`), dedicated `app_worker` (`NOBYPASSRLS` + `pg_has_role()`), Next.js M3 Web-First v1.0 (`web/`), and Moyasar primary v1.0 payment gateway + trait-based local dev mocks.
