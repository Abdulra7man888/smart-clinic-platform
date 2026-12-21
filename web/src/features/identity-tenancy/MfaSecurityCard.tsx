"use client";

import React, { useState } from "react";
import { Button, Card, StatusBadge, TextField } from "@/ui/primitives";
import { ApiClientError, apiRequest, type UserProfileDto } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";

interface Props {
  user: UserProfileDto;
  onSuccess: (msg: string) => void;
  onError: (msg: string) => void;
  onReload: () => void;
}

export function MfaSecurityCard({ user, onSuccess, onError, onReload }: Props) {
  const { headersCtx, applyAuthResponse } = useAuth();
  const [mfaSetup, setMfaSetup] = useState<{
    otpauth_uri: string;
    secret_masked: string;
    backup_codes: string[];
  } | null>(null);
  const [totpCode, setTotpCode] = useState("");
  const [showDisable, setShowDisable] = useState(false);
  const [disablePassword, setDisablePassword] = useState("");
  const [disableTotp, setDisableTotp] = useState("");

  async function handleSetup() {
    onError("");
    try {
      const { data } = await apiRequest<{
        otpauth_uri: string;
        secret_masked: string;
        backup_codes: string[];
      }>("/auth/mfa/setup", {
        method: "POST",
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      setMfaSetup(data);
    } catch (err) {
      onError(err instanceof ApiClientError ? err.problem.detail : "Could not initialize MFA");
    }
  }

  async function handleConfirm(e: React.FormEvent) {
    e.preventDefault();
    onError("");
    try {
      await apiRequest("/auth/mfa/confirm", {
        method: "POST",
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
        body: { totp_code: totpCode },
      });
      setMfaSetup(null);
      setTotpCode("");
      onSuccess("TOTP MFA activated on your account.");
      onReload();
    } catch (err) {
      onError(err instanceof ApiClientError ? err.problem.detail : "Invalid TOTP code");
    }
  }

  async function handleDisable(e: React.FormEvent) {
    e.preventDefault();
    onError("");
    try {
      await apiRequest("/auth/mfa", {
        method: "DELETE",
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
        body: { current_password: disablePassword, totp_code: disableTotp },
      });
      setShowDisable(false);
      setDisablePassword("");
      setDisableTotp("");
      onSuccess("MFA disabled on your account.");
      onReload();
    } catch (err) {
      onError(err instanceof ApiClientError ? err.problem.detail : "Could not disable MFA");
    }
  }

  return (
    <Card
      title="Multi-Factor Authentication (TOTP)"
      subtitle="RFC 6238 authenticator + 8 AEAD-encrypted backup codes"
    >
      <div style={{ display: "flex", alignItems: "center", gap: "0.6rem", marginBottom: "1rem" }}>
        <StatusBadge
          label={user.mfa_enabled ? "MFA Enabled" : "MFA Not Enabled"}
          tone={user.mfa_enabled ? "success" : "warning"}
        />
      </div>

      {!mfaSetup && !showDisable && (
        <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap" }}>
          <Button variant="tonal" onClick={handleSetup}>
            {user.mfa_enabled ? "Re-enroll TOTP Secret" : "Enable Authenticator MFA"}
          </Button>
          {user.mfa_enabled && user.role !== "Admin" && !user.is_platform_admin && (
            <Button variant="outlined" onClick={() => setShowDisable(true)}>
              Disable MFA
            </Button>
          )}
        </div>
      )}

      {mfaSetup && (
        <form onSubmit={handleConfirm} style={{ display: "flex", flexDirection: "column", gap: "0.8rem" }}>
          <div
            style={{
              fontSize: "0.82rem",
              wordBreak: "break-all",
              background: "var(--m3-surface-container-low)",
              padding: "0.65rem",
              borderRadius: "var(--m3-radius-sm)",
            }}
          >
            <div><strong>Masked Secret:</strong> {mfaSetup.secret_masked}</div>
            <div style={{ marginTop: "0.35rem" }}><strong>Provisioning URI:</strong> {mfaSetup.otpauth_uri}</div>
          </div>
          <div style={{ fontSize: "0.8rem" }}>
            <strong>Save these single-use backup codes:</strong>
            <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "0.35rem", marginTop: "0.35rem", fontFamily: "monospace" }}>
              {mfaSetup.backup_codes.map((c) => (
                <span key={c}>{c}</span>
              ))}
            </div>
          </div>
          <TextField
            label="Confirm 6-Digit Authenticator Code"
            required
            maxLength={6}
            value={totpCode}
            onChange={(e) => setTotpCode(e.target.value)}
          />
          <div style={{ display: "flex", gap: "0.5rem" }}>
            <Button type="submit">Confirm & Activate MFA</Button>
            <Button type="button" variant="outlined" onClick={() => setMfaSetup(null)}>Cancel</Button>
          </div>
        </form>
      )}

      {showDisable && (
        <form onSubmit={handleDisable} style={{ display: "flex", flexDirection: "column", gap: "0.8rem" }}>
          <TextField
            label="Current Password"
            type="password"
            required
            value={disablePassword}
            onChange={(e) => setDisablePassword(e.target.value)}
          />
          <TextField
            label="Current 6-Digit TOTP Code"
            required
            maxLength={6}
            value={disableTotp}
            onChange={(e) => setDisableTotp(e.target.value)}
          />
          <div style={{ display: "flex", gap: "0.5rem" }}>
            <Button type="submit" variant="critical">Confirm Disable MFA</Button>
            <Button type="button" variant="outlined" onClick={() => setShowDisable(false)}>Cancel</Button>
          </div>
        </form>
      )}
    </Card>
  );
}
