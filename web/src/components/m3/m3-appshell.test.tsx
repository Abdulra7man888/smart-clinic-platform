import { renderToString } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";

/**
 * M3AppShell hook binding. The @/lib/* hooks are mocked to the exact
 * contracts of web/src/lib/theme.tsx, i18n.tsx, auth-context.tsx, so this
 * test also passes against the real implementations.
 */
const mocks = vi.hoisted(() => ({
  auth: {
    user: {
      id: "u1", email: null, phone: null, role: "Doctor",
      full_name: "Dr. Sara", full_name_ar: "د. سارة", avatar_url: null,
      clinic_ids: ["c1", "c2"], is_platform_admin: false,
    },
    isHydrating: false,
    activeClinicId: "c1",
    activeBreakGlass: { id: "bg1", patientId: "p9", expiresAt: "2026-12-22T12:00:00Z" },
    setActiveClinicId: vi.fn(),
    logout: vi.fn(async () => undefined),
    revokeBreakGlass: vi.fn(async () => undefined),
    workspaceHomeForRole: () => "/doctor",
  },
  theme: {
    preference: "Dark", resolvedTheme: "dark",
    setPreference: vi.fn(), toggleTheme: vi.fn(),
  },
  i18n: {
    locale: "ar", dir: "rtl",
    setLocale: vi.fn(), toggleLocale: vi.fn(), t: (k: string) => k,
  },
}));

vi.mock("@/lib/auth-context", () => ({ useAuth: () => mocks.auth }));
vi.mock("@/lib/theme", () => ({ useTheme: () => mocks.theme }));
vi.mock("@/lib/i18n", () => ({ useI18n: () => mocks.i18n }));
vi.mock("next/navigation", () => ({ useRouter: () => ({ push: vi.fn() }) }));

import { M3AppShell, m3NavItemsForRole } from "./M3AppShell";

describe("M3AppShell bound to @/lib hooks", () => {
  it("renders doctor nav, Arabic name, clinic switcher, break-glass banner", () => {
    const html = renderToString(
      <M3AppShell title="Console" clinicLabels={{ c1: "Riyadh", c2: "Jeddah" }}>
        <p>content</p>
      </M3AppShell>,
    );
    expect(html).toContain("الجدول اليومي"); // Doctor nav, Arabic (Figma 31:586)
    expect(html).toContain("د. سارة"); // full_name_ar when locale=ar
    expect(html).toContain("Riyadh"); // clinic switcher options
    expect(html).toContain("Break-Glass"); // critical banner
    expect(html).toContain("p9");
    expect(html).toContain("قائمة الحساب"); // Account menu popover trigger (Figma 63:1812)
    expect(html).toContain("content");
  });

  it("nav items exist for all six roles", () => {
    for (const role of [
      "Patient", "Doctor", "Nurse",
      "Receptionist", "BillingSpecialist", "Admin",
    ] as const) {
      expect(m3NavItemsForRole(role, "en").length).toBeGreaterThanOrEqual(3);
      expect(m3NavItemsForRole(role, "ar")[0].label).not.toBe(
        m3NavItemsForRole(role, "en")[0].label,
      );
    }
  });
});
