# Phase 4B: Material Design 3 Visual Design System & UI/UX Specification — Version 1.0 (Locked & Verified)

**Project:** Smart Clinic & Telemedicine Platform  
**Status:** Locked & Approved Baseline (December 21, 2026)  
**Companion Spec:** [06-phase4-design-system-hig.md](06-phase4-design-system-hig.md) (Apple HIG Liquid Glass — iOS, iPadOS & macOS)  
**Canonical Clinic Brand:** **Al-Shifa Medical Group** (*Riyadh Main Clinic*, *Riyadh North Branch*, *Jeddah Virtual Hub*)  
**Design Language:** **Google Material Design 3 (Material You)** — Tonal Surface Elevation (`surfaceContainerLowest` → `surfaceContainerHighest`), Dynamic Clinical Teal Color Scheme, Navigation Bars (`80dp`), Navigation Rails (`84dp`), and Navigation Drawers (`256dp`) — Native **Light** & **Dark** Variable Modes  
**Target Figma File:** `Smart Clinic & Telemedicine Platform — Phase 4 (Material Design 3)` (`https://www.figma.com/design/bFjgUC4qjt60gn9QDoKdyV`)  
**Screen Scope:** **100% 1:1 parity** with Apple HIG — all **63 canonical screens** (`SCR-001`–`SCR-062` + `SCR-037B` Standard & Emergency Access) + Auth Step-1/State screens (`SCR-002A`, `SCR-003A`, `SCR-005B`, `SCR-007B`) + **43 authentic M3 Dialogs, Modal Bottom Sheets, Popovers & Side Sheets** (including `Sheet — Join Waitlist`) + **10 Global UI States** (`01–06`, `08–10`, plus `07A`/`07B` Mirrored Arabic RTL in `Cairo`) across **Android Mobile (`412×915`)**, **Android Tablet with M3 Navigation Rail (`1024×768` — full 18/18 Patient Portal + 3 Nurse Bedside)**, and **Desktop Web / Windows (`1440×900`)**, in both **Light** & **Dark** modes (**334 screen/overlay/state frames** total across Pages 03–09), wired with **1,548 interactive Figma prototype links** across **34 Light/Dark prototype flows** (0 broken links, 0 cross-mode leaks).

> **Canvas Spec Header Convention:** Matching Apple HIG, every M3 screen frame includes a slim `24dp` `SCR-xxx` spec label stacked cleanly above the device viewport bezel (outer wrapper heights `939`, `792`, and `924` around exact `915`, `768`, and `900` viewports) for consistent cross-platform engineering traceability.

---

## 1. Material Design 3 Architecture & Cross-Platform Parity

1. **Authentic Material 3 Tonal Hierarchy (Zero Glassmorphism Blending):**
   - Built on Material You's tonal surface ladder (`surface`, `surfaceContainerLowest` through `surfaceContainerHighest`) paired with 5 discrete elevation shadow levels (`M3 / Elevation 1`–`5`), pill-shaped active navigation indicators, 28dp M3 Basic Dialogs, drag-handle Modal Bottom Sheets, and 400dp Side Sheets.
   - **Adaptive Navigation Architecture:**
     - **Android Mobile (`412px`):** `80dp` M3 Bottom Navigation Bar with active pill indicator + Android Status & Gesture Bar chrome.
     - **Android Tablet (`1024px`):** `84dp` M3 Navigation Rail (`Home`, `Care`, `Visits`, `Records`, `Rx`, `Billing`, `Profile` for Patient; `Triage`, `Vitals`, `Tasks` for Nurse Bedside).
     - **Desktop Web / Windows (`1440px`):** `256dp` M3 Navigation Drawer with role-specific navigation & clinic/doctor footer card.
2. **Domain-Specific Clinical Parity with Apple HIG:**
   - Identical clinical personas (`Sara Al-Mansour`, `Dr. Omar Hassan`, `Omar Al-Ghamdi`), clinic branches (`Riyadh Main Clinic`, `Riyadh North Branch`, `Jeddah Virtual Hub`), clinical safety alerts (`Penicillin`, `Aspirin / NSAIDs`), invoice/VAT data (`#INV-439`, `#INV-441`, `0%/15% VAT`), and consent versions (`v2.1`/`v2.2`).
   - Full-height `SCR-031` Live Consultation Split-Workspace with explicit **Audio-Only**, **Record**, **Share Screen**, **Invite +**, and **Abort (Tech Fail)** controls alongside tabbed SOAP charting.
   - Verified zero developer jargon (`Partially Paid`, `DOCTOR / SOURCE`) and semantic Arabic RTL pill color alignment (`في الانتظار` green, `تم تسجيل الحضور` teal, `مؤكد` neutral) matching Apple HIG.

---

## 2. Design Tokens (Verified Figma Variables & Styles)

### 2.1 Variable Collections (4 Collections · 133 Variables)
- **`M3 / Primitives`** (`VariableCollectionId:2:10` — `Value` mode): **62** tonal palette stops (`neutral/0..100`, `teal/10..95`, `green/10..95`, `red`, `amber`, `blue`, `indigo`).
- **`M3 / Colors`** (`VariableCollectionId:2:11` — `Light` & `Dark` modes): **54** semantic M3 color roles (`primary`, `onPrimary`, `primaryContainer`, `onPrimaryContainer`, `secondary`, `tertiary`, `error`, `errorContainer`, `surface`, `surfaceContainerLowest`–`Highest`, `onSurface`, `onSurfaceVariant`, `outline`, `outlineVariant`, plus clinical semantic containers for `success`, `warning`, and `critical`).
- **`M3 / Spacing`** (`VariableCollectionId:2:12` — `Value` mode): **10** tokens (`4dp` grid scale up to `48dp` minimum touch targets).
- **`M3 / Shape`** (`VariableCollectionId:2:13` — `Value` mode): **7** M3 corner tokens (`None`, `ExtraSmall 4`, `Small 8`, `Medium 12`, `Large 16`, `ExtraLarge 28`, `Full 999`).

