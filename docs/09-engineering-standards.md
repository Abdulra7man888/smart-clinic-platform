# Engineering Standards, Design Patterns & Algorithmic Trade-Offs

This document defines the code quality, architecture, design pattern, and algorithmic complexity standards enforced across the **Smart Clinic & Telemedicine Platform** (`backend/` Rust/Axum + `web/` Next.js/TypeScript).

Every milestone pull request and module must uphold these principles without breaking existing API contracts (`api/openapi.yaml`, `api/asyncapi.yaml`), database invariants (`db/migrations/0001..0012`), or tests.

---

## 1. SOLID Principles (Applied Pragmatically)

| Principle | Concrete Rule in This Codebase |
| --- | --- |
| **S — Single Responsibility** | **Handlers (`clinic-api`)** only extract/validate HTTP inputs and map `DomainError` → RFC 7807 responses. **Services (`clinic-domain`)** orchestrate business rules & invariants. **Repositories (`clinic-infra/src/repos`)** execute SQL. **Adapters (`clinic-infra/src/adapters`)** talk to external vendors. **UI components (`web/src/ui`)** stay purely presentational; domain logic lives in `web/src/features/<domain>/`. |
| **O — Open / Closed** | Extend external integrations (adding HyperPay/Stripe alongside Moyasar, swapping MinIO → AWS S3, plugging in live ZATCA/NPHIES/AI) by implementing an existing trait in `AdapterRegistry` — **zero** edits to `clinic-domain` services or `clinic-api` handlers. |
| **L — Liskov Substitution** | Every `Mock`, `Sandbox`, and `Production` adapter implementation must preserve identical contracts: idempotency behavior, error mapping, timeout bounds, and return invariants. |
| **I — Interface Segregation** | Keep traits small and capability-focused (`FieldCipher`, `PaymentGatewayAdapter`, `ObjectStorageAdapter`, `LiveKitAdapter`, `NotificationAdapter`, `ZatcaAdapter`, `NphiesAdapter`, `AiClinicalAdapter`, and per-context repo traits) — never create a monolithic `Infra` god-trait. |
| **D — Dependency Inversion** | `clinic-domain` defines domain models, errors, and repository/adapter traits with **zero** dependency on `sqlx`, `axum`, `redis`, or vendor SDKs. `clinic-infra` implements those traits and injects them via `AppState`. |

---

## 2. Approved Design Patterns (Simple & High-Leverage)

Use patterns **only where they reduce complexity** — never add abstraction layers for hypothetical future needs (KISS & YAGNI):

1. **Hexagonal Architecture (Ports & Adapters):** Isolates domain rules (`clinic-domain`) from PostgreSQL, Redis, S3, LiveKit, Moyasar, ZATCA, NPHIES, and AI providers.
2. **Typestate / Capability Wrapper (`RlsDb`):** Encapsulates raw `PgPool` privately so it is a **compile-time impossibility** for any API handler to run SQL without binding transaction-local `SET LOCAL app.*` RLS context.
3. **Transactional Outbox (`outbox_events` + `LISTEN/NOTIFY`):** Commits state changes and side-effect events in one PostgreSQL ACID transaction, eliminating dual-write bugs and keeping external network I/O outside open DB transactions.
4. **Explicit Finite State Machines:** Centralize allowed transitions (`Appointment`, `Prescription`, `LabOrder`, `Invoice`) in pure, unit-tested transition methods in `clinic-domain` mirroring the PostgreSQL triggers.
5. **Strategy Pattern (Data-Driven Policies):** Encapsulate dynamic pricing (`ServicePricing`), ZATCA VAT (`0%` vs `15%`), cancellation fee calculation, and `Salaried` vs. `Commission`/`Hybrid` payout computation behind small, composable pure functions.
6. **Lightweight CQRS (Read Projections vs. Write Aggregates):** Keep write commands normalized and invariant-guarded; use lean SQL projections (`JOIN` / `ANY($1::uuid[])`) for read-heavy dashboards (`SCR-010`, `SCR-028`, `SCR-055`) and timelines (`SCR-020`, `SCR-037B`).

---

## 3. Clean, Human-Readable & Simple Code Guidelines

- **Clarity Over Cleverness:** Prefer straightforward control flow, early returns (guard clauses), and shallow nesting (max 2–3 levels). Keep functions focused (target ≤ 40–50 lines).
- **Ubiquitous Language:** Use exact canonical names from [02-glossary.md](02-glossary.md) (`Clinic`, `Branch`, `Patient`, `Doctor`, `Appointment`, `Encounter`, `ClinicalNote`, `Prescription`, `LabOrder`, `Invoice`, `AuditLog`) across Rust, SQL, OpenAPI, and TypeScript.
- **Zero Silent Failures:** Propagate typed `DomainError`s with `?`; never `.unwrap()` or `.expect()` in runtime request/worker paths.
- **Non-Breaking Discipline:** Never break existing OpenAPI/AsyncAPI contracts, SQL constraints/RLS policies, or passing tests; every bug fix adds a targeted regression test.
- **Automated Hygiene:** `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, `tsc --noEmit`, `scripts/validate_contracts.py`, and the PG16 RLS/trigger suite must stay 100% green.

---

## 4. Algorithmic Complexity & Engineering Trade-Offs Matrix

For every core algorithmic problem in the platform, use the optimal algorithm for the data scale and document non-trivial trade-offs inline (`// Complexity: O(...) time, O(...) space — Trade-off: ...`):

