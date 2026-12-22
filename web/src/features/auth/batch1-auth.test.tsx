import { renderToString } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";

/**
 * Batch 1 Shared & Auth — login+MFA, signup 2-step, consent gate,
 * clinician vs non-clinician SCR-007. @/lib/* mocked to the exact
 * real contracts; rendering via renderToString (no DOM dependency).
 */
const mocks = vi.hoisted(() => ({
  auth: {
    user: {
      id: "u1", email: "sara@example.com", phone: null, role: "Doctor",
      full_name: "Dr. Sara", full_name_ar: "د. سارة", avatar_url: null,
      clinic_ids: ["c1"], is_platform_admin: false, patient_id: "p1",
    } as Record<string, unknown>,
    isHydrating: false,
    activeClinicId: "c1",
    activeBreakGlass: null,
    activePatientProfileId: "p1",
    setActiveClinicId: vi.fn(),
    setActiveBreakGlass: vi.fn(),
    applyAuthResponse: vi.fn(),
    headersCtx: vi.fn(() => ({ accessToken: "tok", clinicId: "c1" })),
    logout: vi.fn(async () => undefined),
    revokeBreakGlass: vi.fn(async () => undefined),
    workspaceHomeForRole: (role?: string) =>
      role === "Doctor" ? "/doctor" : "/patient",
  },
  theme: {
    preference: "Light", resolvedTheme: "light",
    setPreference: vi.fn(), toggleTheme: vi.fn(),
  },
  i18n: {
    locale: "en", dir: "ltr",
    setLocale: vi.fn(), toggleLocale: vi.fn(), t: (k: string) => k,
  },
  apiRequest: vi.fn(async () => ({ data: { pending_templates: [] } })),
}));

vi.mock("@/lib/auth-context", () => ({ useAuth: () => mocks.auth }));
vi.mock("@/lib/theme", () => ({ useTheme: () => mocks.theme }));
vi.mock("@/lib/i18n", () => ({ useI18n: () => mocks.i18n }));
vi.mock("next/navigation", () => ({
  useRouter: () => ({ push: vi.fn(), back: vi.fn() }),
}));
vi.mock("@/lib/api-client", () => ({
  apiRequest: mocks.apiRequest,
  ApiClientError: class ApiClientError extends Error {
    problem: { code: string; detail: string; status: number };
    constructor(problem: { code: string; detail: string; status: number }) {
      super(problem.detail);
      this.problem = problem;
    }
  },
}));

import { LoginScreen } from "./LoginScreen";
import { SignupScreen } from "./SignupScreen";
import { ResetPasswordScreen, passwordChecks } from "./ResetPasswordScreen";
import { ConsentGateScreen, templateTitle } from "./ConsentGateScreen";
import { ForbiddenScreen, isClinician } from "./ForbiddenScreen";
import { errorMessage, isMfaChallenge, sessionPost } from "./auth-api";
import { ApiClientError } from "@/lib/api-client";

