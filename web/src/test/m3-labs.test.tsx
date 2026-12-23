import React from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { DoctorLabsScreen } from "@/features/doctor/DoctorLabsScreen";
import { PatientLabsScreen } from "@/features/patient/PatientLabsScreen";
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

vi.mock("next/navigation", () => ({
  usePathname: () => "/doctor/labs",
  useRouter: () => ({ push: vi.fn(), replace: vi.fn(), back: vi.fn() }),
}));

const stableHeadersCtx = () => ({
  accessToken: "tok",
  locale: "en" as const,
  clinicId: "01900000-0000-7000-8000-000000000001",
});
const stableApplyAuth = vi.fn();

vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    accessToken: "tok",
    user: {
      id: "u1",
      role: "Doctor",
      full_name: "Dr. Omar Hassan",
      patient_id: "01900000-0000-7000-8000-000000000099",
      clinic_ids: ["01900000-0000-7000-8000-000000000001"],
    },
    isHydrating: false,
    activeClinicId: "01900000-0000-7000-8000-000000000001",
    activePatientProfileId: "01900000-0000-7000-8000-000000000099",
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

describe("M3-S4 Lab Orders, Abnormal Review Queue & Patient Results", () => {
  beforeEach(() => {
    mockApiRequest.mockReset();
  });

  it("SCR-034 loads lab queue, inspects biomarkers, filters abnormal, and signs off results", async () => {
    const order = {
      id: "ord-1",
      encounter_id: "enc-1",
      patient_id: "pat-1",
      doctor_id: "doc-1",
      order_number: "LAB-2026-0001",
      order_category: "Laboratory",
      test_code: "24331-1",
      test_name: "Lipid Panel",
      priority: "Urgent",
      status: "ResultReceived",
      clinical_indication: "Cholesterol follow-up",
      fasting_required: true,
      external_lab_name: "Al-Borg Lab",
      sample_collected_at: "2026-12-20T08:00:00Z",
      result_received_at: "2026-12-20T12:00:00Z",
      reviewed_at: null,
      has_abnormal_results: true,
    };

    mockApiRequest.mockImplementation(async (path: string, opts?: { method?: string }) => {
      if (path.startsWith("/lab-orders?")) {
        return { data: { data: [order], meta: { has_more: false, next_cursor: null } } };
      }
      if (path.startsWith("/doctors/me/patients")) {
        return { data: { data: [{ id: "pat-1", first_name: "Nora", last_name: "Al-Otaibi" }] } };
      }
      if (path === "/lab-orders/ord-1/results") {
        return {
          data: {
            data: [
              {
                id: "res-1",
                lab_order_id: "ord-1",
                attachment_id: null,
                biomarker_code: "2089-1",
                biomarker_name: "LDL Cholesterol",
                value_numeric: 146,
                value_text: null,
                unit: "mg/dL",
                reference_range_low: 0,
                reference_range_high: 100,
                reference_range_text: "< 100 mg/dL",
                abnormal_flag: "High",
                is_abnormal: true,
                extracted_by_ai_ocr: true,
                ocr_confidence: 0.96,
                observed_at: "2026-12-20T12:00:00Z",
              },
            ],
          },
        };
      }
      if (path === "/lab-orders/ord-1/review" && opts?.method === "POST") {
        return { data: { ...order, status: "ReviewedByDoctor", reviewed_at: "2026-12-20T14:00:00Z" } };
      }
      return { data: {} };
    });

    renderWithProviders(<DoctorLabsScreen />);

    expect(await screen.findByText(/Nora Al-Otaibi · Lipid Panel/i)).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: /View Results/i }));
    expect(await screen.findByText(/LDL Cholesterol/i)).toBeTruthy();
    expect(screen.getByText(/Auto-read from report/i)).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: /Sign & Release/i }));
    fireEvent.click(await screen.findByRole("button", { name: /Confirm Release/i }));

    await waitFor(() => {
      expect(mockApiRequest).toHaveBeenCalledWith(
        "/lab-orders/ord-1/review",
        expect.objectContaining({ method: "POST" }),
      );
    });
  });

  it("SCR-023 renders live visual range bars, biomarker table, and uploads external lab PDF", async () => {
    mockApiRequest.mockImplementation(async (path: string, opts?: { method?: string }) => {
      if (path.includes("/patients/") && path.includes("/lab-orders")) {
        return {
          data: {
            data: [
              {
                id: "ord-10",
                encounter_id: "enc-1",
                patient_id: "01900000-0000-7000-8000-000000000099",
                doctor_id: "doc-1",
                order_number: "LAB-2026-0010",
                order_category: "Laboratory",
                test_code: "4548-4",
                test_name: "Metabolic Panel",
                priority: "Routine",
                status: "ReviewedByDoctor",
                clinical_indication: null,
                fasting_required: true,
                external_lab_name: "Central Lab",
                sample_collected_at: "2026-12-20T08:00:00Z",
                result_received_at: "2026-12-20T10:00:00Z",
                reviewed_at: "2026-12-20T11:00:00Z",
                has_abnormal_results: false,
              },
            ],
            meta: { has_more: false, next_cursor: null },
          },
        };
      }
      if (path === "/lab-orders/ord-10/results") {
        return {
          data: {
            data: [
              {
                id: "r-10",
                lab_order_id: "ord-10",
                attachment_id: null,
                biomarker_code: "4548-4",
                biomarker_name: "Hemoglobin A1c",
                value_numeric: 5.4,
                value_text: null,
                unit: "%",
                reference_range_low: 4.0,
                reference_range_high: 5.6,
                reference_range_text: "4.0 – 5.6 %",
                abnormal_flag: "Normal",
                is_abnormal: false,
                extracted_by_ai_ocr: false,
                ocr_confidence: null,
                observed_at: "2026-12-20T10:00:00Z",
              },
            ],
          },
        };
      }
      if (path === "/attachments/presign-upload" && opts?.method === "POST") {
        return { data: { attachment_id: "att-1", storage_key: "quarantine/att-1.pdf", upload_url: "https://example.local/put", expires_at: "2026-12-20T12:00:00Z", required_headers: {} } };
      }
      if (path === "/attachments/att-1/confirm-upload" && opts?.method === "POST") {
        return { data: { id: "att-1", scan_status: "PendingScan", ocr_status: "Pending" } };
      }
      if (path.includes("/external-lab-uploads") && opts?.method === "POST") {
        return { data: { id: "att-1", scan_status: "PendingScan", ocr_status: "Pending" } };
      }
      return { data: {} };
    });

    renderWithProviders(<PatientLabsScreen />);

    expect(await screen.findByText(/Metabolic Panel \(LAB-2026-0010\)/i)).toBeTruthy();
    expect(await screen.findByRole("img", { name: /Hemoglobin A1c: 5.4 %/i })).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: /Upload External Report/i }));
    const fileInput = document.querySelector('input[type="file"]') as HTMLInputElement;
    const pdf = new File(["%PDF-1.4"], "external.pdf", { type: "application/pdf" });
    fireEvent.change(fileInput, { target: { files: [pdf] } });
    fireEvent.click(screen.getByRole("button", { name: /Upload & Read Report/i }));

    await waitFor(() => {
      expect(mockApiRequest).toHaveBeenCalledWith(
        "/patients/01900000-0000-7000-8000-000000000099/external-lab-uploads",
        expect.objectContaining({ method: "POST" }),
      );
    });
  });
});
