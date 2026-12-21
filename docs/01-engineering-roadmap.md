# Smart Clinic & Telemedicine Platform — Engineering Architecture & Delivery Roadmap

| Document Version | 1.2 |
| --- | --- |
| Status | Architecture & Specifications Verified — Ready for Milestone 1 Implementation |
| Stack | Rust/Axum, PostgreSQL 16+, PgBouncer, Redis 7, LiveKit WebRTC SFU, S3/MinIO, Next.js 15 (Material Design 3) |
| Scope | End-to-End Specifications, Database Design, API Contracts & Vertical-Slice Delivery |

---

## 1. Architecture & Specification Artifacts

Every engineering layer is documented, cross-traced, and version-controlled in this repository so backend, frontend, database, and design remain strictly aligned:

| Area | Primary Artifact(s) | Summary |
| --- | --- | --- |
| **Requirements Baseline** | [00-srs.md](00-srs.md), [02-glossary.md](02-glossary.md) | Unified SRS v1.1 (FR-1.1–FR-7.4, NFR-1.1–NFR-4.2), 6 user roles, consultation lifecycle, ubiquitous language |
| **Domain & Conceptual Model** | [03-domain-conceptual-model.md](03-domain-conceptual-model.md), [domain-conceptual-model.drawio](../diagrams/domain-conceptual-model.drawio) | 7 bounded contexts, 45 canonical entities, 69 relationships, 4 core state machines |
| **User Journeys & Edge Cases** | [04-user-journeys.md](04-user-journeys.md), [user-journeys.drawio](../diagrams/user-journeys.drawio) | 6 end-to-end role journeys covering happy paths, double-booking conflicts, reconnects, refunds, and Break-Glass |
| **Information Architecture** | [05-information-architecture-screen-inventory.md](05-information-architecture-screen-inventory.md), [information-architecture-sitemap.drawio](../diagrams/information-architecture-sitemap.drawio) | Role-based sitemaps, 63 canonical screens (`SCR-001`–`SCR-062` + `SCR-037B`), 43 modals, 7 required UI states |
| **Visual Design Systems** | [06-design-system-apple-hig.md](06-design-system-apple-hig.md), [06b-design-system-material3.md](06b-design-system-material3.md) | Dual-platform Figma design systems (Material Design 3 & Apple HIG Liquid Glass), Light + Dark, EN LTR + Arabic RTL |
| **Physical Database Design** | [07-database-design.md](07-database-design.md), [database-physical-erd.drawio](../diagrams/database-physical-erd.drawio), [db/migrations/](../db/migrations/) | 59 normalized PostgreSQL 16+ tables (+ `outbox_events`), 72 ENUMs, GiST exclusion constraints, immutable EHR/audit tables, RLS, 12 verified SQL migrations |
| **System Architecture & APIs** | [08-system-architecture.md](08-system-architecture.md), [system-architecture.drawio](../diagrams/system-architecture.drawio), [openapi.yaml](../api/openapi.yaml), [asyncapi.yaml](../api/asyncapi.yaml) | 4-crate Rust/Axum modular monolith, direct PG `outbox_events` (`LISTEN/NOTIFY`), RBAC/ReBAC + Break-Glass, 253 REST operations, 9 WebSocket channels |

---

## 2. Implementation Milestones (Vertical-Slice Delivery)

Implementation progresses in vertical slices where every milestone ships working backend services, database queries, Next.js Material Design 3 UI screens, and automated tests:

### Milestone 1 — Identity, RBAC/ReBAC, Multi-Clinic Setup & Scheduling Engine
- Authentication (`Argon2id`, Ed25519 JWT, rotating refresh tokens, OTP/MFA, SSO), mandatory consent gate (`SCR-004`), walk-in registration (`SCR-048`) + OTP claim.
- Zero-trust RBAC/ReBAC middleware + Break-Glass Read-Only policy guard + `RlsDb` transaction guard.
- Multi-clinic/branch/department/room provisioning (`SCR-056`), doctor verification queue (`SCR-057`), staff RBAC (`SCR-058`).
- Doctor discovery (`SCR-011`), local-timezone slot picker (`SCR-012`), GiST double-booking guarded booking & waitlists (`SCR-013`, `SCR-014`, `SCR-029`, `SCR-044`, `SCR-045`, `SCR-047`).
- Shared Next.js M3 workspace shells (`AppShell`, Navigation Drawer/Rail/Bottom Bar, Light/Dark & EN/AR RTL switchers).

### Milestone 2 — Virtual Waiting Room, LiveKit Video/Audio & Async E-Visits
- Pre-visit triage & device check (`SCR-015`), Nurse 3-column triage Kanban & bedside vitals (`SCR-041`, `SCR-042`), In-Clinic Room Board (`SCR-046`).
- LiveKit WebRTC SFU integration (`DTLS-SRTP`, <=15m scoped room tokens, multi-party Guest join `SCR-006`, audio-only fallback, reconnect recovery, two-party recording consent, LiveKit webhooks).
- In-call encrypted chat & ClamAV quarantined file share (`SCR-017`, `SCR-031`), Async E-Visits (`SCR-018`, `SCR-035`), and Redis Pub/Sub + 5-min Streams WebSocket replay (`/ws/v1`).

### Milestone 3 — Longitudinal EHR, Immutable SOAP Notes, Signed eRx & Diagnostics
- Longitudinal patient chart (`SCR-020`, `SCR-037B` with active Break-Glass red countdown banner), specialty SOAP templates, immutable signed `ClinicalNote` + append-only `NoteAmendment` (`SCR-032`).
- Drug formulary (`SCR-059`), automated drug-allergy / drug-drug CDS alerts, signed tamper-evident PDF + cryptographic QR e-prescriptions (`SCR-022`, `SCR-033`), public pharmacy QR verification (`SCR-005`), and pharmacy e-dispensing webhook.
- Lab & imaging orders (`SCR-023`, `SCR-034`), abnormal value flags, care plans & referrals (`SCR-021`, `SCR-036`, `SCR-043`), and time/message-capped post-visit follow-up chat (`SCR-019`, `SCR-038`).

### Milestone 4 — Billing, Moyasar Payments, ZATCA VAT, Insurance, AI & Audit
- Dynamic pricing, promo codes, subscriptions (`SCR-025`, `SCR-054`), idempotent checkout/invoices/refunds/voids/credit notes (`SCR-024`, `SCR-049`, `SCR-050`), Moyasar payment adapter & clinic-scoped webhooks with expired-hold auto-refund.
- ZATCA Fatoora e-invoicing (`0%` eligible citizen healthcare / `15%` standard VAT), NPHIES insurance eligibility & CPT/ICD-10 claims (`SCR-051`, `SCR-052`), and hybrid salaried vs. commission consultant payouts (`SCR-039`, `SCR-053`).
- Multi-channel notifications (`SCR-009`), AI Ambient Scribe & Lab PDF OCR workers, Admin KPI dashboard (`SCR-055`), immutable PHI AuditLog explorer (`SCR-060`), Break-Glass post-incident review (`SCR-061`), and GDPR/PDPL export/erasure (`SCR-008`).

### Future Native Clients (v1.1)
- Native **SwiftUI** client (iOS / iPadOS / macOS) implementing the Apple HIG Liquid Glass design system ([06-design-system-apple-hig.md](06-design-system-apple-hig.md)) and native **Kotlin / Jetpack Compose** Android client — both consuming the locked `/api/v1` and `/ws/v1` contracts with zero backend changes.
