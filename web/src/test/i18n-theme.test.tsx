import React from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { I18N_AR } from "@/lib/i18n-ar";
import { I18N_EN } from "@/lib/i18n-en";
import { I18nProvider } from "@/lib/i18n";
import { ThemeProvider } from "@/lib/theme";
import { AppShell } from "@/ui/AppShell";

const mockUseAuth = vi.fn();

vi.mock("@/lib/auth-context", () => ({
  useAuth: () => mockUseAuth(),
}));

vi.mock("next/navigation", () => ({
  usePathname: () => "/reception/rooms",
  useRouter: () => ({ push: vi.fn() }),
}));

vi.mock("next/link", () => ({
  default: ({
    href,
    children,
    ...rest
  }: {
    href: string;
    children: React.ReactNode;
    [k: string]: unknown;
  }) => (
    <a href={href} {...rest}>
      {children}
    </a>
  ),
}));

describe("EN/AR i18n, RTL & Theme toggles", () => {
  it("maintains 100% EN/AR dictionary key parity with non-empty Arabic strings", () => {
    const enKeys = Object.keys(I18N_EN).sort();
    const arKeys = Object.keys(I18N_AR).sort();
    expect(arKeys).toEqual(enKeys);
    for (const key of enKeys) {
      expect(I18N_AR[key as keyof typeof I18N_AR].trim().length).toBeGreaterThan(0);
    }
  });

  it("toggles EN LTR <-> AR RTL and Light <-> Dark theme via AppShell controls and wires Room Board nav", async () => {
    mockUseAuth.mockReturnValue({
      user: {
        id: "u-rec",
        full_name: "Saud Reception",
        role: "Receptionist",
        clinic_ids: ["c1"],
      },
      activeClinicId: "c1",
      setActiveClinicId: vi.fn(),
      activeBreakGlass: null,
      revokeBreakGlass: vi.fn(),
      logout: vi.fn(),
    });

    const user = userEvent.setup();
    render(
      <I18nProvider>
        <ThemeProvider>
          <AppShell title="Room Board" screenId="SCR-046">
            <div>Board Body</div>
          </AppShell>
        </ThemeProvider>
      </I18nProvider>,
    );

    expect(document.documentElement.dir).toBe("ltr");
    expect(document.documentElement.lang).toBe("en");
    expect(document.documentElement.getAttribute("data-theme")).toBe("light");

    // Receptionist navigation includes Check-In & Rooms (SCR-046, Figma 31:429)
    expect(screen.getByRole("button", { name: "Check-In & Rooms" })).toHaveAttribute(
      "aria-current",
      "page",
    );

    // Toggle to Arabic RTL via top-bar bilingual pill
    await user.click(screen.getByRole("button", { name: "التبديل إلى العربية" }));
    expect(document.documentElement.dir).toBe("rtl");
    expect(document.documentElement.lang).toBe("ar");
    expect(window.localStorage.getItem("sc_locale")).toBe("ar");
    expect(screen.getByText("عيادات الشفاء")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "الحضور والغرف" })).toHaveAttribute(
      "aria-current",
      "page",
    );

    // Toggle Light -> Dark theme via Universal Account Menu (Figma 63:1812)
    await user.click(screen.getByRole("button", { name: "قائمة الحساب" }));
    await user.click(screen.getByRole("switch"));
    expect(document.documentElement.getAttribute("data-theme")).toBe("dark");
    expect(window.localStorage.getItem("sc_theme")).toBe("Dark");
  });
});