### 2.2 Material 3 Typography Scale (25 Bound Styles — `Roboto` + `Cairo`)
- **Latin (`Roboto` — 15 Styles):** `Display Large (57)`, `Display Medium (45)`, `Display Small (36)`, `Headline Large (32)`, `Headline Medium (28)`, `Headline Small (24)`, `Title Large (22)`, `Title Medium (16)`, `Title Small (14)`, `Body Large (16)`, `Body Medium (14)`, `Body Small (12)`, `Label Large (14)`, `Label Medium (12)`, `Label Small (11)`.
- **Arabic RTL (`Cairo` — 10 Styles):** `Arabic Display Small (36)`, `Arabic Headline Large (32)`, `Arabic Headline Medium (28)`, `Arabic Headline (24)`, `Arabic Title Large (22)`, `Arabic Title (16)`, `Arabic Title Small (14)`, `Arabic Body Large (16)`, `Arabic Body (14)`, `Arabic Label Large (14)`.

### 2.3 Elevation Effect Styles (5 Bound Styles)
- `M3 / Elevation 1` through `M3 / Elevation 5` (dual-layer key + ambient drop shadows matching Material 3 elevation specs).

---

## 3. Verified Figma File Page Inventory (9 Pages · 334 Screen/Overlay Frames · 34 Flows)

| Page # | Page Name | Contents (Light + Dark Modes) | Frame Count | Flows |
| --- | --- | --- | --- | --- |
| **01** | `01 — M3 Foundations & Tokens` | Material Design 3 Foundations Boards (Light & Dark), 62 Primitives, 54 Colors, 10 Spacing, 7 Shape, 25 Text Styles, 5 Elevation Styles | 2 boards | — |
| **02** | `02 — M3 Component Library` | **75 components & variant sets**: **52** `24dp` Material Symbols SVG Icon components (`INSTANCE_SWAP` ready) + **23** M3 UI Components/Sets (`Button [6]`, `Icon Button [5]`, `FAB [2]`, `Segmented Button [2]`, `Chip [7]`, `Switch [2]`, `Checkbox [2]`, `Radio [2]`, `Text Field [4]`, `Search Bar`, `Tabs [2]`, `Card [3]`, `Clinical Safety Banner [3]`, `Basic Dialog`, `Modal Bottom Sheet`, `Side Sheet`, `Snackbar`, `Android Status/Gesture Bars`, `Top App Bar [4]`, `Navigation Bar [3]`, `Navigation Rail [2]`, `Navigation Drawer [7]`) + Dark Mode Live Showcase | 75 components + Dark showcase | — |
| **03** | `03 — Shared & Auth (SCR-001–009)` | All 9 auth/public/settings screens (`412px`) + 4 sub-screens (`002A`, `003A`, `005B`, `007B`) + 12 M3 Dialogs, Bottom Sheets, Popovers & Side Sheets (× Light & Dark) | **50 frames** | **8 flows** (82 links) |
| **04** | `04 — Patient Portal (SCR-010–027)` | All **18/18** screens on **Android Mobile (`412px`)** + 10 M3 Overlays (incl. `Sheet — Join Waitlist`), **18/18** screens on **Desktop Web (`1440px`)**, and **18/18** screens on **Android Tablet M3 Navigation Rail (`1024px`)** (× Light & Dark) | **128 frames** | **6 flows** (706 links) |
| **05** | `05 — Doctor Console (SCR-028–040)` | All 15 Desktop screens (`SCR-028–040` + `037B` Standard & Active Emergency Chart) + 7 Clinical Overlays + 6 Doctor Companion Android Mobile screens (`028, 030, 031, 033, 034, 037B`) (× Light & Dark) | **56 frames** | **4 flows** (390 links) |
| **06** | `06 — Nurse & Receptionist (SCR-041–048)` | All 8 Desktop screens (`SCR-041–048`) + 4 Operational Overlays + 3 Nurse Bedside Tablet (`1024px`) screens (`041–043`) (× Light & Dark) | **30 frames** | **6 flows** (120 links) |
| **07** | `07 — Billing Specialist (SCR-049–054)` | All 6 Billing/Insurance/ZATCA screens (`SCR-049–054`) + 4 Billing Dialogs (× Light & Dark) | **20 frames** | **2 flows** (80 links) |
| **08** | `08 — Admin Governance (SCR-055–062)` | All 8 Governance/RBAC/Audit/Emergency screens (`SCR-055–062`) + 6 Governance Dialogs (× Light & Dark) | **28 frames** | **2 flows** (170 links) |
| **09** | `09 — Global States & Arabic RTL` | States `01–06`, `08–10` (M3 Loading Skeleton, Empty, 409 Slot Taken, Audio-Only, Validation Error, Offline/Reconnecting, Payment Declined, Camera/Mic Guide, Auto-Refund) + `State 07A` Arabic RTL Mobile & `State 07B` Arabic RTL Desktop (× Light & Dark) | **22 frames** | **6 flows** |
