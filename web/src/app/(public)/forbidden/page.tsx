"use client";

import React, { useState } from "react";
import { useRouter } from "next/navigation";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StatusBadge, TextField } from "@/ui/primitives";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { ApiClientError, apiRequest, type BreakGlassEventDto } from "@/lib/api-client";

interface LookupResult {
  patient_id: string;
  mrn: string;
  patient_initials: string;
  has_care_relationship: boolean;
}

export default function ScreenSCR007Page() {
  const router = useRouter();
  const { user, headersCtx, applyAuthResponse, setActiveBreakGlass } = useAuth();
  const { t } = useI18n();

  const [mrn, setMrn] = useState("");
  const [nationalId, setNationalId] = useState("");
  const [lookupResult, setLookupResult] = useState<LookupResult | null>(null);
  const [justification, setJustification] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [activated, setActivated] = useState<BreakGlassEventDto | null>(null);

  const isClinician = user?.role === "Doctor" || user?.role === "Nurse";

  async function handleLookup(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setLookupResult(null);
    setLoading(true);
    try {
      const { data } = await apiRequest<LookupResult>("/compliance/break-glass/lookup", {
        method: "POST",
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
        body: {
          mrn: mrn.trim() || null,
          national_id_value: nationalId.trim() || null,
        },
      });
      setLookupResult(data);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Emergency lookup failed");
    } finally {
      setLoading(false);
    }
  }

  async function handleActivate(e: React.FormEvent) {
    e.preventDefault();
    if (!lookupResult) return;
    setError(null);
    setLoading(true);
    try {
      const { data } = await apiRequest<BreakGlassEventDto>("/compliance/break-glass", {
        method: "POST",
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
        body: {
          patient_id: lookupResult.patient_id,
          clinical_justification: justification,
        },
      });
      setActivated(data);
      setActiveBreakGlass({
        id: data.id,
        patientId: data.patient_id,
        expiresAt: data.expires_at,
      });
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to activate Break-Glass");
    } finally {
      setLoading(false);
    }
  }

  return (
    <AppShell screenId="SCR-007" title={t("bg.title")}>
      <div style={{ maxWidth: 680, margin: "1rem auto", display: "flex", flexDirection: "column", gap: "1rem" }}>
        <Banner tone="critical">
          Zero-Trust ReBAC Enforcement: Direct access to unassigned patient charts is blocked and audited
          (`ReBACDenied403`).
        </Banner>

        {error && <Banner tone="critical">{error}</Banner>}
        {activated && (
          <Banner
            tone="warning"
            action={
              <Button
                variant="filled"
                onClick={() => router.push(`/doctor/patients/${activated.patient_id}/chart`)}
              >
                Open Read-Only Chart
              </Button>
            }
          >
            Break-Glass Read-Only EHR session active (Audit ID: {activated.audit_log_id.slice(0, 8)}…).
            Clinic Admin has been alerted.
          </Banner>
        )}

        {isClinician ? (
          <>
            <Card
              title="1. Emergency Patient Lookup (Doctor / Nurse Only)"
              subtitle="Rate-limited (10/min) & audit-logged exact MRN or HMAC National ID match. Returns minimal initials only."
            >
              <form onSubmit={handleLookup} style={{ display: "flex", flexDirection: "column", gap: "0.9rem" }}>
                <TextField
                  label="Medical Record Number (MRN)"
                  value={mrn}
                  onChange={(e) => setMrn(e.target.value)}
                  placeholder="MRN-..."
                />
                <TextField
                  label="Or National ID / Iqama (HMAC Blind Index — never logged)"
                  value={nationalId}
                  onChange={(e) => setNationalId(e.target.value)}
                  placeholder="10XXXXXXXX"
                />
                <Button type="submit" variant="tonal" disabled={loading || (!mrn.trim() && !nationalId.trim())}>
                  {loading ? t("common.loading") : t("bg.lookupBtn")}
                </Button>
              </form>
            </Card>

            {lookupResult && (
              <Card
                title="2. Activate Time-Boxed Read-Only Break-Glass Override"
                subtitle="Writes mandatory 1:1 Critical AuditLog and triggers immediate Admin compliance alert."
              >
                <div style={{ display: "flex", gap: "0.6rem", alignItems: "center", marginBottom: "1rem" }}>
                  <strong>Patient Initials: {lookupResult.patient_initials}</strong>
                  <StatusBadge label={`MRN: ${lookupResult.mrn}`} />
                  <StatusBadge
                    label={lookupResult.has_care_relationship ? "Existing Care Relation" : "No Care Relation"}
                    tone={lookupResult.has_care_relationship ? "success" : "warning"}
                  />
                </div>
                <form onSubmit={handleActivate} style={{ display: "flex", flexDirection: "column", gap: "0.9rem" }}>
                  <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
                    <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>
                      Clinical Justification (minimum 15 characters, immutable audit evidence)
                    </span>
                    <textarea
                      className="m3-input"
                      rows={3}
                      required
                      minLength={15}
                      value={justification}
                      onChange={(e) => setJustification(e.target.value)}
                      placeholder="e.g., Unresponsive ED patient requiring immediate allergy and active medication review."
                    />
                  </label>
                  <Button
                    type="submit"
                    variant="critical"
                    disabled={loading || justification.trim().length < 15}
                  >
                    {loading ? t("common.loading") : t("bg.activateBtn")}
                  </Button>
                </form>
              </Card>
            )}
          </>
        ) : (
          <Card title="Access Restricted">
            <p style={{ margin: 0, color: "var(--m3-on-surface-variant)" }}>
              Break-Glass emergency EHR override is strictly limited to authorized clinicians (Doctor / Nurse).
            </p>
          </Card>
        )}
      </div>
    </AppShell>
  );
}
