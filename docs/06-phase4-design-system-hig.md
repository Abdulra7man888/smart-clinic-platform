# Phase 4A: Apple HIG Visual Design System & UI/UX Specification — Version 3.2 (Locked & Verified)

**Project:** Smart Clinic & Telemedicine Platform  
**Status:** Locked & Approved Baseline (December 21, 2026)  
**Companion Spec:** [06b-phase4-design-system-m3.md](06b-phase4-design-system-m3.md) (Material Design 3 — Android, Tablet & Desktop Web/Windows)  
**Canonical Clinic Brand:** **Al-Shifa Medical Group** (*Riyadh Main Clinic*, *Riyadh North Branch*, *Jeddah Virtual Hub*)  
**Design Language:** **Apple Human Interface Guidelines (iOS 26 / iPadOS 26 / macOS 26)** — **100% Optical Liquid Glass** over an Ambient Clinical Refraction Mesh, with **Apple Clinical Teal** accent — Native **Light** & **Dark** Variable Modes  
**Target Figma File:** `Smart Clinic & Telemedicine Platform — Phase 4 Design System & UI` (`https://www.figma.com/design/Ko0wu6kdwAbY4UgaXNKMTZ`)  
**Screen Scope:** All **63 canonical screens** (`SCR-001`–`SCR-062` + `SCR-037B` Standard & Emergency Access) + Auth Step-1/State screens (`SCR-002A`, `SCR-003A`, `SCR-005B`, `SCR-007B`) + **43 functional Apple Liquid Glass Modals/Sheets & Desktop Chrome Overlays** (including `Sheet — Join Waitlist`) + **10 Global UI States** (`01–06`, `08–10`, plus `07A`/`07B` Mirrored Arabic RTL in `Cairo`) across **iPhone (`393×852`)**, **iPadOS (`1024×768` — full 18/18 Patient Portal + 3 Nurse Bedside)**, and **macOS Desktop App (`1440×900`)**, in both **Light** & **Dark** modes (**334 screen/overlay/state frames** total across Pages 03–09), wired with **1,500+ interactive Figma prototype links** across **34 Light/Dark prototype flows** (0 broken links, 0 cross-mode leaks).

> **Canvas Spec Header Convention:** In Figma, every screen frame includes a slim `22–24pt` `SCR-xxx` spec label band stacked directly above the rounded device bezel (producing outer wrapper heights of `874`, `792`, and `924` around exact `852`, `768`, and `900` viewports) to preserve engineering traceability during reviews.

---

## 1. Research-Backed UX Principles & 100% Liquid Glass Architecture

1. **100% Optical Liquid Glass Across Every Surface (Light & Dark):**
   - **Monochromatic Clinical Teal Refraction Mesh:** Every viewport renders soft diffused tonal variations of Al-Shifa Clinical Teal (`mesh/orbTeal`, `mesh/orbSky`, `mesh/orbIris`) behind translucent glass layers so every card, sidebar, toolbar, input well, tab bar, and modal visibly refracts depth without competing with clinical alert colors.
   - **True Glass Physics:** All 4 effect styles (`HIG / Liquid Glass Floating`, `HIG / Liquid Glass Subtle`, `HIG / Card Elevation`, `HIG / Modal Sheet`) combine `BACKGROUND_BLUR` + specular top-edge `INNER_SHADOW` rim lighting + soft ambient `DROP_SHADOW` + `1pt` luminous `glass/border` stroke while preserving WCAG AA/AAA text legibility.
2. **Domain-Specific Clinical & Operational Interfaces:**
   - **Authentication (`SCR-001`–`003`):** `Sign In` with inline password reveal, adjacent `Forgot password?`, compact Face ID glass circle, and Apple/Google SSO capsules; focused `Verify Phone` with 6 OTP cells; `New Password` with visual 4-segment strength meter.
   - **Immersive Telemedicine Video (`SCR-017` Mobile/iPadOS/macOS & `SCR-031` Doctor Split-Workspace):** Adaptive media stages (`bg/mediaStage`), glowing speaker halo, floating PiP self-view, FaceTime-grade Liquid Glass circular call docks, explicit **Audio-Only**, **Record (2-Party)**, **Share Screen**, **Invite +**, and **Abort (Tech Fail)** controls, and 50/50 split charting (`Visit Note`, `Orders`, `History`, `Chat`).
   - **Clinical & Operational Visual Tools:** 7-day Doctor Availability Grid (`SCR-029`), Biomarker Reference-Range Bars (`SCR-023`, `SCR-034`), 3-Column Nurse Triage Kanban (`SCR-041`), Bedside iPadOS Vitals Grid (`SCR-042`), Multi-Doctor Time-Grid Calendar (`SCR-044`), Visual 4-Room Clinic Board (`SCR-046`), Financial Ledger & Receipt Preview (`SCR-049`), Monthly Consultations & VAT/Payout Charts (`SCR-039`, `SCR-053`), and Digital Signature Pad (`SCR-040`).
