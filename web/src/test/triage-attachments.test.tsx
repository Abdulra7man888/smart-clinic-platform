import React from "react";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  AttachmentUploader,
  computeBmi,
  EMPTY_VITALS_DRAFT,
  evaluateVitalsRedFlags,
  VitalsFields,
} from "@/features/ehr-clinical";

const mockApiRequest = vi.fn();

vi.mock("@/lib/api-client", async () => {
  const actual = await vi.importActual<typeof import("@/lib/api-client")>("@/lib/api-client");
  return {
    ...actual,
    apiRequest: (...args: unknown[]) => mockApiRequest(...args),
  };
});

const stableHeadersCtx = () => ({ accessToken: "tok", locale: "en" as const });
const stableApplyAuthResponse = vi.fn();

vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    headersCtx: stableHeadersCtx,
    applyAuthResponse: stableApplyAuthResponse,
  }),
}));

describe("EHR Triage Vitals & Quarantined Attachments", () => {
  beforeEach(() => {
    mockApiRequest.mockReset();
  });

  it("computes BMI and flags critical clinical vitals in VitalsFields", () => {
    expect(computeBmi(80, 180)).toBe(24.7);
    const alerts = evaluateVitalsRedFlags(
      { ...EMPTY_VITALS_DRAFT, bp_systolic: "190", bp_diastolic: "110", spo2_percent: "88" },
      "Severe",
    );
    expect(alerts.some((a) => a.includes("Hypoxemia"))).toBe(true);
    expect(alerts.some((a) => a.includes("Hypertensive crisis"))).toBe(true);

    render(
      <VitalsFields
        value={{
          ...EMPTY_VITALS_DRAFT,
          bp_systolic: "190",
          bp_diastolic: "110",
          spo2_percent: "88",
          weight_kg: "80",
          height_cm: "180",
        }}
        severity="Severe"
        onChange={vi.fn()}
        labels={{
          bpSystolic: "BP Systolic",
          bpDiastolic: "BP Diastolic",
          heartRate: "Heart Rate",
          temperature: "Temp",
          respRate: "Resp Rate",
          spo2: "SpO2",
          weight: "Weight",
          height: "Height",
          bmiLabel: "BMI",
          redFlagPrefix: "Clinical Red-Flag Alert",
        }}
      />,
    );

    expect(screen.getByText(/BMI: 24\.7/)).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent(/Clinical Red-Flag Alert/);
  });

  it("presigns, confirms quarantined upload, and refreshes ClamAV scan status to Clean", async () => {
    mockApiRequest
      .mockResolvedValueOnce({
        data: {
          attachment_id: "att-1",
          storage_key: "quarantine/c1/att-1/labs.pdf",
          upload_url: "http://localhost:9000/smart-clinic-private/quarantine/c1/att-1/labs.pdf",
          expires_at: "2026-12-22T01:10:00Z",
          required_headers: { "Content-Type": "application/pdf" },
        },
        etag: null,
        breakGlassExpiresAt: null,
      })
      .mockResolvedValueOnce({
        data: {
          id: "att-1",
          patient_id: "pat-1",
          doctor_id: null,
          video_session_id: null,
          encounter_id: null,
          category: "LabReportPDF",
          file_name: "labs.pdf",
          mime_type: "application/pdf",
          file_size_bytes: 2048,
          ocr_status: "Pending",
          ocr_extracted_data: null,
          created_at: "2026-12-22T01:05:00Z",
          scan_status: "PendingScan",
          scanned_at: null,
        },
        etag: null,
        breakGlassExpiresAt: null,
      })
      .mockResolvedValueOnce({
        data: {
          id: "att-1",
          patient_id: "pat-1",
          doctor_id: null,
          video_session_id: null,
          encounter_id: null,
          category: "LabReportPDF",
          file_name: "labs.pdf",
          mime_type: "application/pdf",
          file_size_bytes: 2048,
          ocr_status: "Pending",
          ocr_extracted_data: null,
          created_at: "2026-12-22T01:05:00Z",
          scan_status: "Clean",
          scanned_at: "2026-12-22T01:05:05Z",
        },
        etag: null,
        breakGlassExpiresAt: null,
      });

    vi.stubGlobal("fetch", vi.fn().mockResolvedValue({ ok: true }));

    const user = userEvent.setup();
    render(<AttachmentUploader patientId="pat-1" clinicId="c1" defaultCategory="LabReportPDF" />);

    const input = screen.getByLabelText("Upload clinical attachment");
    const file = new File(["%PDF-1.4 sample"], "labs.pdf", { type: "application/pdf" });
    await user.upload(input, file);

    await waitFor(() => {
      expect(screen.getByText("PendingScan")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Check Scan" }));
    await waitFor(() => {
      expect(screen.getByText("Clean")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Download" })).toBeInTheDocument();
    });

    vi.unstubAllGlobals();
  });
});
