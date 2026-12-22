import { renderToString } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  locale: "en" as "en" | "ar",
  auth: {
    accessToken: "test-jwt",
    user: {
      id: "u-1",
      email: "user@example.com",
      phone: null,
      role: "Patient",
      full_name: "Sara Al-Mansour",
      full_name_ar: "سارة المنصور",
      avatar_url: null,
      clinic_ids: ["c-1"],
      is_platform_admin: false,
      patient_id: "p-1",
      doctor_id: "d-1",
    },
    isHydrating: false,
    activeClinicId: "c-1",
    activeBreakGlass: null,
    activePatientProfileId: null,
    setActiveClinicId: vi.fn(),
    setActivePatientProfileId: vi.fn(),
    setActiveBreakGlass: vi.fn(),
    applyAuthResponse: vi.fn(),
    headersCtx: vi.fn(() => ({ accessToken: "test-jwt", clinicId: "c-1", locale: "en" })),
    logout: vi.fn(async () => undefined),
    revokeBreakGlass: vi.fn(async () => undefined),
    workspaceHomeForRole: () => "/patient",
  },
  apiRequest: vi.fn(async () => ({ data: { data: [] } })),
}));

vi.mock("@/lib/auth-context", () => ({ useAuth: () => mocks.auth }));
vi.mock("@/lib/theme", () => ({
  useTheme: () => ({
    preference: "Light",
    resolvedTheme: "light",
    setPreference: vi.fn(),
    toggleTheme: vi.fn(),
  }),
}));
vi.mock("@/lib/i18n", () => ({
  useI18n: () => ({
    locale: mocks.locale,
    dir: mocks.locale === "ar" ? "rtl" : "ltr",
    setLocale: vi.fn(),
    toggleLocale: vi.fn(),
    t: (k: string) => k,
  }),
}));
vi.mock("@/lib/toast", () => ({
  useToast: () => ({ showToast: vi.fn() }),
}));
vi.mock("next/navigation", () => ({
  useRouter: () => ({ push: vi.fn(), back: vi.fn() }),
  useSearchParams: () => new URLSearchParams(),
}));
vi.mock("@/lib/api-client", () => ({
  PUBLIC_API_BASE_URL: "http://localhost:8080/api/v1",
  apiRequest: mocks.apiRequest,
  ApiClientError: class ApiClientError extends Error {
    problem: { code: string; detail: string; status: number };
    constructor(problem: { code: string; detail: string; status: number }) {
      super(problem.detail);
      this.problem = problem;
    }
  },
}));

import {
  asyncStatusLabel,
  canCancelAsyncConsultation,
  formatRelativeDeadline,
  severityLabel,
} from "./asyncTypes";
import { PatientAsyncVisitsScreen } from "@/features/patient/PatientAsyncVisitsScreen";
import { PatientFollowUpReviewScreen } from "@/features/patient/PatientTelemedScreens";
import { DoctorAsyncVisitsScreen } from "@/features/doctor/DoctorAsyncVisitsScreen";
import { DoctorFollowUpInboxScreen } from "@/features/doctor/DoctorInboxPayoutsScreens";

describe("Async E-Visit & Follow-Up domain helpers (EN/AR)", () => {
  it("formats status, severity, cancellation eligibility, and deadlines cleanly", () => {
    expect(asyncStatusLabel("Submitted", "en")).toBe("Submitted");
    expect(asyncStatusLabel("Completed", "ar")).toBe("مكتملة");
    expect(severityLabel("Critical", "en")).toBe("Urgent");
    expect(severityLabel("Moderate", "ar")).toBe("متوسطة");

    expect(canCancelAsyncConsultation("Submitted")).toBe(true);
    expect(canCancelAsyncConsultation("AwaitingPatientInfo")).toBe(true);
    expect(canCancelAsyncConsultation("Responded")).toBe(false);
    expect(canCancelAsyncConsultation("Completed")).toBe(false);

    const pastIso = new Date(Date.now() - 60_000).toISOString();
    expect(formatRelativeDeadline(pastIso, "en")).toBe("Expired");
    expect(formatRelativeDeadline(pastIso, "ar")).toBe("منتهي");
  });
});

describe("M2-S4 M3 Screens SSR smoke (SCR-018, SCR-019, SCR-035, SCR-038)", () => {
  it("renders all 4 wired screens cleanly in English", () => {
    mocks.locale = "en";
    const s018 = renderToString(<PatientAsyncVisitsScreen />);
    expect(s018).toContain("Message Visits");
    expect(s018).toContain("New Message Visit");

    const s019 = renderToString(<PatientFollowUpReviewScreen encounterId="enc-123" />);
    expect(s019).toContain("Post-Visit Follow-Up");
    expect(s019).toContain("enc-123");

    const s035 = renderToString(<DoctorAsyncVisitsScreen />);
    expect(s035).toContain("Message Consultations");

    const s038 = renderToString(<DoctorFollowUpInboxScreen />);
    expect(s038).toContain("Follow-Up Inbox");
  });

  it("renders all 4 wired screens cleanly in Arabic RTL", () => {
    mocks.locale = "ar";
    const s018 = renderToString(<PatientAsyncVisitsScreen />);
    expect(s018).toContain("الاستشارات الكتابية");

    const s019 = renderToString(<PatientFollowUpReviewScreen encounterId="enc-123" />);
    expect(s019).toContain("متابعة ما بعد الزيارة");

    const s035 = renderToString(<DoctorAsyncVisitsScreen />);
    expect(s035).toContain("الاستشارات الكتابية");

    const s038 = renderToString(<DoctorFollowUpInboxScreen />);
    expect(s038).toContain("صندوق المتابعة");
    mocks.locale = "en";
  });
});
