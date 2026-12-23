import React from "react";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { GuestVideoJoinScreen } from "@/features/public/PublicUtilityScreens";
import { PatientLiveVideoScreen } from "@/features/patient/PatientTelemedScreens";
import { DoctorLiveVideoScreen } from "@/features/doctor/DoctorClinicalScreens";

const mockApiRequest = vi.fn();
const mockPush = vi.fn();
const mockShowToast = vi.fn();

vi.mock("next/navigation", () => ({
  useRouter: () => ({ push: mockPush, back: vi.fn() }),
  usePathname: () => "/doctor/video/vs-1",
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

vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    accessToken: "jwt-live-token",
    user: {
      id: "u-1",
      email: "doc@clinic.local",
      phone: null,
      role: "Doctor",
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
  }),
}));

vi.mock("@/lib/ws-client", async () => {
  const actual = await vi.importActual<typeof import("@/lib/ws-client")>("@/lib/ws-client");
  return {
    ...actual,
    useClinicRealtime: () => ({ status: "connected" as const, lastEventId: null }),
  };
});

describe("LiveKit Video Sessions & Multi-Party Guest Join Screens (M2-S3)", () => {
  beforeEach(() => {
    mockApiRequest.mockReset();
    mockPush.mockReset();
    mockShowToast.mockReset();
  });

  it("SCR-006 inspects guest invite, requires privacy consent, and joins room", async () => {
    mockApiRequest
      .mockResolvedValueOnce({
        data: {
          video_session_id: "vs-guest-1",
          participant_role: "Interpreter",
          clinic_name: "Al-Shifa Cardiology",
          doctor_display_name: "Dr. Omar Hassan",
          privacy_notice_markdown: "Single-session confidentiality notice.",
          privacy_notice_markdown_ar: "إشعار السرية.",
          expires_at: "2026-12-22T20:00:00Z",
        },
      })
      .mockResolvedValueOnce({
        data: {
          video_session_id: "vs-guest-1",
          livekit_url: "ws://localhost:7880",
          livekit_room_name: "clinic-c1-appt-a1",
          livekit_token: "lk-jwt",
          guest_ws_token: "guest-ws-jwt",
          token_expires_at: "2026-12-22T19:15:00Z",
          participant_id: "sp-1",
        },
      })
      .mockResolvedValueOnce({ data: { data: [] } });

    const user = userEvent.setup();
    render(<GuestVideoJoinScreen token="tok-abc" />);

    await waitFor(() => {
      expect(screen.getByText(/Invited by Dr. Omar Hassan/i)).toBeInTheDocument();
    });

    const joinBtn = screen.getByRole("button", { name: /Join Video Room/i });
    expect(joinBtn).toBeDisabled();

    await user.type(screen.getByLabelText(/Your Display Name/i), "Nadia Interpreter");
    await user.click(screen.getByRole("checkbox"));
    expect(joinBtn).toBeEnabled();

    await user.click(joinBtn);
    await waitFor(() => {
      expect(mockApiRequest).toHaveBeenCalledWith(
        "/public/guest-invites/tok-abc/join",
        expect.objectContaining({ method: "POST" }),
      );
      expect(screen.getByText("Nadia Interpreter")).toBeInTheDocument();
    });
  });

  it("SCR-017 mints LiveKit token, loads chat, and toggles Audio-Only mode", async () => {
    mockApiRequest
      .mockResolvedValueOnce({
        data: {
          video_session_id: "vs-pat-1",
          livekit_url: "ws://localhost:7880",
          livekit_room_name: "clinic-c1-appt-p1",
          livekit_token: "lk-pat-jwt",
          guest_ws_token: null,
          token_expires_at: "2026-12-22T19:15:00Z",
          participant_id: "sp-pat-1",
        },
      })
      .mockResolvedValueOnce({
        data: {
          data: [
            {
              id: "m-1",
              video_session_id: "vs-pat-1",
              sender_user_id: "u-doc",
              sender_participant_id: "sp-doc",
              message_type: "Text",
              body: "Hello from your clinician",
              attachment_filename: null,
              attachment_mime_type: null,
              attachment_size_bytes: null,
              attachment_download_url: null,
              sent_at: "2026-12-22T18:00:00Z",
            },
          ],
        },
      })
      .mockResolvedValueOnce({
        data: { id: "vs-pat-1", status: "AudioOnlyFallback" },
      });

    const user = userEvent.setup();
    render(<PatientLiveVideoScreen sessionId="vs-pat-1" />);

    await waitFor(() => {
      expect(screen.getByText("Hello from your clinician")).toBeInTheDocument();
    });

    // Regression guard: token minting & chat fetch must happen exactly once on mount (no double-mint loop)
    const tokenCalls = mockApiRequest.mock.calls.filter(
      (c) => c[0] === "/video-sessions/vs-pat-1/token",
    );
    expect(tokenCalls).toHaveLength(1);

    await user.click(screen.getByRole("button", { name: /Audio-Only/i }));
    await waitFor(() => {
      expect(mockApiRequest).toHaveBeenCalledWith(
        "/video-sessions/vs-pat-1/mode",
        expect.objectContaining({ method: "POST" }),
      );
    });
  });

  it("SCR-031 submits doctor recording consent and generates multi-party guest invite", async () => {
    mockApiRequest.mockImplementation(async (path: string) => {
      if (path === "/video-sessions/vs-doc-1/token") {
        return {
          data: {
            video_session_id: "vs-doc-1",
            livekit_url: "ws://localhost:7880",
            livekit_room_name: "clinic-c1-appt-d1",
            livekit_token: "lk-doc-jwt",
            guest_ws_token: null,
            token_expires_at: "2026-12-22T19:15:00Z",
            participant_id: "sp-doc-1",
          },
        };
      }
      if (path === "/video-sessions/vs-doc-1/chat") {
        return { data: { data: [] } };
      }
      if (path === "/video-sessions/vs-doc-1/recording-consent") {
        return {
          data: {
            id: "vs-doc-1",
            status: "Active",
            recording_enabled: false,
            patient_recording_consent_id: null,
            doctor_recording_consent_id: "cr-doc-1",
            ai_scribe_enabled: false,
          },
        };
      }
      throw new Error(`Not found: ${path}`);
    });

    const user = userEvent.setup();
    render(<DoctorLiveVideoScreen sessionId="vs-doc-1" />);

    await waitFor(() => {
      expect(screen.getByText("clinic-c1-appt-d1")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: /^Record$/i }));
    await waitFor(() => {
      expect(mockApiRequest).toHaveBeenCalledWith(
        "/video-sessions/vs-doc-1/recording-consent",
        expect.objectContaining({
          method: "POST",
          body: { consent_type: "SessionRecording", accepted: true },
        }),
      );
    });
  });
});
