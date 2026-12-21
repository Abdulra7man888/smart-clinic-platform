"use client";

import React from "react";
import { Button, Card, StatusBadge } from "@/ui/primitives";
import type { ConsentRecordDto, UserSessionDto } from "@/lib/api-client";

export function ActiveSessionsCard({
  sessions,
  onRevoke,
}: {
  sessions: UserSessionDto[];
  onRevoke: (sessionId: string) => void;
}) {
  return (
    <Card
      title="Active Device Sessions"
      subtitle="Rotating SHA-256 refresh tokens — revoking invalidates access tokens immediately"
    >
      {sessions.length === 0 ? (
        <p style={{ color: "var(--m3-on-surface-variant)", margin: 0 }}>No active sessions.</p>
      ) : (
        <ul style={{ listStyle: "none", padding: 0, margin: 0, display: "flex", flexDirection: "column", gap: "0.7rem" }}>
          {sessions.map((s) => (
            <li
              key={s.id}
              style={{
                display: "flex",
                justifyContent: "space-between",
                alignItems: "center",
                padding: "0.7rem",
                borderRadius: "var(--m3-radius-sm)",
                background: "var(--m3-surface-container-low)",
              }}
            >
              <div>
                <div style={{ fontWeight: 600, fontSize: "0.9rem" }}>
                  {s.device_name || "Web Session"}{" "}
                  {s.is_current && <StatusBadge label="Current" tone="success" />}
                </div>
                <div style={{ fontSize: "0.78rem", color: "var(--m3-on-surface-variant)" }}>
                  {s.ip_address || "IP hidden"} · Active {new Date(s.last_active_at).toLocaleString()}
                </div>
              </div>
              <Button
                variant="outlined"
                style={{ padding: "0.35rem 0.7rem", fontSize: "0.78rem" }}
                onClick={() => onRevoke(s.id)}
              >
                Revoke
              </Button>
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}

export function ConsentHistoryCard({
  consents,
  onRevoke,
}: {
  consents: ConsentRecordDto[];
  onRevoke: (recordId: string) => void;
}) {
  if (consents.length === 0) return null;
  return (
    <Card
      title="Signed Digital Consents"
      subtitle="Append-only regulatory history (one-time revocation supported)"
    >
      <ul style={{ listStyle: "none", padding: 0, margin: 0, display: "flex", flexDirection: "column", gap: "0.65rem" }}>
        {consents.map((c) => (
          <li
            key={c.id}
            style={{
              display: "flex",
              justifyContent: "space-between",
              alignItems: "center",
              padding: "0.7rem",
              borderRadius: "var(--m3-radius-sm)",
              background: "var(--m3-surface-container-low)",
            }}
          >
            <div>
              <div style={{ fontWeight: 600, fontSize: "0.88rem" }}>
                {c.consent_type} v{c.policy_version}
              </div>
              <div style={{ fontSize: "0.78rem", color: "var(--m3-on-surface-variant)" }}>
                Signed {new Date(c.signed_at).toLocaleString()}
              </div>
            </div>
            {c.revoked_at ? (
              <StatusBadge label="Revoked" tone="warning" />
            ) : (
              <Button
                variant="outlined"
                style={{ padding: "0.35rem 0.7rem", fontSize: "0.78rem" }}
                onClick={() => onRevoke(c.id)}
              >
                Revoke
              </Button>
            )}
          </li>
        ))}
      </ul>
    </Card>
  );
}