| Domain Problem | Chosen Algorithm / Data Structure | Time Complexity | Space Complexity | Trade-Off & Rationale |
| --- | --- | --- | --- | --- |
| **Free Slot Computation (`SCR-012`)** | Interval sweep-line subtraction over sorted `ScheduleTemplate` windows, `ScheduleOverride`s, and active `Appointment.occupied_range`s + 15–30s Redis read-through cache | $O((T + O + B)\log(T + O + B))$ uncached; $O(1)$ cached | $O(S)$ output slots | Avoids materializing millions of pre-generated empty slot rows in DB; instant invalidation on booking/cancel keeps cache fresh while GiST guarantees final correctness. |
| **Double-Booking Concurrency (`NFR-3.1`)** | PostgreSQL `btree_gist` R-Tree exclusion constraint (`EXCLUDE USING gist`) | $O(\log N)$ per insert/update | $O(N)$ active index entries | Trades slight GiST index write overhead for mathematical zero-TOCTOU concurrency safety without coarse doctor/table locks. |
| **Drug-Allergy & Drug-Drug CDS (`FR-4.5`)** | In-memory `HashSet` intersection on `rxnorm_code`, `atc_code`, and `allergy_cross_reactivity_classes` | $O(A + M^2)$ ($A, M \le 20$ typically) | $O(A + M)$ | Microsecond deterministic safety check vs. repeated SQL joins; exact formulary codes prevent false negatives while keeping memory negligible. |
| **Timeline, Audit & Feed Pagination (`AD-9`)** | Keyset / cursor pagination on time-ordered RFC 9562 UUIDv7 PKs (`WHERE id < $cursor ORDER BY id DESC LIMIT $k`) | $O(\log N + k)$ | $O(k)$ | Eliminates $O(N)$ `OFFSET` degradation on million-row `audit_logs`/`notifications`; offset pagination retained only for bounded Admin/Billing jump-to-page tables (`per_page <= 100`). |
| **API & OTP Rate Limiting** | Redis **GCRA** (Generic Cell Rate Algorithm / leaky bucket) | $O(1)$ per request | $O(1)$ (1 timestamp per key) | Same smoothness as sliding-window logs without $O(R)$ per-request timestamp lists in Redis memory. |
| **Bilingual EN + AR Search (`SCR-011`, `033`, `037`)** | PostgreSQL `pg_trgm` GIN inverted indexes over concatenated EN + AR names | Sub-linear index lookup | $O(\text{trigrams})$ index | Trades modest write amplification on rare catalog/profile updates for fast `<15ms` bilingual substring search instead of $O(N)$ sequential scans. |
| **Waitlist Backfill & Queue Ordering (`SCR-047`)** | Partial B-Tree index (`WHERE status = 'Active'`, ordered by `(priority DESC, created_at ASC)`) + `FOR UPDATE SKIP LOCKED` | $O(\log W)$ | $O(1)$ working set | Prevents concurrent worker double-offers without global locks; partial predicate keeps index tiny as completed entries grow. |
| **WebSocket Fan-Out & Replay (`/ws/v1`)** | Redis Pub/Sub + bounded per-channel Redis Streams (`MAXLEN ~200`, `EXPIRE 300s`) + bounded Tokio `mpsc(64)` per socket | $O(S)$ broadcast ($S$ = subscribers) | $O(1)$ bounded per channel/socket | Caps RAM under slow mobile clients (disconnect + reconnect replay via `last_event_id`) instead of unbounded in-memory buffers. |
| **Field-Level PHI Encryption (`AD-4`, `AD-11`)** | Envelope encryption: Cloud KMS KEK unwraps short-TTL in-memory DEK (zeroized on drop) → local AES-256-GCM + keyed HMAC-SHA256 blind index | $O(L)$ crypto ($L$ = field bytes), $O(\log N)$ exact lookup | $O(1)$ cached DEK per key version | Avoids network KMS round-trips per row (sub-millisecond latency) while keeping exact-match searchability on encrypted National IDs/Policy Numbers via blind indexes. |
| **Deadlock-Free Multi-Row Locking** | Canonical lock order (`appointments` → `invoices` → `payments`; `encounters` → child rows) with `SELECT ... FOR UPDATE` | $O(1)$ rows locked | $O(1)$ | Eliminates lock-cycle deadlocks between checkout, delayed payment webhooks, and the 1-minute hold-expiry sweeper. |
