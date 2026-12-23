import React from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AdminAuditLogsScreen } from "@/features/admin/AdminAuditLogsScreen";
import { AdminBreakGlassReviewScreen } from "@/features/admin/AdminBreakGlassReviewScreen";
import { AdminOverviewScreen } from "@/features/admin/AdminOverviewScreen";
import { I18nProvider } from "@/lib/i18n";
import { ThemeProvider } from "@/lib/theme";
import { ToastProvider } from "@/lib/toast";

const mockApiRequest = vi.fn();

vi.mock("@/lib/api-client", async () => {
  const actual = await vi.importActual<typeof import("@/lib/api-client")>("@/lib/api-client");
  return {
    ...actual,
    apiRequest: (...args: unknown[]) => mockApiRequest(...args),
  };
});

vi.mock("@/lib/ws-client", () => ({
  useClinicRealtime: () => ({ status: "connected" }),
}));

vi.mock("next/navigation", () => ({
  usePathname: () => "/admin",
  useRouter: () => ({ push: vi.fn(), replace: vi.fn(), back: vi.fn() }),
}));

const stableHeadersCtx = () => ({
  accessToken: "admin-tok",
  locale: "en" as const,
  clinicId: "01900000-0000-7000-8000-000000000001",
});
const stableApplyAuth = vi.fn();

vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    accessToken: "admin-tok",
    user: {
      id: "admin-1",
      role: "Admin",
      full_name: "Layla Al-Harbi",
      patient_id: null,
      clinic_ids: ["01900000-0000-7000-8000-000000000001"],
    },
    isHydrating: false,
    activeClinicId: "01900000-0000-7000-8000-000000000001",
    activePatientProfileId: null,
    activeBreakGlass: null,
    setActiveBreakGlass: vi.fn(),
    revokeBreakGlass: vi.fn().mockResolvedValue(undefined),
    headersCtx: stableHeadersCtx,
    applyAuthResponse: stableApplyAuth,
    logout: vi.fn(),
  }),
}));

function renderWithProviders(ui: React.ReactElement) {
  return render(
    <ThemeProvider>
      <I18nProvider>
        <ToastProvider>{ui}</ToastProvider>
      </I18nProvider>
    </ThemeProvider>,
  );
}

