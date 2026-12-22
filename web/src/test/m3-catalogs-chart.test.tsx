import React from "react";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AdminCatalogScreen } from "@/features/admin/AdminCatalogScreen";
import { DoctorPatientChartScreen } from "@/features/doctor/DoctorPatientChartScreen";
import { PatientTimelineScreen } from "@/features/patient/PatientTimelineScreen";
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
  usePathname: () => "/doctor/patients",
  useRouter: () => ({ push: vi.fn(), replace: vi.fn(), back: vi.fn() }),
}));

const stableHeadersCtx = () => ({
  accessToken: "tok",
  locale: "en" as const,
  clinicId: "01900000-0000-7000-8000-000000000001",
});
const stableApplyAuth = vi.fn();
const stableSetBg = vi.fn();
const stableRevokeBg = vi.fn().mockResolvedValue(undefined);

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
    setActiveBreakGlass: stableSetBg,
    revokeBreakGlass: stableRevokeBg,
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

describe("M3-S1 Clinical Catalogs, Timeline & Longitudinal Chart Screens", () => {
  beforeEach(() => {
    mockApiRequest.mockReset();
  });

  it("SCR-059 loads live formulary, note templates, and questionnaires", async () => {
    mockApiRequest
      .mockResolvedValueOnce({
        data: {
          data: [
            {
              id: "d1",
              clinic_id: null,
              generic_name: "Atorvastatin",
              brand_name: "Lipitor",
              brand_name_ar: null,
              active_ingredients: ["Atorvastatin"],
              rxnorm_code: "83367",
              atc_code: "C10AA05",
              sfda_code: "SFDA-10482",
              strength: "20 mg",
              dosage_form: "Tablet",
              route: "Oral",
              drug_class: "Statin",
              allergy_cross_reactivity_classes: [],
              is_controlled_substance: false,
              is_active: true,
            },
          ],
          meta: { limit: 50, has_more: false, next_cursor: null },
        },
      })
      .mockResolvedValueOnce({
        data: {
          data: [
            {
              id: "t1",
              clinic_id: null,
              department_id: null,
              name: "Cardiology Follow-Up",
              name_ar: null,
              specialty_code: "CARD",
              template_schema: {},
              default_soap_sections: {},
              is_active: true,
            },
          ],
        },
      })
      .mockResolvedValueOnce({
        data: {
          data: [
            {
              id: "q1",
              clinic_id: null,
              department_id: null,
              name: "Pre-Visit Cardiac Screen",
              name_ar: null,
              version: 2,
              questions_schema: [{ id: "q1", label: "Chest pain?" }],
              is_active: true,
            },
          ],
        },
      });

    renderWithProviders(<AdminCatalogScreen />);
    await waitFor(() => {
      expect(screen.getAllByText(/Atorvastatin 20 mg/).length).toBeGreaterThan(0);
    });

    await userEvent.click(screen.getByText(/Visit Note Templates \(1\)/));
    expect(screen.getAllByText("Cardiology Follow-Up").length).toBeGreaterThan(0);

    await userEvent.click(screen.getByText(/Intake Questionnaires \(1\)/));
    expect(screen.getAllByText("Pre-Visit Cardiac Screen").length).toBeGreaterThan(0);
  });

  it("SCR-020 loads live patient timeline and filters by item_type", async () => {
    mockApiRequest
      .mockResolvedValueOnce({
        data: {
          data: [
            {
              item_type: "Encounter",
              occurred_at: "2026-12-20T10:00:00Z",
              entity_id: "e1",
              summary: "LiveVideo visit (ENC-1001) — Finalized",
              payload: { status: "Finalized" },
            },
          ],
          meta: { limit: 20, has_more: false, next_cursor: null },
        },
      })
      .mockResolvedValueOnce({
        data: {
          data: [
            {
              item_type: "Allergy",
              occurred_at: "2026-12-19T10:00:00Z",
              entity_id: "a1",
              summary: "Penicillin (Severe) — Anaphylaxis",
              payload: { status: "Active" },
            },
          ],
          meta: { limit: 20, has_more: false, next_cursor: null },
        },
      });

    renderWithProviders(<PatientTimelineScreen />);
    await waitFor(() => {
      expect(screen.getByText(/ENC-1001/)).toBeInTheDocument();
    });

    await userEvent.click(screen.getByText("Allergies"));
    await waitFor(() => {
      expect(screen.getByText(/Penicillin \(Severe\)/)).toBeInTheDocument();
    });
  });

  it("SCR-037B renders Break-Glass countdown banner and locks write controls in Read-Only mode", async () => {
    const expiresAt = new Date(Date.now() + 25 * 60 * 1000).toISOString();
    mockApiRequest.mockResolvedValueOnce({
      data: {
        patient: {
          id: "p1",
          mrn: "MRN-9042",
          first_name: "Layla",
          last_name: "Al-Harbi",
          full_name_ar: null,
          date_of_birth: "1990-04-12",
          biological_sex: "Female",
          blood_type: "O+",
          chronic_conditions: [],
          surgical_history: [],
          family_history: [],
          immunizations: [],
        },
        allergies: [
          {
            id: "al1",
            patient_id: "p1",
            allergen_name: "Penicillin",
            allergen_type: "Drug",
            rxnorm_or_atc_code: "J01CA04",
            reaction: "Anaphylaxis",
            severity: "Severe",
            status: "Active",
            onset_date: null,
            verified_by_doctor_id: null,
          },
        ],
        encounters: [],
        active_prescriptions: [],
        recent_lab_orders: [],
        attachments: [],
        is_read_only: true,
        break_glass_banner: {
          break_glass_event_id: "bg-1",
          granted_at: new Date().toISOString(),
          expires_at: expiresAt,
          clinical_justification: "Emergency triage consult for acute chest pain",
        },
      },
    });

    renderWithProviders(<DoctorPatientChartScreen patientId="p1" />);
    await waitFor(() => {
      expect(screen.getByText(/Emergency Read-Only Access/)).toBeInTheDocument();
    });
    expect(screen.getByText(/Emergency triage consult for acute chest pain/)).toBeInTheDocument();
    expect(screen.queryByText("Add Allergy")).not.toBeInTheDocument();
    expect(screen.getByText("Read-Only")).toBeInTheDocument();
  });
});
