# Smart Clinic & Telemedicine Platform

**Master Engineering & Design Execution Playbook — Version 1.1**


| Document Version | 1.1 |
| --- | --- |
| Date | December 21, 2026 |
| Toolchain | Antigravity (MCP), FigJam, draw.io, Figma (Apple HIG & Material Design 3), PostgreSQL |
| Scope | End-to-End Design, Architecture, Database & Implementation Steps |


## 1. Master Phase Overview


This playbook defines the exact step-by-step sequence to design, architect, and build the Smart Clinic & Telemedicine Platform following software engineering and UI/UX best practices. Each phase has clear deliverables, assigned tools, and exit criteria so that data models, user flows, Figma screens, and APIs remain fully aligned.


| Phase | Name | Core Deliverables | Primary Tools |
| --- | --- | --- | --- |
| Phase 0 | Requirements Baseline | Complete SRS v1.1 (Functional, Non-Functional, Roles, Lifecycle) | Markdown SRS (Completed) |
| Phase 1 | Conceptual Domain & Data Model | Bounded contexts, conceptual entities, relationships, cardinalities, core state machines | draw.io (Completed) |
| Phase 2 | User Journeys & Edge-Case Flows | Complete flowcharts for all 6 roles (happy path, error paths, reconnects, refunds, break-glass) | FigJam + draw.io (Completed) |
| Phase 3 | Information Architecture & Screen Inventory | Sitemap per role, complete list of 63 screens, modals, and all UI states (loading, empty, error, offline, RTL) | FigJam + draw.io (Completed) |
| Phase 4 | Design System & Full Figma Screens | Dual-platform design systems (Apple HIG Liquid Glass + Material Design 3), Light + Dark, LTR + RTL, all 63 screens across Mobile/Tablet/Desktop & verified prototype flows | Figma (Locked & Verified) |
| Phase 5 | Logical & Physical Database Design | Normalized PostgreSQL 16+ ERD (59 tables), GiST exclusion constraints, immutable EHR/audit tables, RLS, 117 indexes, 11 locked SQL migrations (+ `0012` Phase 6 runtime hardening) | draw.io -> PostgreSQL (Locked & Verified) |
| Phase 6 | System Architecture & API Contract | Architecture diagram (4-crate Axum, Postgres `outbox_events` LISTEN/NOTIFY, `app_worker` role, LiveKit, S3, KMS, Moyasar, Next.js M3 Web v1.0), RBAC/ReBAC matrix, OpenAPI 3.1.1 & AsyncAPI 3.0.1 specs | draw.io -> OpenAPI (Locked & PG16 Verified) |
| Phase 7 | Phased Implementation & Verification | Vertical-slice build (4-crate Rust/Axum Backend, Next.js M3 Web v1.0, LiveKit, Moyasar Billing), automated tests, security & audit verification (Native SwiftUI HIG & Kotlin Compose in Phase 8) | Antigravity + MCP |


## 2. Detailed Step-by-Step Breakdown


### Phase 0: Requirements Baseline (Completed)


**Goal:** Establish a single source of truth for all functional, non-functional, role, and compliance requirements.


**Tools:** Word Doc (SRS v1.0)


**Deliverables:**

- Unified Version 1.0 Software Requirements Specification (FR-1.1 through FR-7.4, NFR-1.1 through NFR-4.2).
- Six-role responsibility matrix (Patient, Doctor, Nurse/MA, Receptionist, Billing Specialist, Admin).
- Core consultation lifecycle state machine.

**Definition of Done:** SRS v1.0 reviewed and locked as the baseline reference for all downstream phases.


### Phase 1: Bounded Contexts & Conceptual Data Model (Completed)


**Goal:** Define the high-level domain structure and core business entities before designing screens or physical tables.


**Tools:** draw.io / Miro (via Antigravity MCP)


**Deliverables:**

- Bounded Context Map: Identity & Tenancy, Scheduling, Consultations, EHR & Clinical Notes, Prescriptions & Labs, Billing & Insurance, Notifications & Audit.
- Conceptual Entity-Relationship Diagram (entities, business relationships, and cardinalities — no physical column types yet).
- State machine diagrams for Appointments/Consultations, Prescriptions, Lab Orders, and Invoices.

**Definition of Done:** All SRS v1.0 entities and state transitions are represented with zero orphan concepts.


### Phase 2: Complete User Journeys & Edge-Case Flows (Completed)


**Goal:** Map every workflow across all 6 roles, explicitly covering happy paths, error paths, and recovery scenarios.


**Tools:** FigJam + draw.io (via Antigravity MCP)


**Deliverables:**

- End-to-end flowcharts for registration/verification, dependent profiles, doctor discovery & booking, payment & refunds, pre-visit triage, waiting room, live video + charting, e-prescriptions, lab orders, and insurance claims.
- Explicit error and edge-case paths: double-booking conflict, payment failure/timeout, camera/mic denied, mid-call network drop/reconnect, no-show & late cancellation, prescription amendment, and break-glass emergency access.

