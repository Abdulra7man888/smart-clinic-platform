"use client";

/**
 * SCR-008 MFA security card — POST /auth/mfa/setup
 * {otpauth_uri, secret_masked, backup_codes}; POST /auth/mfa/confirm
 * {totp_code}; DELETE /auth/mfa {current_password, totp_code}
 * (disabled for Admin / platform admin).
 */
import { useState } from "react";
import {
  M3Button, M3Card, M3Chip, M3Icon, M3SafetyBanner, M3TextField,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { L, errorMessage } from "@/features/auth/auth-api";

interface MfaSetup {
  otpauth_uri?: string;
  secret_masked?: string;
  backup_codes?: string[];
}

export function MfaSecurityCard({
  mfaEnabled, onChanged,
}: {
  mfaEnabled?: boolean;
  onChanged?: () => void;
}) {
  const { locale } = useI18n();
  const auth = useAuth();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [setup, setSetup] = useState<MfaSetup | null>(null);
  const [code, setCode] = useState("");
  const [password, setPassword] = useState("");
  const [enabled, setEnabled] = useState(!!mfaEnabled);
  const isAdmin = auth.user?.role === "Admin" || !!auth.user?.is_platform_admin;

  async function run(fn: () => Promise<void>) {
    setBusy(true); setError(null);
    try { await fn(); }
    catch (err) { setError(errorMessage(err, locale)); }
    finally { setBusy(false); }
  }

  return (
    <M3Card variant="outlined" className="p-4">
      <div className="flex items-start gap-3">
        <span className="grid size-10 shrink-0 place-items-center rounded-m3-full bg-primary-container text-on-primary-container">
          <M3Icon name="shield" size={22} />
        </span>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="text-title-md text-on-surface">
              {L(locale, "Two-Factor Auth", "المصادقة الثنائية")}
            </h2>
            <M3Chip variant={enabled ? "success" : "neutral"}>
              {enabled ? L(locale, "On", "مفعّلة") : L(locale, "Off", "غير مفعّلة")}
            </M3Chip>
          </div>
          <p className="pt-1 text-body-md text-on-surface-variant">
            {L(locale,
              "Authenticator app codes protect sign-in, even if your password leaks.",
              "رموز تطبيق المصادقة تحمي تسجيل الدخول حتى لو تسرّبت كلمة المرور.")}
          </p>
        </div>
      </div>
      {error && (
        <div className="pt-3">
          <M3SafetyBanner variant="critical" title={error} />
        </div>
      )}
      {setup && (
        <div className="flex flex-col gap-3 pt-4">
          {setup.secret_masked && (
            <p className="text-body-md text-on-surface-variant">
              {L(locale, "Secret", "المفتاح السري")}:{" "}
              <span dir="ltr" className="text-on-surface">{setup.secret_masked}</span>
            </p>
          )}
          {setup.otpauth_uri && (
            <p className="break-all text-body-sm text-on-surface-variant" dir="ltr">
              {setup.otpauth_uri}
            </p>
          )}
          {!!setup.backup_codes?.length && (
            <div>
              <p className="text-label-lg text-on-surface">
                {L(locale, "Backup Codes", "رموز الاحتياط")}
              </p>
              <ul className="grid grid-cols-2 gap-1 pt-1" dir="ltr">
                {setup.backup_codes.map((c) => (
                  <li key={c} className="text-body-md text-on-surface-variant">{c}</li>
                ))}
              </ul>
            </div>
          )}
          <M3TextField
            label={L(locale, "6-digit code", "الرمز المكون من 6 أرقام")}
            leadingIcon="lock" inputMode="numeric"
            autoComplete="one-time-code"
            value={code} onChange={(e) => setCode(e.target.value)}
          />
          <M3Button fullWidth loading={busy} disabled={code.length < 6}
            onClick={() => run(async () => {
              await apiRequest("/auth/mfa/confirm", {
                method: "POST", ctx: auth.headersCtx(),
                body: { totp_code: code },
              });
              setEnabled(true); setSetup(null); setCode("");
              onChanged?.();
            })}>
            {L(locale, "Confirm & Enable", "تأكيد وتفعيل")}
          </M3Button>
        </div>
      )}
      {!setup && !enabled && (
        <div className="pt-4">
          <M3Button variant="tonal" fullWidth loading={busy} icon="shield"
            onClick={() => run(async () => {
              const { data } = await apiRequest<MfaSetup>("/auth/mfa/setup", {
                method: "POST", ctx: auth.headersCtx(), body: {},
              });
              setSetup(data);
            })}>
            {L(locale, "Set Up Authenticator", "إعداد تطبيق المصادقة")}
          </M3Button>
        </div>
      )}
      {!setup && enabled && (
        <div className="flex flex-col gap-3 pt-4">
          {isAdmin ? (
            <M3SafetyBanner variant="warning" icon="lock"
              title={L(locale,
                "MFA cannot be disabled for admin accounts.",
                "لا يمكن تعطيل المصادقة الثنائية لحسابات المسؤولين.")} />
          ) : (
            <>
              <M3TextField
                label={L(locale, "Current Password", "كلمة المرور الحالية")}
                leadingIcon="lock" type="password"
                autoComplete="current-password"
                value={password} onChange={(e) => setPassword(e.target.value)}
              />
              <M3TextField
                label={L(locale, "6-digit code", "الرمز المكون من 6 أرقام")}
                leadingIcon="lock" inputMode="numeric"
                autoComplete="one-time-code"
                value={code} onChange={(e) => setCode(e.target.value)}
              />
              <M3Button variant="destructive" fullWidth loading={busy}
                disabled={!password || code.length < 6}
                onClick={() => run(async () => {
                  await apiRequest("/auth/mfa", {
                    method: "DELETE", ctx: auth.headersCtx(),
                    body: { current_password: password, totp_code: code },
                  });
                  setEnabled(false); setPassword(""); setCode("");
                  onChanged?.();
                })}>
                {L(locale, "Disable Two-Factor Auth", "تعطيل المصادقة الثنائية")}
              </M3Button>
            </>
          )}
        </div>
      )}
    </M3Card>
  );
}
