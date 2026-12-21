"use client";

import React, { useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, TextField } from "@/ui/primitives";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { ApiClientError, apiRequest, type AuthTokenResponseDto } from "@/lib/api-client";

export default function ScreenSCR002Page() {
  const router = useRouter();
  const { applyAuthResponse } = useAuth();
  const { t, locale } = useI18n();

  const [fullName, setFullName] = useState("");
  const [fullNameAr, setFullNameAr] = useState("");
  const [email, setEmail] = useState("");
  const [phone, setPhone] = useState("");
  const [password, setPassword] = useState("");

  const [verificationId, setVerificationId] = useState<string | null>(null);
  const [otpChannel, setOtpChannel] = useState<string>("Email");
  const [otpCode, setOtpCode] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);

  async function handleRegister(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setInfo(null);
    setLoading(true);
    try {
      const { data } = await apiRequest<{
        user_id: string;
        verification_id: string;
        account_status: string;
        otp_channel: string;
      }>("/auth/register", {
        method: "POST",
        ctx: { accessToken: null, locale },
        body: {
          full_name: fullName,
          full_name_ar: fullNameAr || null,
          email: email || null,
          phone: phone || null,
          password,
          preferred_locale: locale,
          preferred_timezone: Intl.DateTimeFormat().resolvedOptions().timeZone || "Asia/Riyadh",
        },
      });
      setVerificationId(data.verification_id);
      setOtpChannel(data.otp_channel);
      setInfo(
        `A 6-digit verification code was dispatched via ${data.otp_channel}. Check Mailpit (http://localhost:8025) in local dev.`,
      );
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Registration failed");
    } finally {
      setLoading(false);
    }
  }

  async function handleVerifyOtp(e: React.FormEvent) {
    e.preventDefault();
    if (!verificationId) return;
    setError(null);
    setLoading(true);
    try {
      const res = await fetch("/api/session/exchange", {
        method: "POST",
        headers: { "Content-Type": "application/json", "Accept-Language": locale },
        body: JSON.stringify({
          endpoint: "/auth/otp/verify",
          payload: { verification_id: verificationId, code: otpCode, purpose: "SignupOTP" },
        }),
      });
      const data = await res.json();
      if (!res.ok) {
        setError(data.detail || "OTP verification failed");
        return;
      }
      applyAuthResponse(data as AuthTokenResponseDto);
      router.push("/consent-gate");
    } catch {
      setError("Network error while verifying OTP.");
    } finally {
      setLoading(false);
    }
  }

  async function handleResend() {
    if (!verificationId) return;
    setError(null);
    setInfo(null);
    try {
      const { data } = await apiRequest<{ verification_id: string; retry_after_seconds: number }>(
        "/auth/otp/resend",
        {
          method: "POST",
          ctx: { accessToken: null, locale },
          body: { verification_id: verificationId, purpose: "SignupOTP" },
        },
      );
      setVerificationId(data.verification_id);
      setInfo(`New verification code sent (${otpChannel}). Cooldown: ${data.retry_after_seconds}s.`);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Could not resend OTP");
    }
  }

  return (
    <AppShell screenId="SCR-002" title={t("auth.signupTitle")}>
      <div style={{ maxWidth: 500, margin: "1.5rem auto", display: "flex", flexDirection: "column", gap: "1rem" }}>
        {error && <Banner tone="critical">{error}</Banner>}
        {info && <Banner tone="info">{info}</Banner>}

        {!verificationId ? (
          <Card title={t("auth.signupTitle")} subtitle={t("auth.signupSubtitle")}>
            <form onSubmit={handleRegister} style={{ display: "flex", flexDirection: "column", gap: "0.95rem" }}>
              <TextField
                label={t("auth.fullName")}
                required
                value={fullName}
                onChange={(e) => setFullName(e.target.value)}
                placeholder="Sara Al-Mansour"
              />
              <TextField
                label={t("auth.fullNameAr")}
                value={fullNameAr}
                onChange={(e) => setFullNameAr(e.target.value)}
                placeholder="سارة المنصور"
              />
              <TextField
                label={t("auth.email")}
                type="email"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                placeholder="sara@example.com"
              />
              <TextField
                label={t("auth.phone")}
                value={phone}
                onChange={(e) => setPhone(e.target.value)}
                placeholder="+966501234567"
              />
              <TextField
                label={`${t("auth.password")} (min 12 chars)`}
                type="password"
                required
                minLength={12}
                value={password}
                onChange={(e) => setPassword(e.target.value)}
              />
              <Button type="submit" disabled={loading}>
                {loading ? t("common.loading") : t("nav.signUp")}
              </Button>
            </form>
            <div style={{ marginTop: "1rem", fontSize: "0.875rem" }}>
              Already have an account? <Link href="/login">{t("nav.signIn")}</Link>
            </div>
          </Card>
        ) : (
          <Card title={t("auth.otpTitle")} subtitle={`Verification channel: ${otpChannel}`}>
            <form onSubmit={handleVerifyOtp} style={{ display: "flex", flexDirection: "column", gap: "1rem" }}>
              <TextField
                label={t("auth.otpCode")}
                required
                maxLength={6}
                pattern="[0-9]{6}"
                value={otpCode}
                onChange={(e) => setOtpCode(e.target.value)}
                placeholder="000000"
              />
              <div style={{ display: "flex", gap: "0.5rem" }}>
                <Button type="submit" disabled={loading} style={{ flex: 1 }}>
                  {loading ? t("common.loading") : t("auth.otpVerifyBtn")}
                </Button>
                <Button type="button" variant="tonal" onClick={handleResend}>
                  {t("auth.otpResendBtn")}
                </Button>
              </div>
            </form>
          </Card>
        )}
      </div>
    </AppShell>
  );
}
