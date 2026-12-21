"use client";

import React, { useState } from "react";
import Link from "next/link";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, TextField } from "@/ui/primitives";
import { useI18n } from "@/lib/i18n";
import { ApiClientError, apiRequest } from "@/lib/api-client";

export default function ScreenSCR003Page() {
  const { t, locale } = useI18n();
  const [identifier, setIdentifier] = useState("");
  const [channel, setChannel] = useState<"Email" | "SMS">("Email");
  const [requested, setRequested] = useState(false);
  const [token, setToken] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [done, setDone] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function handleRequest(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setLoading(true);
    try {
      await apiRequest("/auth/password-reset/request", {
        method: "POST",
        ctx: { accessToken: null, locale },
        body: { identifier, channel },
      });
      setRequested(true);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Reset request failed");
    } finally {
      setLoading(false);
    }
  }

  async function handleConfirm(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setLoading(true);
    try {
      await apiRequest("/auth/password-reset/confirm", {
        method: "POST",
        ctx: { accessToken: null, locale },
        body: { token, new_password: newPassword },
      });
      setDone(true);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Could not reset password");
    } finally {
      setLoading(false);
    }
  }

  return (
    <AppShell screenId="SCR-003" title={t("auth.resetTitle")}>
      <div style={{ maxWidth: 460, margin: "1.5rem auto", display: "flex", flexDirection: "column", gap: "1rem" }}>
        {error && <Banner tone="critical">{error}</Banner>}
        {done && (
          <Banner tone="success">
            Password updated and all active device sessions revoked. <Link href="/login">Sign in now</Link>
          </Banner>
        )}

        {!requested ? (
          <Card title={t("auth.resetTitle")} subtitle={t("auth.resetSubtitle")}>
            <form onSubmit={handleRequest} style={{ display: "flex", flexDirection: "column", gap: "1rem" }}>
              <TextField
                label={t("auth.identifier")}
                required
                value={identifier}
                onChange={(e) => setIdentifier(e.target.value)}
              />
              <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
                <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Channel</span>
                <select
                  className="m3-input"
                  value={channel}
                  onChange={(e) => setChannel(e.target.value as "Email" | "SMS")}
                >
                  <option value="Email">Email</option>
                  <option value="SMS">SMS</option>
                </select>
              </label>
              <Button type="submit" disabled={loading}>
                {loading ? t("common.loading") : "Send Reset Code"}
              </Button>
            </form>
          </Card>
        ) : (
          <Card
            title="Confirm Password Reset"
            subtitle="If an active account matches your identifier, a one-time reset token was dispatched."
          >
            <form onSubmit={handleConfirm} style={{ display: "flex", flexDirection: "column", gap: "1rem" }}>
              <TextField label="Reset Token" required value={token} onChange={(e) => setToken(e.target.value)} />
              <TextField
                label="New Password (min 12 chars)"
                type="password"
                required
                minLength={12}
                value={newPassword}
                onChange={(e) => setNewPassword(e.target.value)}
              />
              <Button type="submit" disabled={loading || done}>
                {loading ? t("common.loading") : "Update Password"}
              </Button>
            </form>
          </Card>
        )}
      </div>
    </AppShell>
  );
}
