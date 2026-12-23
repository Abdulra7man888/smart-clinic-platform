"use client";

/**
 * SCR-001 Sign In (/login) — Figma 63:924 light / 63:1909 dark.
 * POST /api/session/login; MFA step via /api/session/exchange
 * (/auth/mfa/verify); SSO via /api/session/exchange (/auth/sso/exchange)
 * with an M3 Dialog for the dev email (no window.prompt). Patient consent
 * check: GET /consents/pending -> /consent-gate or workspace home.
 */
import { useState, type FormEvent } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  M3Button, M3Dialog, M3Icon, M3IconButton, M3SafetyBanner,
  M3SegmentedButton, M3TextField,
} from "@/components/m3";
import { apiRequest, type AuthTokenResponseDto } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AuthHeading, M3AuthFrame } from "./M3AuthFrame";
import { L, errorMessage, isMfaChallenge, sessionPost } from "./auth-api";

function GoogleLogo() {
  return (
    <svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true" className="shrink-0">
      <path fill="#4285F4" d="M17.64 9.2c0-.64-.06-1.25-.16-1.84H9v3.48h4.84a4.14 4.14 0 0 1-1.8 2.72v2.26h2.92c1.7-1.57 2.68-3.88 2.68-6.62Z" />
      <path fill="#34A853" d="M9 18c2.43 0 4.47-.8 5.96-2.18l-2.92-2.26c-.8.54-1.84.86-3.04.86-2.34 0-4.32-1.58-5.03-3.7H.96v2.33A9 9 0 0 0 9 18Z" />
      <path fill="#FBBC05" d="M3.97 10.72A5.4 5.4 0 0 1 3.69 9c0-.6.1-1.18.28-1.72V4.95H.96A9 9 0 0 0 0 9c0 1.45.35 2.82.96 4.05l3.01-2.33Z" />
      <path fill="#EA4335" d="M9 3.58c1.32 0 2.5.45 3.44 1.35l2.58-2.58C13.46.89 11.43 0 9 0A9 9 0 0 0 .96 4.95l3.01 2.33C4.68 5.16 6.66 3.58 9 3.58Z" />
    </svg>
  );
}

type SsoProvider = "Google";

