import React from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { DoctorPrescriptionsScreen } from "@/features/doctor/DoctorPrescriptionsScreen";
import { PatientPrescriptionsScreen } from "@/features/patient/PatientPrescriptionsScreen";
import { VerifyRxScreen } from "@/features/public/VerifyRxScreen";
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
  usePathname: () => "/doctor/prescriptions",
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

describe("M3-S3 E-Prescriptions, Safety Checks & Public Verification Portal", () => {
  beforeEach(() => {
    mockApiRequest.mockReset();
  });

  it("SCR-033 searches formulary, surfaces high-severity allergy alert, requires override, and signs", async () => {
    mockApiRequest
      .mockResolvedValueOnce({
        data: { data: [{ id: "p1", mrn: "MRN-1001", first_name: "Sara", last_name: "Al-Mansour" }] },
      })
      .mockResolvedValueOnce({
        data: {
          allergies: [{ id: "al1", allergen_name: "Penicillin", status: "Active", severity: "Severe" }],
          encounters: [{ id: "enc-1", encounter_number: "ENC-1001", encounter_type: "LiveVideo", status: "Open" }],
        },
      })
      .mockResolvedValueOnce({ data: { data: [] } })
      .mockResolvedValueOnce({
        data: {
          data: [
            {
              id: "drug-amox",
              generic_name: "Amoxicillin",
              brand_name: "Amoxil",
              strength: "500 mg",
              dosage_form: "Capsule",
            },
          ],
        },
      })
      .mockResolvedValueOnce({
        data: {
          has_high_severity_alerts: true,
          alerts: [
            {
              alert_type: "DrugAllergy",
              severity: "Severe",
              formulary_drug_id: "drug-amox",
              conflicting_allergen_or_drug: "Penicillin",
              message: "Allergy conflict: Amoxicillin matches documented Penicillin allergy.",
              requires_override_justification: true,
            },
          ],
        },
      })
      .mockResolvedValueOnce({
        data: { id: "rx-1", prescription_number: "RX-2026-1001", status: "Draft", items: [] },
      })
      .mockResolvedValueOnce({
        data: {
          id: "rx-1",
          prescription_number: "RX-2026-1001",
          status: "Signed",
          qr_verification_hash: "qrhash123",
          items: [{ id: "it-1", drug_name_snapshot: "Amoxicillin", strength_snapshot: "500 mg" }],
        },
      });

    renderWithProviders(<DoctorPrescriptionsScreen />);
    await waitFor(() => {
      expect(screen.getByText(/Active Allergies: Penicillin/)).toBeInTheDocument();
    });

    fireEvent.change(screen.getByLabelText(/Search Approved Medication Catalog/i), {
      target: { value: "Amox" },
    });
    await waitFor(() => {
      expect(screen.getByText(/Amoxicillin/)).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: /Amoxicillin/i }));
    await waitFor(() => {
      expect(screen.getByText(/Clinical Safety Alert: Penicillin/)).toBeInTheDocument();
    });

    const signBtn = screen.getByRole("button", { name: /Sign & Generate Code/i });
    expect(signBtn).toBeDisabled();

    fireEvent.change(screen.getByLabelText(/Clinical Override Justification/i), {
      target: { value: "Cleared by immunology desensitization plan" },
    });
    expect(signBtn).not.toBeDisabled();
    fireEvent.click(signBtn);

    await waitFor(() => {
      expect(screen.getByText("RX-2026-1001")).toBeInTheDocument();
    });
  }, 15000);

  it("SCR-022 lists patient prescriptions and routes to selected pharmacy", async () => {
    mockApiRequest
      .mockResolvedValueOnce({
        data: {
          data: [
            {
              id: "rx-2",
              encounter_id: "enc-1",
              patient_id: "01900000-0000-7000-8000-000000000099",
              doctor_id: "doc-1",
              replaces_prescription_id: null,
              prescription_number: "RX-2026-8841",
              status: "Signed",
              qr_verification_hash: "abc999hash",
              signed_at: "2026-12-22T10:00:00Z",
              expires_at: "2027-01-21",
              selected_pharmacy_name: null,
              dispensed_at: null,
              revoked_at: null,
              revocation_reason: null,
              cds_override_logged: false,
              cds_override_reason: null,
              items: [
                {
                  id: "it-2",
                  prescription_id: "rx-2",
                  formulary_drug_id: "d2",
                  drug_name_snapshot: "Atorvastatin",
                  strength_snapshot: "20 mg",
                  dosage_form_snapshot: "Tablet",
                  dosage_instruction: "1 tablet nightly",
                  frequency: "Once daily",
                  duration_days: 30,
                  quantity: 30,
                  refills_allowed: 2,
                  special_instructions: null,
                  cds_alerts_detected: [],
                  cds_override_reason: null,
                },
              ],
            },
          ],
        },
      })
      .mockResolvedValueOnce({
        data: {
          id: "rx-2",
          prescription_number: "RX-2026-8841",
          status: "Signed",
          qr_verification_hash: "abc999hash",
          selected_pharmacy_name: "Al-Nahdi Olaya",
          expires_at: "2027-01-21",
          items: [
            {
              id: "it-2",
              drug_name_snapshot: "Atorvastatin",
              strength_snapshot: "20 mg",
              dosage_instruction: "1 tablet nightly",
              frequency: "Once daily",
              duration_days: 30,
              refills_allowed: 2,
            },
          ],
        },
      });

    renderWithProviders(<PatientPrescriptionsScreen />);
    await waitFor(() => {
      expect(screen.getByText(/Atorvastatin 20 mg/)).toBeInTheDocument();
    });

    await userEvent.click(screen.getByRole("button", { name: /Select Pharmacy/i }));
    fireEvent.change(screen.getByLabelText(/Pharmacy Name & Branch/i), {
      target: { value: "Al-Nahdi Olaya" },
    });
    await userEvent.click(screen.getByRole("button", { name: /Send to Pharmacy/i }));

    await waitFor(() => {
      expect(screen.getByText(/Pharmacy: Al-Nahdi Olaya/)).toBeInTheDocument();
    });
  });

  it("SCR-005 verifies signed and revoked prescriptions via public non-PHI endpoint", async () => {
    mockApiRequest.mockResolvedValueOnce({
      data: {
        prescription_number: "RX-2026-7710",
        status: "Revoked",
        signed_at: "2026-12-22T10:00:00Z",
        expires_at: "2027-01-21",
        dispensed_at: null,
        revoked_at: "2026-12-22T11:00:00Z",
        revocation_reason: "Switched to alternative therapy",
        clinic_name: "Al-Shifa Riyadh",
        doctor_full_name: "Dr. Omar Hassan",
        doctor_license: "SCFHS-14-8821",
        patient_initials: "S.A.",
        item_count: 1,
      },
    });

    renderWithProviders(<VerifyRxScreen qrHash="revokedhash123" />);
    await waitFor(() => {
      expect(screen.getByText(/Prescription Revoked — Do Not Dispense/)).toBeInTheDocument();
    });
    expect(screen.getByText(/Switched to alternative therapy/)).toBeInTheDocument();
    expect(screen.getByText(/Patient initials: S\.A\./)).toBeInTheDocument();
  });
});
