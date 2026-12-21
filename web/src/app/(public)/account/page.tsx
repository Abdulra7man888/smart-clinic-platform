"use client";

import React, { useCallback, useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, TextField } from "@/ui/primitives";
import { MfaSecurityCard } from "@/features/identity-tenancy/MfaSecurityCard";
import {
  ActiveSessionsCard,
  ConsentHistoryCard,
} from "@/features/identity-tenancy/SessionsAndConsentsCards";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { useTheme, type ThemePreference } from "@/lib/theme";
import {
  ApiClientError,
  apiRequest,
  type ConsentRecordDto,
  type UserProfileDto,
  type UserSessionDto,
} from "@/lib/api-client";

export default function ScreenSCR008Page() {
  const router = useRouter();
  const { user, headersCtx, applyAuthResponse } = useAuth();
  const { t, locale, setLocale } = useI18n();
  const { setPreference } = useTheme();

  const [fullName, setFullName] = useState(user?.full_name ?? "");
  const [fullNameAr, setFullNameAr] = useState(user?.full_name_ar ?? "");
  const [preferredLocale, setPreferredLocale] = useState<"en" | "ar">(user?.preferred_locale ?? locale);
  const [themePref, setThemePref] = useState<ThemePreference>(user?.theme_preference ?? "System");
  const [sessions, setSessions] = useState<UserSessionDto[]>([]);
  const [consents, setConsents] = useState<ConsentRecordDto[]>([]);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const loadAccountData = useCallback(async () => {
    if (!user) return;
    try {
      const [{ data: sessRes }, { data: me }] = await Promise.all([
        apiRequest<{ data: UserSessionDto[] }>("/users/me/sessions", {
          ctx: headersCtx(),
          onTokenRefreshed: applyAuthResponse,
        }),
        apiRequest<UserProfileDto>("/users/me", {
          ctx: headersCtx(),
          onTokenRefreshed: applyAuthResponse,
        }),
      ]);
      setSessions(sessRes.data);
      setFullName(me.full_name);
      setFullNameAr(me.full_name_ar ?? "");
      setPreferredLocale(me.preferred_locale);
      setThemePref(me.theme_preference);

      if (me.patient_id) {
        const { data: consentRes } = await apiRequest<{ data: ConsentRecordDto[] }>("/consents/records", {
          ctx: headersCtx(),
          onTokenRefreshed: applyAuthResponse,
        });
        setConsents(consentRes.data);
      }
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load account settings");
    }
  }, [user, headersCtx, applyAuthResponse]);

  useEffect(() => {
    loadAccountData();
  }, [loadAccountData]);

  async function handleSavePrefs(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setStatusMsg(null);
    try {
      await apiRequest<UserProfileDto>("/users/me", {
        method: "PATCH",
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
        body: {
          full_name: fullName,
          full_name_ar: fullNameAr || null,
          preferred_locale: preferredLocale,
          theme_preference: themePref,
        },
      });
      setLocale(preferredLocale);
      setPreference(themePref);
      setStatusMsg("Profile and UI preferences saved.");
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Update failed");
    }
  }

  async function handleRevokeSession(sessionId: string) {
    setError(null);
    try {
      await apiRequest(`/users/me/sessions/${sessionId}`, {
        method: "DELETE",
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      setSessions((prev) => prev.filter((s) => s.id !== sessionId));
      setStatusMsg("Device session revoked immediately.");
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Could not revoke session");
    }
  }

  async function handleRevokeConsent(recordId: string) {
    setError(null);
    try {
      await apiRequest(`/consents/records/${recordId}/revoke`, {
        method: "POST",
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      setStatusMsg("Consent record revoked.");
      loadAccountData();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Could not revoke consent");
    }
  }

  return (
    <AppShell screenId="SCR-008" title={t("account.title")}>
      {!user ? (
        <StateView
          state="empty"
          title="Sign in to manage account security"
          action={<Button onClick={() => router.push("/login")}>{t("nav.signIn")}</Button>}
        />
      ) : (
        <div style={{ display: "grid", gap: "1.25rem", gridTemplateColumns: "repeat(auto-fit, minmax(340px, 1fr))" }}>
          {error && <div style={{ gridColumn: "1 / -1" }}><Banner tone="critical">{error}</Banner></div>}
          {statusMsg && <div style={{ gridColumn: "1 / -1" }}><Banner tone="success">{statusMsg}</Banner></div>}

          <Card title="Profile & Localization" subtitle="Bilingual EN/AR RTL and Light/Dark preferences">
            <form onSubmit={handleSavePrefs} style={{ display: "flex", flexDirection: "column", gap: "0.85rem" }}>
              <TextField label="Full Name" value={fullName} onChange={(e) => setFullName(e.target.value)} />
              <TextField label="Arabic Name" value={fullNameAr} onChange={(e) => setFullNameAr(e.target.value)} />
              <label style={{ display: "flex", flexDirection: "column", gap: "0.3rem", fontSize: "0.875rem" }}>
                <span style={{ fontWeight: 600 }}>Language</span>
                <select className="m3-input" value={preferredLocale} onChange={(e) => setPreferredLocale(e.target.value as "en" | "ar")}>
                  <option value="en">English (LTR)</option>
                  <option value="ar">العربية (RTL)</option>
                </select>
              </label>
              <label style={{ display: "flex", flexDirection: "column", gap: "0.3rem", fontSize: "0.875rem" }}>
                <span style={{ fontWeight: 600 }}>Theme</span>
                <select className="m3-input" value={themePref} onChange={(e) => setThemePref(e.target.value as ThemePreference)}>
                  <option value="System">System</option>
                  <option value="Light">Light</option>
                  <option value="Dark">Dark</option>
                </select>
              </label>
              <Button type="submit">{t("common.save")}</Button>
            </form>
          </Card>

          <MfaSecurityCard
            user={user}
            onSuccess={(msg) => setStatusMsg(msg)}
            onError={(msg) => setError(msg || null)}
            onReload={loadAccountData}
          />
          <ActiveSessionsCard sessions={sessions} onRevoke={handleRevokeSession} />
          <ConsentHistoryCard consents={consents} onRevoke={handleRevokeConsent} />
        </div>
      )}
    </AppShell>
  );
}