describe("SCR-001 login + MFA", () => {
  it("renders Figma login: brand, fields, biometrics, Google SSO, QR link", () => {
    const html = renderToString(<LoginScreen />);
    for (const s of [
      "Al-Shifa", "Sign In", "Email or Mobile", "Password",
      "Forgot password?", "Sign in with Biometrics",
      "Continue with Google", "Create Account",
      "Pharmacist?", "Verify Prescription QR", "العربية",
    ]) expect(html).toContain(s);
    expect(html).not.toContain("Continue with Apple");
    expect(html).not.toContain("Continue with Microsoft");
  });

  it("detects MFA challenge responses for the TOTP/backup step", () => {
    expect(isMfaChallenge({
      mfa_required: true, mfa_challenge_token: "chal",
      access_token: null, refresh_token: null, expires_in_seconds: null, user: null,
    })).toBe(true);
    expect(isMfaChallenge({
      mfa_required: false, mfa_challenge_token: null,
      access_token: "tok", refresh_token: "ref", expires_in_seconds: 900, user: null,
    })).toBe(false);
  });

  it("sessionPost posts to BFF and surfaces problem.detail", async () => {
    const fetchMock = vi.fn(async () => ({
      ok: false, status: 401, statusText: "Unauthorized",
      json: async () => ({ code: "bad_credentials", detail: "Invalid password" }),
    }));
    vi.stubGlobal("fetch", fetchMock);
    await expect(sessionPost("/api/session/login", { identifier: "a" }))
      .rejects.toBeInstanceOf(ApiClientError);
    expect(fetchMock).toHaveBeenCalledWith("/api/session/login",
      expect.objectContaining({ method: "POST" }));
    vi.unstubAllGlobals();
  });

  it("errorMessage prefers ApiClientError problem.detail", () => {
    const err = new ApiClientError({
      code: "forbidden", detail: "Only assigned clinicians", status: 403,
    });
    expect(errorMessage(err, "en")).toBe("Only assigned clinicians");
  });
});

describe("SCR-002 signup 2-step + SCR-003 reset", () => {
  it("renders step 1 patient details incl. optional national ID", () => {
    const html = renderToString(<SignupScreen />);
    for (const s of [
      "Create Account", "Step 1 of 2", "Full Name", "Email Address",
      "Mobile Number", "National ID / Iqama (Optional)",
      "Continue to Verify Phone", "Already have an account?",
    ]) expect(html).toContain(s);
  });

  it("renders forgot-password with Email/SMS channel segmented control", () => {
    const html = renderToString(<ResetPasswordScreen />);
    for (const s of [
      "Reset Password", "6-digit reset code", "Email", "SMS",
      "Send Reset Code", "Back to Sign In",
    ]) expect(html).toContain(s);
  });

  it("password checklist: length, number, symbol, match", () => {
    expect(passwordChecks("Str0ng!pw", "Str0ng!pw").every((c) => c.ok))
      .toBe(true);
    expect(passwordChecks("short", "nope").filter((c) => c.ok).length)
      .toBe(0);
  });
});

describe("SCR-004 consent gate", () => {
  it("renders consent heading, version chip and loading state", () => {
    const html = renderToString(<ConsentGateScreen />);
    expect(html).toContain("Patient Consent");
    expect(html).toContain("v2.1");
  });

  it("templateTitle falls back defensively for unknown DTO shapes", () => {
    expect(templateTitle({ id: "t1", title: "Privacy v2.1" } as never, "en"))
      .toBe("Privacy v2.1");
    expect(templateTitle({ id: "t2" } as never, "en"))
      .toBe("Patient Terms & Privacy");
  });
});

describe("SCR-007 break-glass vs 403", () => {
  it("clinician roles are Doctor/Nurse only", () => {
    expect(isClinician("Doctor")).toBe(true);
    expect(isClinician("Nurse")).toBe(true);
    expect(isClinician("Patient")).toBe(false);
    expect(isClinician("Admin")).toBe(false);
    expect(isClinician(undefined)).toBe(false);
  });

  it("doctor sees Emergency Access lookup step", () => {
    mocks.auth.user = { ...mocks.auth.user, role: "Doctor" };
    const html = renderToString(<ForbiddenScreen />);
    for (const s of [
      "Emergency Access", "Care Team Only", "Medical Record Number",
      "National ID / Iqama", "Look Up Patient", "Return to My Patients",
    ]) expect(html).toContain(s);
  });

  it("patient sees 403 Access Restricted with role chip", () => {
    mocks.auth.user = { ...mocks.auth.user, role: "Patient" };
    const html = renderToString(<ForbiddenScreen />);
    for (const s of [
      "Access Restricted (403)", "Only assigned clinicians",
      "Role: Patient", "Return to My Workspace",
    ]) expect(html).toContain(s);
    expect(html).not.toContain("Look Up Patient");
  });
});
