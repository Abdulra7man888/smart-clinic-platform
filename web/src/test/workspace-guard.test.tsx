import React from "react";
import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { I18nProvider } from "@/lib/i18n";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";

const mockUseAuth = vi.fn();

vi.mock("@/lib/auth-context", () => ({
  useAuth: () => mockUseAuth(),
}));

vi.mock("next/link", () => ({
  default: ({ href, children }: { href: string; children: React.ReactNode }) => (
    <a href={href}>{children}</a>
  ),
}));

function renderGuard(requireClinic = false) {
  return render(
    <I18nProvider>
      <WorkspaceGuard requireClinic={requireClinic}>
        <div>Protected Clinical Content</div>
      </WorkspaceGuard>
    </I18nProvider>,
  );
}

describe("WorkspaceGuard", () => {
  it("renders loading skeleton while session hydration is in progress", () => {
    mockUseAuth.mockReturnValue({
      user: null,
      activeClinicId: null,
      isHydrating: true,
    });
    renderGuard();
    expect(screen.getByText(/Restoring secure session\.\.\./)).toBeInTheDocument();
    expect(screen.queryByText("Protected Clinical Content")).not.toBeInTheDocument();
  });

  it("prompts unauthenticated visitors to sign in instead of hanging", () => {
    mockUseAuth.mockReturnValue({
      user: null,
      activeClinicId: null,
      isHydrating: false,
    });
    renderGuard();
    expect(screen.getByText(/Sign in required/)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Go to Sign In" })).toHaveAttribute("href", "/login");
  });

  it("prompts staff to select an active clinic when requireClinic is enabled", () => {
    mockUseAuth.mockReturnValue({
      user: { id: "u1", full_name: "Admin", role: "Admin" },
      activeClinicId: null,
      isHydrating: false,
    });
    renderGuard(true);
    expect(screen.getByText(/Select an active clinic workspace/)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Open Organization Setup" })).toHaveAttribute(
      "href",
      "/admin/organization",
    );
  });

  it("renders protected workspace children when authenticated and clinic-scoped", () => {
    mockUseAuth.mockReturnValue({
      user: { id: "u1", full_name: "Dr. Khalid", role: "Doctor" },
      activeClinicId: "clinic-1",
      isHydrating: false,
    });
    renderGuard(true);
    expect(screen.getByText("Protected Clinical Content")).toBeInTheDocument();
  });
});
