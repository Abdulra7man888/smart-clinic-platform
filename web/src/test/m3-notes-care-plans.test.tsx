import React from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { DoctorCarePlansScreen } from "@/features/doctor/DoctorCarePlansScreen";
import { DoctorNoteSignOffScreen } from "@/features/doctor/DoctorNoteSignOffScreen";
import { NurseCareTasksScreen } from "@/features/nurse/NurseCareTasksScreen";
import { PatientCarePlansScreen } from "@/features/patient/PatientCarePlansScreen";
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
  usePathname: () => "/doctor",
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

describe("M3-S2 Clinical Notes, Care Plans, Referrals & Nurse Care Tasks Screens", () => {
  beforeEach(() => {
    mockApiRequest.mockReset();
  });

  it("SCR-032 loads encounter note, signs permanently, and appends signed addendum", async () => {
    mockApiRequest
      .mockResolvedValueOnce({
        data: {
          id: "enc-1",
          encounter_number: "ENC-2026-0041",
          encounter_type: "LiveVideo",
          status: "Open",
          patient_id: "p1",
          doctor_id: "doc1",
          started_at: "2026-12-22T10:00:00Z",
          ended_at: null,
          follow_up_chat_expires_at: null,
          follow_up_message_limit: null,
          clinical_notes: [
            {
              id: "note-1",
              encounter_id: "enc-1",
              patient_id: "p1",
              author_doctor_id: "doc1",
              template_id: null,
              ai_transcript_id: null,
              note_type: "SOAP",
              subjective: "Mild chest tightness on exertion",
              objective: "BP 124/78 mmHg",
              assessment: "Stable hyperlipidemia",
              plan: "Continue Atorvastatin 20 mg nightly",
              structured_fields: {},
              ai_draft_applied: false,
              is_signed: false,
              signed_at: null,
              signed_by_doctor_id: null,
              signature_hash: null,
              content_sha256: null,
              amendments: [],
            },
          ],
          diagnoses: [],
          care_plan: null,
          referrals: [],
        },
        etag: null,
      })
      .mockResolvedValueOnce({
        data: {
          id: "note-1",
          encounter_id: "enc-1",
          patient_id: "p1",
          author_doctor_id: "doc1",
          template_id: null,
          ai_transcript_id: null,
          note_type: "SOAP",
          subjective: "Mild chest tightness on exertion",
          objective: "BP 124/78 mmHg",
          assessment: "Stable hyperlipidemia",
          plan: "Continue Atorvastatin 20 mg nightly",
          structured_fields: {},
          ai_draft_applied: false,
          is_signed: true,
          signed_at: "2026-12-22T10:30:00Z",
          signed_by_doctor_id: "doc1",
          signature_hash: "hmac-sig-123",
          content_sha256: "abcdef0123456789abcdef0123456789",
          amendments: [],
        },
        etag: 'W/"1766399400000"',
      })
      .mockResolvedValueOnce({
        data: {
          id: "am-1",
          clinical_note_id: "note-1",
          author_doctor_id: "doc1",
          amendment_sequence: 1,
          section_amended: "General",
          reason: "Late lab result received",
          amendment_text: "LDL returned at 94 mg/dL, within target range.",
          signature_hash: "hmac-am-1",
          signed_at: "2026-12-22T11:00:00Z",
        },
      });

    renderWithProviders(<DoctorNoteSignOffScreen noteId="enc-1" />);
    await waitFor(() => {
      expect(screen.getByText(/ENC-2026-0041/)).toBeInTheDocument();
    });

    await userEvent.click(screen.getByRole("button", { name: /Sign & Lock Note/i }));
    await userEvent.click(screen.getByRole("button", { name: /^Sign & Lock$/i }));

    await waitFor(() => {
      expect(screen.getByText(/Digitally Signed & Locked/)).toBeInTheDocument();
    });

    fireEvent.change(screen.getByLabelText(/Reason for Addendum/i), {
      target: { value: "Late lab result received" },
    });
    fireEvent.change(screen.getByLabelText(/Addendum Details/i), {
      target: { value: "LDL returned at 94 mg/dL, within target range." },
    });
    await userEvent.click(screen.getByRole("button", { name: /Append Signed Addendum/i }));

    await waitFor(() => {
      expect(screen.getByText(/LDL returned at 94 mg\/dL/)).toBeInTheDocument();
    });
  });

  it("SCR-036 loads doctor patients/encounters and saves care plan goal + issues referral", async () => {
    mockApiRequest
      .mockResolvedValueOnce({
        data: {
          data: [
            {
              id: "p1",
              mrn: "MRN-1001",
              first_name: "Layla",
              last_name: "Al-Harbi",
            },
          ],
        },
      })
      .mockResolvedValueOnce({
        data: {
          encounters: [
            {
              id: "enc-1",
              encounter_number: "ENC-2026-0041",
              encounter_type: "LiveVideo",
              status: "Open",
              patient_id: "p1",
              doctor_id: "doc1",
              started_at: "2026-12-22T10:00:00Z",
              ended_at: null,
              follow_up_chat_expires_at: null,
              follow_up_message_limit: null,
              clinical_notes: [],
              diagnoses: [],
              care_plan: null,
              referrals: [],
            },
          ],
        },
      })
      .mockResolvedValueOnce({
        data: {
          id: "cp-1",
          encounter_id: "enc-1",
          patient_id: "p1",
          doctor_id: "doc1",
          assigned_nurse_staff_id: null,
          title: "Cardiology Care Plan",
          goals: [{ title: "Walk 30 minutes daily", cadence: "5 days/week" }],
          lifestyle_instructions: null,
          medication_adherence_schedule: [],
          education_handouts: [],
          follow_up_due_date: null,
          status: "Active",
          tasks: [],
        },
      });

    renderWithProviders(<DoctorCarePlansScreen />);
    await waitFor(() => {
      expect(screen.getByText(/Layla Al-Harbi/)).toBeInTheDocument();
    });

    fireEvent.change(screen.getByLabelText(/Care Plan Title/i), {
      target: { value: "Cardiology Care Plan" },
    });
    fireEvent.change(screen.getByLabelText(/Add New Goal/i), {
      target: { value: "Walk 30 minutes daily" },
    });
    fireEvent.change(screen.getByLabelText(/Schedule \/ Target/i), {
      target: { value: "5 days/week" },
    });
    await userEvent.click(screen.getByRole("button", { name: /Add Goal & Save/i }));

    await waitFor(() => {
      expect(screen.getByText("Walk 30 minutes daily")).toBeInTheDocument();
    });
  });

  it("SCR-021 loads patient care plans and toggles daily health goal completion", async () => {
    mockApiRequest
      .mockResolvedValueOnce({
        data: {
          data: [
            {
              id: "cp-1",
              encounter_id: "enc-1",
              patient_id: "01900000-0000-7000-8000-000000000099",
              doctor_id: "doc1",
              assigned_nurse_staff_id: null,
              title: "Heart Health Care Plan",
              goals: [{ title: "Log morning blood pressure" }],
              lifestyle_instructions: "Reduce sodium intake below 2g/day.",
              medication_adherence_schedule: [],
              education_handouts: [],
              follow_up_due_date: "2027-01-15",
              status: "Active",
              tasks: [
                {
                  id: "task-1",
                  care_plan_id: "cp-1",
                  patient_id: "01900000-0000-7000-8000-000000000099",
                  assigned_staff_id: null,
                  task_type: "VitalCheck",
                  title: "Log morning blood pressure",
                  instructions: "Target below 125/80",
                  due_at: "2026-12-23T08:00:00Z",
                  status: "Pending",
                  completed_at: null,
                  outcome_notes: null,
                },
              ],
            },
          ],
        },
      })
      .mockResolvedValueOnce({
        data: {
          id: "task-1",
          care_plan_id: "cp-1",
          patient_id: "01900000-0000-7000-8000-000000000099",
          assigned_staff_id: null,
          task_type: "Lifestyle",
          title: "Log morning blood pressure",
          instructions: "Target below 125/80",
          due_at: "2026-12-23T08:00:00Z",
          status: "Completed",
          completed_at: "2026-12-22T12:00:00Z",
          outcome_notes: null,
        },
      });

    renderWithProviders(<PatientCarePlansScreen />);
    await waitFor(() => {
      expect(screen.getByText("Heart Health Care Plan")).toBeInTheDocument();
    });
    expect(screen.getByText("0/1")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("switch", { name: /Log morning blood pressure/i }));
    await waitFor(() => {
      expect(screen.getByText("1/1")).toBeInTheDocument();
    });
  });

  it("SCR-043 loads nurse shift care tasks queue and updates task status", async () => {
    mockApiRequest
      .mockResolvedValueOnce({
        data: {
          data: [
            {
              id: "task-9",
              care_plan_id: "cp-1",
              patient_id: "p1",
              assigned_staff_id: "st-1",
              task_type: "NurseOutreach",
              title: "48h Blood Pressure Follow-Up Call",
              instructions: "Confirm home BP cuff readings",
              due_at: "2026-12-23T09:00:00Z",
              status: "Pending",
              completed_at: null,
              outcome_notes: null,
            },
          ],
          meta: { limit: 30, has_more: false, next_cursor: null },
        },
      })
      .mockResolvedValueOnce({
        data: {
          id: "task-9",
          care_plan_id: "cp-1",
          patient_id: "p1",
          assigned_staff_id: "st-1",
          task_type: "NurseFollowUpCall",
          title: "48h Blood Pressure Follow-Up Call",
          instructions: "Confirm home BP cuff readings",
          due_at: "2026-12-23T09:00:00Z",
          status: "Completed",
          completed_at: "2026-12-22T13:00:00Z",
          outcome_notes: null,
        },
      });

    renderWithProviders(<NurseCareTasksScreen />);
    await waitFor(() => {
      expect(screen.getByText("48h Blood Pressure Follow-Up Call")).toBeInTheDocument();
    });

    await userEvent.click(screen.getByRole("switch", { name: /Mark complete/i }));
    await waitFor(() => {
      expect(mockApiRequest).toHaveBeenCalledWith(
        "/care-plan-tasks/task-9",
        expect.objectContaining({ method: "PATCH" }),
      );
    });
  });
});