export function LoginScreen() {
  const { locale } = useI18n();
  const auth = useAuth();
  const router = useRouter();
  const [identifier, setIdentifier] = useState("");
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [mfaToken, setMfaToken] = useState<string | null>(null);
  const [mfaMode, setMfaMode] = useState<"totp" | "backup">("totp");
  const [mfaCode, setMfaCode] = useState("");
  const [ssoProvider, setSsoProvider] = useState<SsoProvider | null>(null);
  const [ssoEmail, setSsoEmail] = useState("");

  async function finishLogin(data: AuthTokenResponseDto) {
    auth.applyAuthResponse(data);
    const role = data.user?.role ?? auth.user?.role;
    if (role === "Patient") {
      try {
        const { data: pending } = await apiRequest<{
          pending_templates: unknown[];
        }>("/consents/pending", {
          ctx: auth.headersCtx({
            accessToken: data.access_token ?? auth.headersCtx().accessToken,
            patientProfileId: data.user?.patient_id ?? null,
          }),
        });
        if ((pending.pending_templates?.length ?? 0) > 0) {
          router.push("/consent-gate");
          return;
        }
      } catch {
        /* consent check is best-effort; workspace gate re-checks */
      }
    }
    router.push(auth.workspaceHomeForRole(role));
  }

  async function onSubmit(e: FormEvent) {
    e.preventDefault();
    setBusy(true); setError(null);
    try {
      const data = await sessionPost<AuthTokenResponseDto>(
        "/api/session/login",
        { identifier, password, device_name: "Web Browser", device_type: "Web" },
      );
      if (isMfaChallenge(data)) setMfaToken(data.mfa_challenge_token);
      else await finishLogin(data);
    } catch (err) {
      setError(errorMessage(err, locale));
    } finally { setBusy(false); }
  }

  async function onMfaSubmit(e: FormEvent) {
    e.preventDefault();
    if (!mfaToken) return;
    setBusy(true); setError(null);
    try {
      const data = await sessionPost<AuthTokenResponseDto>(
        "/api/session/exchange",
        { endpoint: "/auth/mfa/verify",
          payload: { mfa_challenge_token: mfaToken, code: mfaCode } },
      );
      await finishLogin(data);
    } catch (err) {
      setError(errorMessage(err, locale));
    } finally { setBusy(false); }
  }

  async function onSsoConfirm() {
    if (!ssoProvider || !ssoEmail.trim()) return;
    setBusy(true); setError(null);
    try {
      const data = await sessionPost<AuthTokenResponseDto>(
        "/api/session/exchange",
        { endpoint: "/auth/sso/exchange",
          payload: {
            provider: ssoProvider,
            authorization_code: `dev:${ssoEmail.trim()}`,
            code_verifier: "dev-pkce-verifier-minimum-16-chars",
            redirect_uri: "http://localhost:3000/login",
            device_name: `${ssoProvider} SSO Web`,
          } },
      );
      setSsoProvider(null);
      if (isMfaChallenge(data)) setMfaToken(data.mfa_challenge_token);
      else await finishLogin(data);
    } catch (err) {
      setError(errorMessage(err, locale));
    } finally { setBusy(false); }
  }

  if (mfaToken) {
    return (
      <M3AuthFrame showBack>
        <AuthHeading
          title={L(locale, "Two-Factor Verification", "التحقق بخطوتين")}
          subtitle={L(locale,
            "Enter the 6-digit code from your authenticator app, or a backup code.",
            "أدخل الرمز المكون من 6 أرقام من تطبيق المصادقة، أو رمزًا احتياطيًا.")}
        />
        <form onSubmit={onMfaSubmit} className="flex flex-col gap-4">
          {error && <M3SafetyBanner variant="critical" title={error} />}
          <M3SegmentedButton
            ariaLabel={L(locale, "Verification method", "طريقة التحقق")}
            value={mfaMode}
            onChange={(v) => setMfaMode(v as "totp" | "backup")}
            segments={[
              { value: "totp", label: L(locale, "Authenticator", "المصادقة") },
              { value: "backup", label: L(locale, "Backup Code", "رمز احتياطي") },
            ]}
          />
          <M3TextField
            label={mfaMode === "totp"
              ? L(locale, "6-digit code", "الرمز المكون من 6 أرقام")
              : L(locale, "Backup code", "الرمز الاحتياطي")}
            leadingIcon="lock" inputMode="numeric" autoComplete="one-time-code"
            value={mfaCode} onChange={(e) => setMfaCode(e.target.value)}
            required
          />
          <M3Button type="submit" fullWidth loading={busy}
            trailingIcon="arrow_forward">
            {L(locale, "Verify & Sign In", "تحقق وسجّل الدخول")}
          </M3Button>
          <M3Button variant="text" onClick={() => setMfaToken(null)}>
            {L(locale, "Back to Sign In", "عودة إلى تسجيل الدخول")}
          </M3Button>
        </form>
      </M3AuthFrame>
    );
  }

  return (
    <M3AuthFrame>
      <AuthHeading title={L(locale, "Sign In", "تسجيل الدخول")} />
      <form onSubmit={onSubmit} className="flex flex-col gap-4">
        {error && <M3SafetyBanner variant="critical" title={error} />}
        <M3TextField
          label={L(locale, "Email or Mobile", "البريد الإلكتروني أو الجوال")}
          placeholder={L(locale, "sara.almansour@email.com", "sara.almansour@email.com")}
          leadingIcon="person" autoComplete="username" required
          value={identifier} onChange={(e) => setIdentifier(e.target.value)}
        />
        <M3TextField
          label={L(locale, "Password", "كلمة المرور")}
          placeholder="••••••••••••"
          leadingIcon="lock" autoComplete="current-password" required
          type={showPassword ? "text" : "password"}
          value={password} onChange={(e) => setPassword(e.target.value)}
          trailing={
            <M3IconButton
              variant="standard"
              icon={showPassword ? "visibility_off" : "visibility"}
              label={L(locale, showPassword ? "Hide password" : "Show password",
                showPassword ? "إخفاء كلمة المرور" : "إظهار كلمة المرور")}
              onClick={() => setShowPassword((v) => !v)}
            />
          }
        />
        <div className="flex justify-end">
          <Link href="/reset-password"
            className="text-label-lg text-primary">
            {L(locale, "Forgot password?", "نسيت كلمة المرور؟")}
          </Link>
        </div>
        <M3Button type="submit" fullWidth loading={busy} icon="arrow_forward">
          {L(locale, "Sign In", "تسجيل الدخول")}
        </M3Button>
        <M3Button variant="tonal" fullWidth icon="fingerprint"
          onClick={() => setError(L(locale,
            "Biometric sign-in is not available in the web browser yet.",
            "تسجيل الدخول بالبصمة غير متاح في المتصفح بعد."))}>
          {L(locale, "Sign in with Biometrics", "تسجيل الدخول بالبصمة")}
        </M3Button>
      </form>
      <div className="flex items-center gap-3" aria-hidden>
        <span className="h-px flex-1 bg-outline-variant" />
        <span className="text-body-sm text-on-surface-variant">
          {L(locale, "or", "أو")}
        </span>
        <span className="h-px flex-1 bg-outline-variant" />
      </div>
      <button
        type="button"
        disabled={busy}
        onClick={() => { setSsoProvider("Google"); setSsoEmail(""); }}
        className="flex h-11 w-full items-center justify-center gap-2.5 rounded-m3-full border border-outline bg-surface-container-lowest px-4 text-label-lg text-primary transition-colors hover:bg-surface-container-low disabled:opacity-40"
      >
        <GoogleLogo />
        <span>{L(locale, "Continue with Google", "المتابعة عبر Google")}</span>
      </button>
      <p className="text-center text-body-md text-on-surface-variant">
        {L(locale, "New to Al-Shifa?", "جديد في الشفاء؟")}{" "}
        <Link href="/signup" className="text-label-lg text-primary">
          {L(locale, "Create Account", "إنشاء حساب")}
        </Link>
      </p>
      <Link
        href="/verify-rx/sample"
        className="flex items-center justify-center gap-1.5 rounded-m3-lg border border-outline-variant bg-surface-container-low px-4 py-3 text-body-md text-on-surface-variant transition-colors hover:bg-surface-container"
      >
        <M3Icon name="qr_code" size={18} className="text-primary" />
        <span>{L(locale, "Pharmacist?", "صيدلي؟")}</span>
        <span className="text-label-lg text-primary">
          {L(locale, "Verify Prescription QR", "تحقق من رمز الوصفة")}
        </span>
        <M3Icon name="chevron_right" size={16} className="text-primary" />
      </Link>
      <M3Dialog
        open={!!ssoProvider}
        onClose={() => setSsoProvider(null)}
        icon="person"
        title={ssoProvider
          ? L(locale, `Continue with ${ssoProvider}`, `المتابعة عبر ${ssoProvider}`)
          : ""}
        confirmLabel={L(locale, "Continue", "متابعة")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={onSsoConfirm}
      >
        <M3TextField
          label={L(locale, "Email", "البريد الإلكتروني")}
          type="email" leadingIcon="person" autoComplete="email"
          value={ssoEmail} onChange={(e) => setSsoEmail(e.target.value)}
          helperText={L(locale,
            "Development SSO: enter the account email to continue.",
            "دخول موحّد للتطوير: أدخل بريد الحساب للمتابعة.")}
        />
      </M3Dialog>
    </M3AuthFrame>
  );
}
