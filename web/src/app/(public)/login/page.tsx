"use client";

import React, { useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, TextField } from "@/ui/primitives";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { apiRequest, type AuthTokenResponseDto, type ConsentTemplateDto } from "@/lib/api-client";

export default function ScreenSCR001Page() {
  const router = useRouter();
  const { applyAuthResponse, workspaceHomeForRole } = useAuth();
  const { t, locale } = useI18n();

  const [identifier, setIdentifier] = useState("");
  const [password, setPassword] = useState("");
  const [mfaChallengeToken, setMfaChallengeToken] = useState<string | null>(null);
  const [mfaCode, setMfaCode] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function finalizeLogin(data: AuthTokenResponseDto) {
    applyAuthResponse(data);
    if (data.user?.role === "Patient" && data.access_token) {
      try {
        const { data: pending } = await apiRequest<{ pending_templates: ConsentTemplateDto[] }>(
          "/consents/pending",
          {
            ctx: {
              accessToken: data.access_token,
              locale,
              patientProfileId: data.user.patient_id ?? null,
            },
          },
        );
        if (pending.pending_templates.length > 0) {
          router.push("/consent-gate");
          return;
        }
      } catch {
        // Proceed to dashboard if consent check fails non-fatally
      }
    }
    router.push(workspaceHomeForRole(data.user?.role));
  }

  async function handleLogin(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setLoading(true);
    try {
      const res = await fetch("/api/session/login", {
        method: "POST",
        headers: { "Content-Type": "application/json", "Accept-Language": locale },
        body: JSON.stringify({
          identifier,
          password,
          device_name: "Web Browser",
          device_type: "Web",
        }),
      });
      const data = await res.json();
      if (!res.ok) {
        setError(data.detail || data.code || "Sign in failed");
        return;
      }
      if (data.mfa_required && data.mfa_challenge_token) {
        setMfaChallengeToken(data.mfa_challenge_token);
        return;
      }
      await finalizeLogin(data as AuthTokenResponseDto);
    } catch {
      setError("Network error while contacting authentication service.");
    } finally {
      setLoading(false);
    }
  }

  async function handleMfaVerify(e: React.FormEvent) {
    e.preventDefault();
    if (!mfaChallengeToken) return;
    setError(null);
    setLoading(true);
    try {
      const res = await fetch("/api/session/exchange", {
        method: "POST",
        headers: { "Content-Type": "application/json", "Accept-Language": locale },
        body: JSON.stringify({
          endpoint: "/auth/mfa/verify",
          payload: { mfa_challenge_token: mfaChallengeToken, code: mfaCode },
        }),
      });
      const data = await res.json();
      if (!res.ok) {
        setError(data.detail || "Invalid MFA code");
        return;
      }
      await finalizeLogin(data as AuthTokenResponseDto);
    } catch {
      setError("Failed to verify MFA code.");
    } finally {
      setLoading(false);
    }
  }

  async function handleDevSso(provider: "Google" | "Apple" | "Microsoft") {
    const email = window.prompt(`Dev SSO (${provider}) — enter email:`, "patient.demo@alshifa.sa");
    if (!email) return;
    setError(null);
    setLoading(true);
    try {
      const res = await fetch("/api/session/exchange", {
        method: "POST",
        headers: { "Content-Type": "application/json", "Accept-Language": locale },
        body: JSON.stringify({
          endpoint: "/auth/sso/exchange",
          payload: {
            provider,
            authorization_code: `dev:${email}`,
            code_verifier: "dev-pkce-verifier-minimum-16-chars",
            redirect_uri: "http://localhost:3000/login",
            device_name: `${provider} SSO Web`,
          },
        }),
      });
      const data = await res.json();
      if (!res.ok) {
        setError(data.detail || "SSO sign in failed");
        return;
      }
      await finalizeLogin(data as AuthTokenResponseDto);
    } catch {
      setError("SSO request failed.");
    } finally {
      setLoading(false);
    }
  }

  return (
    <AppShell screenId="SCR-001" title={t("auth.loginTitle")}>
      <div style={{ maxWidth: 460, margin: "1.5rem auto", display: "flex", flexDirection: "column", gap: "1rem" }}>
        {error && <Banner tone="critical">{error}</Banner>}

        {!mfaChallengeToken ? (
          <Card title={t("auth.loginTitle")} subtitle={t("auth.loginSubtitle")}>
            <form onSubmit={handleLogin} style={{ display: "flex", flexDirection: "column", gap: "1rem" }}>
              <TextField
                label={t("auth.identifier")}
                type="text"
                required
                value={identifier}
                onChange={(e) => setIdentifier(e.target.value)}
                placeholder="name@alshifa.sa or +966501234567"
              />
              <TextField
                label={t("auth.password")}
                type="password"
                required
                value={password}
                onChange={(e) => setPassword(e.target.value)}
              />
              <Button type="submit" disabled={loading}>
                {loading ? t("common.loading") : t("auth.signInBtn")}
              </Button>
            </form>

            <div style={{ display: "flex", justifyContent: "space-between", marginTop: "1rem", fontSize: "0.875rem" }}>
              <Link href="/reset-password">{t("auth.forgotPassword")}</Link>
              <Link href="/signup">{t("auth.createAccount")}</Link>
            </div>

            <div style={{ marginTop: "1.25rem", paddingTop: "1rem", borderTop: "1px solid var(--m3-outline-variant)" }}>
              <div style={{ fontSize: "0.8rem", color: "var(--m3-on-surface-variant)", marginBottom: "0.6rem" }}>
                {t("auth.ssoDivider")}
              </div>
              <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap" }}>
                {(["Google", "Apple", "Microsoft"] as const).map((provider) => (
                  <Button
                    key={provider}
                    type="button"
                    variant="outlined"
                    style={{ flex: 1, fontSize: "0.82rem", padding: "0.45rem 0.75rem" }}
                    disabled={loading}
                    onClick={() => handleDevSso(provider)}
                  >
                    {provider}
                  </Button>
                ))}
              </div>
            </div>
          </Card>
        ) : (
          <Card title="Two-Factor Authentication" subtitle={t("auth.mfaPrompt")}>
            <form onSubmit={handleMfaVerify} style={{ display: "flex", flexDirection: "column", gap: "1rem" }}>
              <TextField
                label="TOTP or Backup Code"
                required
                value={mfaCode}
                onChange={(e) => setMfaCode(e.target.value)}
                placeholder="123456"
              />
              <div style={{ display: "flex", gap: "0.5rem" }}>
                <Button type="submit" disabled={loading} style={{ flex: 1 }}>
                  {loading ? t("common.loading") : t("auth.mfaVerifyBtn")}
                </Button>
                <Button
                  type="button"
                  variant="outlined"
                  onClick={() => {
                    setMfaChallengeToken(null);
                    setMfaCode("");
                  }}
                >
                  {t("common.cancel")}
                </Button>
              </div>
            </form>
          </Card>
        )}
      </div>
    </AppShell>
  );
}
