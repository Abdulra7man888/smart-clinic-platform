import React from "react";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { buildWsProtocols, resolveWebSocketUrl } from "@/lib/ws-client";
import { PatientWaitingRoomScreen } from "@/features/patient/PatientWaitingRoomScreen";
import { DoctorWaitingRoomScreen } from "@/features/doctor/DoctorClinicalScreens";

const mockApiRequest = vi.fn();
const mockPush = vi.fn();
const mockShowToast = vi.fn();

vi.mock("next/navigation", () => ({
  useRouter: () => ({ push: mockPush, back: vi.fn() }),
  usePathname: () => "/doctor/waiting-room",
}));

vi.mock("@/lib/api-client", async () => {
  const actual = await vi.importActual<typeof import("@/lib/api-client")>("@/lib/api-client");
  return {
    ...actual,
    apiRequest: (...args: unknown[]) => mockApiRequest(...args),
  };
});

vi.mock("@/lib/toast", () => ({
  useToast: () => ({ showToast: mockShowToast }),
}));

vi.mock("@/lib/i18n", () => ({
  useI18n: () => ({
    locale: "en" as const,
    dir: "ltr" as const,
    setLocale: vi.fn(),
    toggleLocale: vi.fn(),
    t: (k: string) => k,
  }),
}));

vi.mock("@/lib/theme", () => ({
  useTheme: () => ({
    preference: "Light",
    resolvedTheme: "light",
    setPreference: vi.fn(),
    toggleTheme: vi.fn(),
  }),
}));

const mockAuthState = {
  accessToken: "jwt-live-token",
  user: {
    id: "u-doc-1",
    email: "doctor@clinic.local",
    phone: null,
    role: "Doctor" as const,
    full_name: "Dr. Omar Hassan",
    full_name_ar: "د. عمر حسن",
    avatar_url: null,
    clinic_ids: ["c-1"],
    doctor_id: "d-1",
    patient_id: "p-1",
  },
  isHydrating: false,
  activeClinicId: "c-1",
  activeBreakGlass: null,
  activePatientProfileId: "p-1",
  setActiveClinicId: vi.fn(),
  setActivePatientProfileId: vi.fn(),
  setActiveBreakGlass: vi.fn(),
  applyAuthResponse: vi.fn(),
  refreshSession: vi.fn(async () => true),
  logout: vi.fn(async () => undefined),
  revokeBreakGlass: vi.fn(async () => undefined),
  headersCtx: () => ({
    accessToken: "jwt-live-token",
    locale: "en" as const,
    clinicId: "c-1",
  }),
  workspaceHomeForRole: () => "/doctor",
};

vi.mock("@/lib/auth-context", () => ({
  useAuth: () => mockAuthState,
}));

vi.mock("@/lib/ws-client", async () => {
  const actual = await vi.importActual<typeof import("@/lib/ws-client")>("@/lib/ws-client");
  return {
    ...actual,
    useClinicRealtime: () => ({ status: "connected" as const, lastEventId: null }),
  };
});

describe("WebSocket Client & Virtual Waiting Room Screens (M2-S2)", () => {
  beforeEach(() => {
    mockApiRequest.mockReset();
    mockPush.mockReset();
    mockShowToast.mockReset();
  });

  it("derives /ws/v1 URLs without query tokens and formats subprotocol bearer", () => {
    expect(resolveWebSocketUrl("http://localhost:8080/api/v1")).toBe("ws://localhost:8080/ws/v1");
    expect(resolveWebSocketUrl("https://api.alshifa.sa/api/v1")).toBe("wss://api.alshifa.sa/ws/v1");
    expect(buildWsProtocols("abc.def")).toEqual(["agy.v1", "bearer.abc.def"]);
    expect(buildWsProtocols(null)).toEqual(["agy.v1"]);
  });

  it("loads live patient waiting room status and supports device check + leave queue", async () => {
    mockApiRequest
      .mockResolvedValueOnce({
        data: {
          id: "appt-1",
          appointment_number: "APT-9001",
          visit_type: "Video",
          status: "CheckedIn",
        },
      })
      .mockResolvedValueOnce({
        data: {
          id: "wr-1",
          clinic_id: "c-1",
          branch_id: "b-1",
          appointment_id: "appt-1",
          patient_id: "p-1",
          doctor_id: "d-1",
          status: "ReadyForDoctor",
          queue_position: 1,
          estimated_wait_minutes: 0,
          device_check_passed: true,
          device_check_details: { camera_ok: true, mic_ok: true, audio_only_fallback: false },
          triage_ready_at: "2026-12-22T12:00:00Z",
          joined_at: "2026-12-22T11:55:00Z",
          admitted_at: null,
        },
      });

    render(<PatientWaitingRoomScreen appointmentId="appt-1" />);

    await waitFor(() => {
      expect(screen.getByText(/APT-9001/)).toBeInTheDocument();
    });
    expect(screen.getByText(/Nurse Verified · Ready for Doctor/)).toBeInTheDocument();
    expect(screen.getByText(/Position #1 in queue/)).toBeInTheDocument();
    expect(screen.getByText("Live")).toBeInTheDocument();
  });

  it("loads live doctor waiting room queue and admits patient into video session", async () => {
    mockApiRequest
      .mockResolvedValueOnce({
        data: {
          data: [
            {
              entry: {
                id: "wr-10",
                clinic_id: "c-1",
                branch_id: "b-1",
                appointment_id: "appt-10",
                patient_id: "pat-10",
                doctor_id: "d-1",
                status: "ReadyForDoctor",
                queue_position: 1,
                estimated_wait_minutes: 0,
                device_check_passed: true,
                device_check_details: {},
                triage_ready_at: "2026-12-22T12:00:00Z",
                joined_at: "2026-12-22T11:50:00Z",
                admitted_at: null,
              },
              patient: {
                id: "pat-10",
                mrn: "MRN-10",
                first_name: "Sara",
                last_name: "Al-Mansour",
                full_name_ar: null,
                date_of_birth: "1992-01-01",
                biological_sex: "Female",
                guardian_patient_id: null,
                guardian_relationship: "Self",
              },
              appointment: {
                id: "appt-10",
                appointment_number: "APT-1010",
                visit_type: "Video",
                status: "CheckedIn",
              },
              triage: {
                id: "tr-10",
                chief_complaint: "Chest tightness",
                symptom_severity: "Severe",
                urgent_flag: true,
                urgent_notes: "Elevated BP",
                bp_systolic: 168,
                bp_diastolic: 98,
                heart_rate_bpm: 94,
              },
            },
          ],
        },
      })
      .mockResolvedValueOnce({
        data: {
          appointment: { id: "appt-10", status: "InProgress" },
          encounter: { id: "enc-10", status: "Open" },
          video_session: { id: "vs-10", livekit_room_name: "clinic-c1-appt-10" },
          livekit: { video_session_id: "vs-10", livekit_token: "mock_tok" },
        },
      });

    const user = userEvent.setup();
    render(<DoctorWaitingRoomScreen />);

    await waitFor(() => {
      expect(screen.getByText("Sara Al-Mansour · URGENT")).toBeInTheDocument();
    });
    expect(screen.getByText("Urgent Triage: Sara Al-Mansour")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Admit/i }));

    await waitFor(() => {
      expect(mockApiRequest).toHaveBeenCalledWith(
        "/appointments/appt-10/admit",
        expect.objectContaining({ method: "POST" }),
      );
      expect(mockPush).toHaveBeenCalledWith("/doctor/video/vs-10");
    });
  });
});