3. **Human Clinical Language & Canonical Glossary Compliance:**
   - Verified zero developer/SRS jargon across all screens (`Partially Paid` instead of `PartiallyPaid`, `DOCTOR / SOURCE` instead of non-canonical `PROVIDER`, human labels for Emergency Access, My Patients, and clinical severities).
   - **Natural Arabic RTL (`Cairo`):** Right-docked macOS Liquid Glass sidebar with `EN | العربية` top toggle and doctor profile footer (`د. عمر حسن`), mirrored tab bar (`الرئيسية` rightmost), directional chevrons, and natural clinical phrasing (*تأكيد الحضور وفحص الكاميرا*, *وصفتان جاهزتان للصرف*, *حساسية شديدة مسجلة*).

---

## 2. Design Tokens (Verified Figma Variables & Styles)

### 2.1 Variable Collections (4 Collections · 106 Variables)
- **`Primitives`** (`VariableCollectionId:117:2` — `Value` mode): **49** raw Apple system & clinical teal color primitives.
- **`Colors`** (`VariableCollectionId:117:51` — `Light` & `Dark` modes): **41** semantic variables aliasing to `Primitives` with explicit scopes and `WEB` (`var(--hig-*)`) / `iOS` (`Color.*`) code syntax.
- **`Spacing`** (`VariableCollectionId:117:85` — `Value` mode): **10** tokens (`2, 4, 8, 12, 16, 20, 24, 32, 44-tap, 48` pt).
- **`Radius`** (`VariableCollectionId:117:96` — `Value` mode): **6** squircle radius tokens (`8, 12, 16, 20-card, 28-sheet, 999-pill` pt).

### 2.2 Core Semantic Color Tokens (`Colors`)

| Token Name | Light Mode | Dark Mode (OLED) | Usage |
| --- | --- | --- | --- |
| `bg/groupedPrimary` | `#F2F2F7` | `#000000` | Primary grouped app canvas (`systemGroupedBackground`) |
| `bg/groupedSecondary` | `#FFFFFF` | `#1C1C1E` | Elevated cards, inset grouped list cells, modal sheets |
| `bg/groupedTertiary` | `#F2F2F7` | `#2C2C2E` | Nested metric tiles, lab range cards, QR frames |
| `bg/sidebar` | `#EBEBF0` | `#141416` | macOS / iPadOS vibrant navigation sidebar |
| `bg/mediaStage` | `#E8F2F3` | `#0B0B0D` | Adaptive Light & Dark telemedicine media stage |
| `glass/surface` | `#FFFFFF` (78%) | `#1C1C1E` (78%) | Liquid Glass floating tab bars & nav pills (+ blur) |
| `glass/surfaceChrome` | `#F9F9FB` (84%) | `#1C1C1E` (84%) | Liquid Glass macOS floating toolbar |
| `glass/pillActive` | `#FFFFFF` (96%) | `#3A3A3C` (94%) | Active selected capsule inside tab bar / segmented control |
| `glass/control` | `#787880` (12%) | `#787880` (28%) | System fill for search fields, tracks, glass icon buttons |
| `glass/border` | `#FFFFFF` (72%) | `#FFFFFF` (14%) | Specular Liquid Glass 1pt highlight rim |
| `glass/mediaControl` | `#FFFFFF` (88%) | `#FFFFFF` (18%) | Frosted Liquid Glass controls on telemedicine stages |
| `label/primary` / `secondary` / `tertiary` | `#000000` / `#6C6C70` / `#8E8E93` | `#FFFFFF` / `#98989F` / `#636366` | Primary headings, metadata, hints/chevrons |
| `label/onTint` | `#FFFFFF` | `#FFFFFF` | Labels on filled buttons, colored icons & media stages |
| `separator/default` | `#C6C6C8` | `#38383A` | 0.5pt inset grouped list hairlines |
| `accent/teal` / `tealFill` / `tealTint` | `#007A78` / `#007A78` / `#E0F5F4` | `#40C8C0` / `#0A8480` / `#0D3837` | Clinical brand accent, primary CTAs, active nav highlights |
| `system/blue` / `blueTint` | `#007AFF` / `#E5F1FF` | `#0A84FF` / `#0A2742` | Schedules, prescriptions, informational pills |
| `system/green` / `greenTint` | `#248A3D` / `#E3F8E9` | `#30D158` / `#0D3319` | Verified licenses/insurance, toggles, completed/paid states |
| `system/orange` / `orangeTint` | `#C96A00` / `#FFF2DF` | `#FF9F0A` / `#3D2605` | Abnormal labs, expiring licenses, 409/offline warnings |
| `system/red` / `redTint` | `#D70015` / `#FFE8EA` | `#FF453A` / `#421015` | **Clinical Safety Critical**: Allergy Alerts, Break-Glass, Revoked, End Call |
| `system/indigo` / `indigoTint` | `#5856D6` / `#ECEBFF` | `#5E5CE6` / `#1E1D47` | Subscriptions, async messaging, security/MFA |
| `system/pink` / `pinkTint` | `#FF2D55` / `#FFE5EC` | `#FF375F` / `#40101D` | Vitals, heart & care plan badges |