**Definition of Done:** Every role's happy path and failure/recovery path is mapped with clear triggers and system responses.


### Phase 3: Information Architecture & Screen Inventory (Completed)


**Goal:** Translate user flows into a complete catalog of every workspace, screen, modal, and UI state.


**Tools:** FigJam + draw.io


**Deliverables:**

- Role-based Sitemaps: Patient Portal, Doctor Console, Nurse/Receptionist/Billing Workspaces, and Admin Dashboard.
- Master Screen Inventory listing every screen, drawer, and modal with its required states: Default, Loading, Empty, Validation Error, System Error, Offline/Reconnecting, and RTL/Arabic layout.

**Definition of Done:** 100% of Phase 2 flows map to specific screens and states in the inventory.


### Phase 4: Visual Design System & Full Figma Screens (Completed & Locked)


**Goal:** Create dual-platform, accessible, RTL-ready design systems (**Apple HIG Liquid Glass** for iOS/iPadOS/macOS and **Material Design 3** for Android/Tablet/Desktop Web & Windows) and build every screen for all workflows and error states.


**Tools:** Figma (via Antigravity MCP) — tracked in `docs/06-phase4-design-system-hig.md` and `docs/06b-phase4-design-system-m3.md`


**Deliverables:**

- Dual-platform Design Systems in Figma: Light & Dark variable modes, clinical alert tokens (allergies/abnormal labs/Break-Glass), typography (SF Pro / Roboto + Arabic Cairo), spacing, radius/shape, elevation/Liquid Glass effects, and reusable components.
- Complete high-fidelity Figma screens covering all 63 canonical screens (including 18/18 Patient Tablet screens, Doctor Mobile Companion, Nurse Bedside Tablet, all operational modals, Global States, and Arabic RTL) in both files, linked into verified interactive prototype flows.

**Definition of Done:** All screens, states, Light/Dark modes, and interactive prototype flows in both Apple HIG and Material Design 3 Figma files pass cross-phase audit and user sign-off.


### Phase 5: Logical & Physical Database Design (Completed & Locked)


**Goal:** Convert the conceptual model and screen-verified fields into a production-grade PostgreSQL schema.


**Tools:** draw.io -> PostgreSQL


**Deliverables:**

- Logical and Physical ERD in draw.io with exact tables, columns, primary/foreign keys, and data types.
- PostgreSQL invariants: GiST exclusion constraints to prevent double-booking, append-only immutable EHR/prescription/audit tables, and idempotency keys for billing.
- Indexing strategy and versioned SQL migration files.

**Definition of Done:** Every field required by the Figma screens and SRS v1.0 is backed by a normalized, constraint-enforced PostgreSQL table.


### Phase 6: System Architecture, Security & API Contract (Completed & Locked)


**Goal:** Define how all backend, frontend, media, storage, and third-party components communicate securely.


**Tools:** draw.io -> OpenAPI / AsyncAPI


**Deliverables:**

- High-level System Architecture diagram (Axum backend, PostgreSQL, LiveKit WebRTC SFU, S3-compatible object storage, Redis/background job queue, payment/notification/AI integrations).
- RBAC + Relationship-Based Access Control (ReBAC) permission matrix and break-glass audit policy.
- Complete OpenAPI (REST) and WebSocket event specifications with request/response schemas and error codes.

**Definition of Done:** Frontend and backend teams (or Antigravity agents) can implement independently against the locked API contract.


### Phase 7: Phased Implementation, Testing & Verification


**Goal:** Build the platform in vertical slices so every milestone produces a working, tested end-to-end system.


**Tools:** Antigravity + MCP


**Deliverables:**

- Milestone 1: Auth, MFA, RBAC/ReBAC, Multi-Clinic Setup, and Scheduling Engine.
- Milestone 2: Virtual Waiting Room, LiveKit Video/Audio Consultations, and In-Call Chat.
- Milestone 3: EHR Timeline, Immutable SOAP Notes, Signed PDF E-Prescriptions (QR), and Lab Orders.
- Milestone 4: Billing, Payments, Insurance Claims, Notifications, AI Scribe/OCR, and Audit Dashboard.
- Automated unit, integration, concurrency (double-booking), and security/access-control tests.

**Definition of Done:** All v1.0 requirements are implemented, verified by automated tests, and ready for deployment.


## 3. Execution Workflow (Perplexity + Antigravity + MCP)

- **1. Specification:** Perplexity produces the complete technical or design specification for the current phase.
- **2. MCP Prompting:** Perplexity provides structured, copy-ready instructions for Antigravity to execute via MCP in Miro, draw.io, Nano Banana 3, Figma, or code.
- **3. Review & Refine:** You review the generated artifact in the target tool and report any gaps or adjustments.
- **4. Lock & Advance:** Once the phase meets its Definition of Done, we lock it and move to the next phase.
