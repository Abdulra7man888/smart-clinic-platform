"use client";

/**
 * SCR-002 Sign Up + Verify Phone (/signup) — Figma 63:989/63:1956 (step 1),
 * 63:1055/63:2004 (step 2 OTP). POST /auth/register, then
 * /api/session/exchange (/auth/otp/verify), resend POST /auth/otp/resend.
 * National ID/Iqama field matches Figma but is NOT sent (not in the
 * register payload). Arabic name field added: payload requires full_name_ar.
 */
import {
  useEffect, useRef, useState, type FormEvent, type KeyboardEvent,
} from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  M3Button, M3Icon, M3IconButton, M3SafetyBanner, M3TextField,
} from "@/components/m3";
import { apiRequest, type AuthTokenResponseDto } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AuthHeading, M3AuthFrame } from "./M3AuthFrame";
import { L, errorMessage, maskPhone, sessionPost } from "./auth-api";

interface RegisterResponse {
  user_id: string;
  verification_id: string;
  account_status?: string;
  otp_channel?: string;
}

function OtpBoxes({
  value, onChange, label,
}: {
  value: string;
  onChange: (v: string) => void;
  label: string;
}) {
  const refs = useRef<Array<HTMLInputElement | null>>([]);
  const digits = value.padEnd(6, " ").slice(0, 6).split("");
  function setDigit(i: number, d: string) {
    const next = digits.map((c, j) => (j === i ? d : c)).join("").replace(/ /g, "");
    onChange(next.slice(0, 6));
    if (d && i < 5) refs.current[i + 1]?.focus();
  }
  function onKey(i: number, e: KeyboardEvent<HTMLInputElement>) {
    if (e.key === "Backspace" && !digits[i].trim() && i > 0) {
      refs.current[i - 1]?.focus();
    }
  }
  return (
    <div className="flex justify-between gap-2" role="group" aria-label={label}>
      {digits.map((d, i) => (
        <input
          key={i}
          ref={(el) => { refs.current[i] = el; }}
          aria-label={`${label} ${i + 1}`}
          inputMode="numeric" autoComplete={i === 0 ? "one-time-code" : "off"}
          maxLength={1} value={d.trim()}
          onChange={(e) => setDigit(i, e.target.value.replace(/\D/g, ""))}
          onKeyDown={(e) => onKey(i, e)}
          className="h-14 w-full min-w-0 rounded-m3-sm border border-outline bg-surface text-center text-headline-sm text-on-surface caret-primary outline-none focus:border-2 focus:border-primary"
        />
      ))}
    </div>
  );
}

