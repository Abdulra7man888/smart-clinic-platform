"use client";

/**
 * SCR-003 Forgot / Reset Password (/reset-password) — Figma
 * 63:1111/63:2048 (step 1), 63:1149/63:2075 (step 2).
 * POST /auth/password-reset/request {identifier, channel};
 * POST /auth/password-reset/confirm {token, new_password}.
 * Token/code input added in step 2 (confirm payload requires it;
 * Figma step 2 does not show it — noted in README).
 */
import { useState, type FormEvent } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  M3Button, M3Icon, M3IconButton, M3SafetyBanner, M3SegmentedButton,
  M3TextField,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useI18n } from "@/lib/i18n";
import { AuthHeading, M3AuthFrame } from "./M3AuthFrame";
import { L, errorMessage } from "./auth-api";

export function passwordChecks(pw: string, confirm: string) {
  return [
    { ok: pw.length >= 8, en: "At least 8 characters", ar: "8 أحرف على الأقل" },
    { ok: /\d/.test(pw), en: "Contains a number", ar: "يحتوي على رقم" },
    { ok: /[^A-Za-z0-9]/.test(pw), en: "Contains a symbol", ar: "يحتوي على رمز" },
    { ok: pw.length > 0 && pw === confirm, en: "Passwords match", ar: "كلمتا المرور متطابقتان" },
  ];
}

export function ResetPasswordScreen() {
  const { locale } = useI18n();
  const router = useRouter();
  const [step, setStep] = useState<1 | 2>(1);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [identifier, setIdentifier] = useState("");
  const [channel, setChannel] = useState<"Email" | "SMS">("Email");
  const [token, setToken] = useState("");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const checks = passwordChecks(password, confirm);
  const strength = checks.filter((c) => c.ok).length;

  async function onRequest(e: FormEvent) {
    e.preventDefault();
    setBusy(true); setError(null);
    try {
      await apiRequest("/auth/password-reset/request", {
        method: "POST",
        ctx: { accessToken: null, locale },
        body: { identifier, channel },
      });
      setStep(2);
    } catch (err) {
      setError(errorMessage(err, locale));
    } finally { setBusy(false); }
  }

  async function onConfirm(e: FormEvent) {
    e.preventDefault();
    setBusy(true); setError(null);
    try {
      await apiRequest("/auth/password-reset/confirm", {
        method: "POST",
        ctx: { accessToken: null, locale },
        body: { token, new_password: password },
      });
      router.push("/login");
    } catch (err) {
      setError(errorMessage(err, locale));
    } finally { setBusy(false); }
  }

  const visibilityToggle = (
    <M3IconButton
      variant="standard"
      icon={showPassword ? "visibility_off" : "visibility"}
      label={L(locale, showPassword ? "Hide password" : "Show password",
        showPassword ? "إخفاء كلمة المرور" : "إظهار كلمة المرور")}
      onClick={() => setShowPassword((v) => !v)}
    />
  );

  if (step === 2) {
    return (
      <M3AuthFrame showBack>
        <AuthHeading
          title={L(locale, "New Password", "كلمة مرور جديدة")}
          subtitle={L(locale,
            "Enter the reset code we sent you and choose a new password.",
            "أدخل رمز إعادة التعيين الذي أرسلناه واختر كلمة مرور جديدة.")}
        />
        <form onSubmit={onConfirm} className="flex flex-col gap-4">
          {error && <M3SafetyBanner variant="critical" title={error} />}
          <M3TextField
            label={L(locale, "Reset Code", "رمز إعادة التعيين")}
            leadingIcon="lock" autoComplete="one-time-code" required
            value={token} onChange={(e) => setToken(e.target.value)}
          />
          <M3TextField
            label={L(locale, "New Password", "كلمة المرور الجديدة")}
            leadingIcon="lock" autoComplete="new-password" required
            type={showPassword ? "text" : "password"} trailing={visibilityToggle}
            value={password} onChange={(e) => setPassword(e.target.value)}
          />
          <M3TextField
            label={L(locale, "Confirm Password", "تأكيد كلمة المرور")}
            leadingIcon="lock" autoComplete="new-password" required
            type={showPassword ? "text" : "password"}
            value={confirm} onChange={(e) => setConfirm(e.target.value)}
            errorText={confirm && password !== confirm
              ? L(locale, "Passwords do not match", "كلمتا المرور غير متطابقتين")
              : undefined}
          />
          <div className="flex flex-col gap-2">
            <div className="flex items-center justify-between">
              <span className="text-label-lg text-on-surface-variant">
                {L(locale, "Password Strength", "قوة كلمة المرور")}
              </span>
              <span className="text-label-lg text-primary">
                {strength >= 4 ? L(locale, "Strong", "قوية")
                  : strength >= 2 ? L(locale, "Medium", "متوسطة")
                  : L(locale, "Weak", "ضعيفة")}
              </span>
            </div>
            <div className="flex gap-1" aria-hidden>
              {[0, 1, 2, 3].map((i) => (
                <span key={i}
                  className={`h-1 flex-1 rounded-m3-full ${
                    i < strength ? "bg-primary" : "bg-surface-container-highest"
                  }`} />
              ))}
            </div>
            <ul className="flex flex-col gap-1">
              {checks.map((c) => (
                <li key={c.en}
                  className={`flex items-center gap-2 text-body-sm ${
                    c.ok ? "text-on-surface" : "text-on-surface-variant"
                  }`}>
                  <M3Icon name={c.ok ? "check_circle" : "check"} size={18}
                    className={c.ok ? "text-primary" : undefined} />
                  {L(locale, c.en, c.ar)}
                </li>
              ))}
            </ul>
          </div>
          <M3Button type="submit" fullWidth loading={busy}
            disabled={strength < 4}>
            {L(locale, "Update Password", "تحديث كلمة المرور")}
          </M3Button>
        </form>
      </M3AuthFrame>
    );
  }

  return (
    <M3AuthFrame showBack>
      <AuthHeading
        title={L(locale, "Reset Password", "إعادة تعيين كلمة المرور")}
        subtitle={L(locale,
          "Enter your registered email or mobile number to receive a 6-digit reset code.",
          "أدخل بريدك الإلكتروني أو رقم جوالك المسجل لتلقي رمز إعادة تعيين من 6 أرقام.")}
      />
      <form onSubmit={onRequest} className="flex flex-col gap-4">
        {error && <M3SafetyBanner variant="critical" title={error} />}
        <M3TextField
          label={L(locale, "Email or Mobile Number",
            "البريد الإلكتروني أو رقم الجوال")}
          leadingIcon="person" autoComplete="username" required
          value={identifier} onChange={(e) => setIdentifier(e.target.value)}
        />
        <M3SegmentedButton
          ariaLabel={L(locale, "Reset code channel", "قناة رمز إعادة التعيين")}
          value={channel}
          onChange={(v) => setChannel(v as "Email" | "SMS")}
          segments={[
            { value: "Email", label: L(locale, "Email", "البريد") },
            { value: "SMS", label: L(locale, "SMS", "رسالة نصية") },
          ]}
        />
        <M3Button type="submit" fullWidth loading={busy}
          trailingIcon="arrow_forward">
          {L(locale, "Send Reset Code", "إرسال رمز إعادة التعيين")}
        </M3Button>
      </form>
      <p className="text-center">
        <Link href="/login" className="text-label-lg text-primary">
          {L(locale, "Back to Sign In", "عودة إلى تسجيل الدخول")}
        </Link>
      </p>
    </M3AuthFrame>
  );
}