describe("M4-S4 Admin Analytics, Audit Logs, Break-Glass & Privacy Processing", () => {
  beforeEach(() => {
    mockApiRequest.mockReset();
    vi.spyOn(window, "open").mockImplementation(() => null);
  });

  it("SCR-055 renders live clinic KPIs and compliance WS indicator", async () => {
    mockApiRequest.mockImplementation(async (path: string) => {
      if (path.startsWith("/admin/analytics/kpis?")) {
        return {
          data: {
            completed_visits: 42,
            no_show_rate_percent: 4.5,
            total_revenue: 12500,
            currency: "SAR",
            average_wait_minutes: 8.2,
            active_branches_count: 3,
            pending_doctor_verifications: 2,
            pending_break_glass_reviews: 1,
          },
        };
      }
      throw new Error(`Unexpected request: ${path}`);
    });

    renderWithProviders(<AdminOverviewScreen />);

    await waitFor(() => {
      expect(screen.getAllByText("42").length).toBeGreaterThanOrEqual(1);
      expect(screen.getByText("Compliance Alerts Live")).toBeInTheDocument();
      expect(screen.getByText(/No-show rate 4\.5%/)).toBeInTheDocument();
    });
  });

  it("SCR-060 searches immutable audit logs and exports CSV report", async () => {
    mockApiRequest.mockImplementation(async (path: string) => {
      if (path.startsWith("/admin/audit-logs?")) {
        return {
          data: {
            data: [
              {
                id: "aud-1",
                created_at: "2026-12-22T10:00:00Z",
                clinic_id: "01900000-0000-7000-8000-000000000001",
                actor_user_id: "dr-1",
                actor_role: "Doctor",
                action: "BreakGlassOverride",
                severity: "Critical",
                target_entity_type: "BreakGlassEvent",
                target_entity_id: "bg-1",
                patient_id: "pat-1",
                ip_address: "10.0.0.1",
                request_id: "req-1",
                http_method: "POST",
                http_path: "/api/v1/compliance/break-glass",
                outcome: "Success",
                metadata: {},
              },
            ],
            meta: { has_more: false, page: 1, per_page: 25, total_items: 1, total_pages: 1 },
          },
        };
      }
      if (path.startsWith("/admin/audit-logs/export?")) {
        return {
          data: {
            download_url: "https://storage.local/audit.csv",
            expires_at: "2026-12-22T10:05:00Z",
            content_type: "text/csv",
          },
        };
      }
      throw new Error(`Unexpected request: ${path}`);
    });

    renderWithProviders(<AdminAuditLogsScreen />);

    await waitFor(() => {
      expect(screen.getByText("BreakGlassOverride · BreakGlassEvent")).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: "CSV" }));

    await waitFor(() => {
      expect(mockApiRequest).toHaveBeenCalledWith(
        expect.stringContaining("/admin/audit-logs/export?"),
        expect.anything(),
      );
    });
  });

  it("SCR-061 inspects Break-Glass trail, approves review, and processes privacy erasure", async () => {
    const bgEvent = {
      id: "bg-1",
      clinic_id: "01900000-0000-7000-8000-000000000001",
      clinician_user_id: "dr-1",
      patient_id: "pat-1",
      audit_log_id: "aud-1",
      audit_log_created_at: "2026-12-22T10:00:00Z",
      clinical_justification: "Emergency chest pain triage review required immediately",
      granted_at: "2026-12-22T10:00:00Z",
      expires_at: "2026-12-22T10:30:00Z",
      revoked_early_at: null,
      admin_review_status: "PendingReview",
      reviewed_by_admin_user_id: null,
      reviewed_at: null,
      admin_review_notes: null,
      access_scope: "ReadOnlyEHR",
    };

    const privReq = {
      id: "pr-1",
      user_id: "u-pat-1",
      patient_id: "pat-1",
      request_type: "RightToErasure",
      status: "Requested",
      export_expires_at: null,
      statutory_retention_note: null,
      requested_at: "2026-12-22T09:00:00Z",
      completed_at: null,
    };

    mockApiRequest.mockImplementation(async (path: string, opts?: { method?: string }) => {
      if (path.startsWith("/admin/break-glass-events?")) {
        return { data: { data: [bgEvent], meta: { limit: 50, has_more: false, next_cursor: null } } };
      }
      if (path.startsWith("/admin/privacy-requests?")) {
        return { data: { data: [privReq], meta: { has_more: false, page: 1, per_page: 50, total_items: 1, total_pages: 1 } } };
      }
      if (path === "/admin/break-glass-events/bg-1") {
        return {
          data: {
            event: bgEvent,
            trigger_audit_log: {
              id: "aud-1",
              created_at: "2026-12-22T10:00:00Z",
              clinic_id: bgEvent.clinic_id,
              actor_user_id: "dr-1",
              actor_role: "Doctor",
              action: "BreakGlassOverride",
              severity: "Critical",
              target_entity_type: "BreakGlassEvent",
              target_entity_id: "bg-1",
              patient_id: "pat-1",
              ip_address: null,
              request_id: null,
              http_method: "POST",
              http_path: "/api/v1/compliance/break-glass",
              outcome: "Success",
              metadata: {},
            },
            session_phi_reads: [],
          },
        };
      }
      if (path === "/compliance/break-glass/bg-1/review" && opts?.method === "POST") {
        return { data: { ...bgEvent, admin_review_status: "ReviewedApproved" } };
      }
      if (path === "/admin/privacy-requests/pr-1/process" && opts?.method === "POST") {
        return { data: { ...privReq, status: "PartiallyRetained" } };
      }
      throw new Error(`Unexpected request: ${path}`);
    });

    renderWithProviders(<AdminBreakGlassReviewScreen />);

    await waitFor(() => {
      expect(screen.getByText(/Emergency chest pain triage review/)).toBeInTheDocument();
      expect(screen.getByText("Account & Personal Data Erasure Request")).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: "Inspect Trail" }));
    await waitFor(() => {
      expect(screen.getByText("0 record reads logged")).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: "Execute Anonymization" }));
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));

    await waitFor(() => {
      expect(mockApiRequest).toHaveBeenCalledWith(
        "/admin/privacy-requests/pr-1/process",
        expect.objectContaining({
          method: "POST",
          body: expect.objectContaining({ decision: "ExecuteAnonymization" }),
        }),
      );
    });
  });
});