### 2.3 Apple HIG Dynamic Type Text Styles (15 Bound Styles)
- `HIG / Large Title` (`SF Pro Bold 34`) · `HIG / Title 1` (`28`) · `HIG / Title 2` (`22`) · `HIG / Title 3` (`Semibold 20`)
- `HIG / Metric Rounded` (`SF Pro Rounded Bold 28`) — Clinical vitals, OTP digits & balance metrics
- `HIG / Headline` (`Semibold 17`) · `HIG / Body` (`Regular 17`) · `HIG / Callout` (`16`) · `HIG / Subheadline` (`15`)
- `HIG / Footnote` (`13`) · `HIG / Section Header` (`Semibold 13`) · `HIG / Caption 1` (`Medium 12`) · `HIG / Caption 2` (`Semibold 11`)
- `HIG / Arabic Title` (`Cairo Bold 24`) · `HIG / Arabic Body` (`Cairo Regular 15`)

### 2.4 Apple HIG Effect Styles (4 Bound Styles)
- `HIG / Liquid Glass Floating` (`BACKGROUND_BLUR` + dual `INNER_SHADOW` + dual `DROP_SHADOW`)
- `HIG / Liquid Glass Subtle` (`BACKGROUND_BLUR` + `INNER_SHADOW` + `DROP_SHADOW`)
- `HIG / Card Elevation` (`BACKGROUND_BLUR` + `INNER_SHADOW` + dual `DROP_SHADOW`)
- `HIG / Modal Sheet` (`BACKGROUND_BLUR` + `INNER_SHADOW` + `DROP_SHADOW`)

---

## 3. Verified Figma File Page Inventory (9 Pages · 334 Screen/Overlay Frames · 34 Flows)

| Page # | Page Name | Contents (Light + Dark Modes) | Frame Count | Flows |
| --- | --- | --- | --- | --- |
| **01** | `01 — Foundations & Tokens` | Apple HIG Foundations Showcase Boards (Light & Dark), 49 Primitives, 41 Colors, 10 Spacing, 6 Radius, 15 Text Styles, 4 Effect Styles | 2 boards | — |
| **02** | `02 — Component Library` | **14 reusable components & variant sets** (`HIG / iOS Status Bar`, `HIG / Home Indicator`, `HIG / Button [10]`, `HIG / Status Pill [6]`, `HIG / Search Field`, `HIG / Segmented Control`, `HIG / Toggle Switch [2]`, `HIG / Inset List Row [3]`, `HIG / Clinical Safety Banner [3]`, `HIG / iOS Floating Tab Bar`, `HIG / iOS Floating Tab Bar RTL`, `HIG / Sheet Header`, `HIG / macOS Floating Toolbar`, `HIG / macOS Window Sidebar [6]`) + Dark Mode Showcase | 14 components + Dark showcase | — |
| **03** | `03 — Shared & Auth (SCR-001–009)` | All 9 auth/public/settings screens + 4 sub-screens (`002A`, `003A`, `005B`, `007B`) + 12 Apple Modal Sheets & Desktop Popovers/Drawers (× Light & Dark) | **50 frames** | **8 flows** |
| **04** | `04 — Patient Portal (SCR-010–027)` | All **18/18** screens on **iPhone (`393px`)** + 10 Liquid Glass Sheets (incl. `Sheet — Join Waitlist`), **18/18** screens on **macOS Desktop App (`1440px`)**, and **18/18** screens on **iPadOS Tablet (`1024px`)** (× Light & Dark) | **128 frames** | **6 flows** |
| **05** | `05 — Doctor Console (SCR-028–040)` | All 15 Desktop screens (`SCR-028–040` + `037B` Standard & Active Emergency Chart) + 7 Clinical Modals + 6 Doctor Companion iPhone screens (`028, 030, 031, 033, 034, 037B`) (× Light & Dark) | **56 frames** | **4 flows** |
| **06** | `06 — Nurse & Receptionist (SCR-041–048)` | All 8 Desktop screens (`SCR-041–048`) + 4 Operational Modals + 3 Nurse Bedside iPadOS (`1024px`) screens (`041–043`) (× Light & Dark) | **30 frames** | **6 flows** |
| **07** | `07 — Billing Specialist (SCR-049–054)` | All 6 Billing/Insurance/ZATCA screens (`SCR-049–054`) + 4 Billing Modals (× Light & Dark) | **20 frames** | **2 flows** |
| **08** | `08 — Admin Governance (SCR-055–062)` | All 8 Governance/RBAC/Audit/Emergency screens (`SCR-055–062`) + 6 Governance Modals (× Light & Dark) | **28 frames** | **2 flows** |
| **09** | `09 — Global States & Arabic RTL` | States `01–06`, `08–10` (Loading, Empty, 409 Slot Taken, Audio-Only, Validation Error, Offline/Reconnecting, Payment Declined, Camera/Mic Guide, Auto-Refund) + `State 07A` Arabic RTL Mobile & `State 07B` Arabic RTL Desktop (× Light & Dark) | **22 frames** | **6 flows** |