export function SignupScreen() {
  const { locale } = useI18n();
  const auth = useAuth();
  const router = useRouter();
  const [step, setStep] = useState<1 | 2>(1);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [fullName, setFullName] = useState("");
  const [fullNameAr, setFullNameAr] = useState("");
  const [email, setEmail] = useState("");
  const [phone, setPhone] = useState("");
  const [nationalId, setNationalId] = useState("");
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [verificationId, setVerificationId] = useState("");
  const [code, setCode] = useState("");
  const [resendIn, setResendIn] = useState(42);

  useEffect(() => {
    if (step !== 2 || resendIn <= 0) return;
    const t = setTimeout(() => setResendIn((s) => s - 1), 1000);
    return () => clearTimeout(t);
  }, [step, resendIn]);

  async function onRegister(e: FormEvent) {
    e.preventDefault();
    setBusy(true); setError(null);
    try {
      const { data } = await apiRequest<RegisterResponse>("/auth/register", {
        method: "POST",
        ctx: { accessToken: null, locale },
        body: {
          full_name: fullName,
          full_name_ar: fullNameAr || null,
          email, phone, password,
          preferred_locale: locale,
          preferred_timezone:
            Intl.DateTimeFormat().resolvedOptions().timeZone ?? "Asia/Riyadh",
        },
      });
      setVerificationId(data.verification_id);
      setResendIn(42);
      setStep(2);
    } catch (err) {
      setError(errorMessage(err, locale));
    } finally { setBusy(false); }
  }

  async function onVerify(e: FormEvent) {
    e.preventDefault();
    setBusy(true); setError(null);
    try {
      const data = await sessionPost<AuthTokenResponseDto>(
        "/api/session/exchange",
        { endpoint: "/auth/otp/verify",
          payload: { verification_id: verificationId, code, purpose: "SignupOTP" } },
      );
      auth.applyAuthResponse(data);
      router.push("/consent-gate");
    } catch (err) {
      setError(errorMessage(err, locale));
    } finally { setBusy(false); }
  }

  async function onResend() {
    if (resendIn > 0) return;
    setBusy(true); setError(null);
    try {
      const { data } = await apiRequest<{
        verification_id: string; retry_after_seconds?: number;
      }>("/auth/otp/resend", {
        method: "POST",
        ctx: { accessToken: null, locale },
        body: { verification_id: verificationId, purpose: "SignupOTP" },
      });
      if (data.verification_id) setVerificationId(data.verification_id);
      setResendIn(data.retry_after_seconds ?? 42);
    } catch (err) {
      setError(errorMessage(err, locale));
    } finally { setBusy(false); }
  }

  if (step === 2) {
    const mm = Math.floor(resendIn / 60);
    const ss = String(resendIn % 60).padStart(2, "0");
    return (
      <M3AuthFrame showBack step={2}>
        <AuthHeading
          title={L(locale, "Verify Phone", "التحقق من الجوال")}
          subtitle={L(locale,
            `Step 2 of 2 · We sent a 6-digit code to ${maskPhone(phone)}`,
            `الخطوة 2 من 2 · أرسلنا رمزًا من 6 أرقام إلى ${maskPhone(phone)}`)}
        />
        <form onSubmit={onVerify} className="flex flex-col gap-4">
          {error && <M3SafetyBanner variant="critical" title={error} />}
          <div className="flex items-center gap-2 text-body-md text-on-surface-variant">
            <M3Icon name="person" size={20} />
            <span dir="ltr">{maskPhone(phone)}</span>
            <button type="button" onClick={() => setStep(1)}
              className="text-label-lg text-primary">
              {L(locale, "Change", "تغيير")}
            </button>
          </div>
          <OtpBoxes value={code} onChange={setCode}
            label={L(locale, "Verification code digit", "رقم رمز التحقق")} />
          <M3Button type="submit" fullWidth loading={busy}
            disabled={code.length < 6} trailingIcon="arrow_forward">
            {L(locale, "Verify & Continue", "تحقق ومتابعة")}
          </M3Button>
          <p className="text-center text-body-md text-on-surface-variant">
            {resendIn > 0 ? (
              <>{L(locale, `Resend in ${mm}:${ss}`, `إعادة الإرسال خلال ${mm}:${ss}`)}
                {" · "}</>
            ) : (
              <button type="button" onClick={onResend} disabled={busy}
                className="text-label-lg text-primary">
                {L(locale, "Resend code", "إعادة إرسال الرمز")}
              </button>
            )}
            {resendIn > 0 && (
              <span>{L(locale, "Call instead", "الاتصال بدلًا من ذلك")}</span>
            )}
          </p>
          <M3SafetyBanner
            variant="info" icon="shield"
            title={L(locale, "Two-Factor Auth", "المصادقة الثنائية")}
            description={L(locale,
              "You can add an authenticator app later from Account settings.",
              "يمكنك إضافة تطبيق مصادقة لاحقًا من إعدادات الحساب.")}
          />
        </form>
      </M3AuthFrame>
    );
  }

  return (
    <M3AuthFrame showBack step={1}>
      <AuthHeading
        title={L(locale, "Create Account", "إنشاء حساب")}
        subtitle={L(locale, "Step 1 of 2 · Patient Details",
          "الخطوة 1 من 2 · بيانات المريض")}
      />
      <form onSubmit={onRegister} className="flex flex-col gap-4">
        {error && <M3SafetyBanner variant="critical" title={error} />}
        <M3TextField
          label={L(locale, "Full Name", "الاسم الكامل")}
          placeholder={L(locale, "Sara Al-Mansour", "سارة المنصور")}
          leadingIcon="person" autoComplete="name" required
          value={fullName} onChange={(e) => setFullName(e.target.value)}
        />
        <M3TextField
          label={L(locale, "Full Name (Arabic)", "الاسم الكامل بالعربية")}
          placeholder="سارة المنصور"
          leadingIcon="person" required={locale === "ar"}
          value={fullNameAr} onChange={(e) => setFullNameAr(e.target.value)}
        />
        <M3TextField
          label={L(locale, "Email Address", "البريد الإلكتروني")}
          placeholder="sara.almansour@email.com"
          leadingIcon="mail" type="email" autoComplete="email" required
          value={email} onChange={(e) => setEmail(e.target.value)}
        />
        <M3TextField
          label={L(locale, "Mobile Number", "رقم الجوال")}
          placeholder="+966 55 412 4821"
          leadingIcon="call" type="tel" autoComplete="tel" required
          value={phone} onChange={(e) => setPhone(e.target.value)}
        />
        <M3TextField
          label={L(locale, "National ID / Iqama (Optional)",
            "الهوية / الإقامة (اختياري)")}
          placeholder="1092 •••• 48"
          leadingIcon="verified" inputMode="numeric"
          value={nationalId} onChange={(e) => setNationalId(e.target.value)}
        />
        <M3TextField
          label={L(locale, "Password", "كلمة المرور")}
          placeholder="••••••••••••"
          leadingIcon="lock" autoComplete="new-password" required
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
        <M3Button type="submit" fullWidth loading={busy} icon="arrow_forward">
          {L(locale, "Continue to Verify Phone", "المتابعة للتحقق من الجوال")}
        </M3Button>
      </form>
      <p className="text-center text-body-md text-on-surface-variant">
        {L(locale, "Already have an account?", "لديك حساب بالفعل؟")}{" "}
        <Link href="/login" className="text-label-lg text-primary">
          {L(locale, "Sign In", "تسجيل الدخول")}
        </Link>
      </p>
    </M3AuthFrame>
  );
}
