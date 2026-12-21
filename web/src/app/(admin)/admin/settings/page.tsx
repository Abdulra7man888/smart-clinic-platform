"use client";

import React, { useCallback, useEffect, useState } from "react";
import { apiRequest, ApiClientError, type ConsentTemplateDto } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Card, StateView, StatusBadge } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import { ClinicPolicyForm, PublishConsentForm } from "@/features/identity-tenancy/ClinicSettingsForm";
import type { ClinicDto } from "@/features/identity-tenancy/types";

export default function AdminSettingsPage() {
  const { user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t } = useI18n();
  const [clinic, setClinic] = useState<ClinicDto | null>(null);
  const [templates, setTemplates] = useState<ConsentTemplateDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const loadAll = useCallback(async () => {
    if (!user || !activeClinicId) return;
    setLoading(true);
    setError(null);
    try {
      const ctx = headersCtx();
      const [cRes, tRes] = await Promise.all([
        apiRequest<ClinicDto>(`/admin/clinics/${activeClinicId}/settings`, {
          ctx,
          onTokenRefreshed: applyAuthResponse,
        }),
        apiRequest<{ data: ConsentTemplateDto[] }>("/admin/consent-templates", {
          ctx,
          onTokenRefreshed: applyAuthResponse,
        }),
      ]);
      setClinic(cRes.data);
      setTemplates(tRes.data.data);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load governance settings");
    } finally {
      setLoading(false);
    }
  }, [activeClinicId, applyAuthResponse, headersCtx, user]);

  useEffect(() => {
    if (!isHydrating && user && activeClinicId) void loadAll();
  }, [activeClinicId, isHydrating, loadAll, user]);

  return (
    <AppShell title={t("scr.062.title")} screenId="SCR-062">
      <WorkspaceGuard requireClinic>
      <div style={{ display: "grid", gap: "1.25rem" }}>
        {error && <Banner tone="critical">{error}</Banner>}
        {notice && <Banner tone="success">{notice}</Banner>}
        {loading && <StateView state="loading" title="Loading clinic governance settings..." />}

        {!loading && clinic && (
          <>
            <Card
              title={`${clinic.name} — Policy & Compliance Settings`}
              subtitle="Break-Glass TTL (15–60 min), cancellation windows, and statutory retention years (writes SystemConfigChanged AuditLog)."
            >
              <ClinicPolicyForm
                clinic={clinic}
                busy={busy}
                onSave={async (payload) => {
                  setBusy(true);
                  setError(null);
                  setNotice(null);
                  try {
                    const updated = await apiRequest<ClinicDto>(`/admin/clinics/${clinic.id}/settings`, {
                      method: "PATCH",
                      body: payload,
                      ctx: headersCtx(),
                      onTokenRefreshed: applyAuthResponse,
                    });
                    setClinic(updated.data);
                    setNotice("Clinic compliance settings saved and audited.");
                  } catch (err) {
                    setError(err instanceof ApiClientError ? err.problem.detail : "Update failed");
                  } finally {
                    setBusy(false);
                  }
                }}
              />
            </Card>

            <Card title={`Versioned Digital Consent Templates (${templates.length})`} subtitle="Publish bilingual EN/AR consent versions hashed with SHA-256.">
              <div style={{ display: "grid", gap: "0.5rem", marginBottom: "1rem" }}>
                {templates.map((t) => (
                  <div
                    key={t.id}
                    style={{
                      display: "flex",
                      justifyContent: "space-between",
                      alignItems: "center",
                      padding: "0.6rem 0.75rem",
                      borderBottom: "1px solid var(--m3-outline-variant)",
                    }}
                  >
                    <div>
                      <strong>{t.title}</strong> ({t.consent_type} v{t.version}) · <span dir="rtl">{t.title_ar}</span>
                      <div style={{ fontSize: "0.78rem", color: "var(--m3-on-surface-variant)" }}>
                        SHA-256: <code>{t.document_hash.slice(0, 16)}…</code>
                      </div>
                    </div>
                    <div style={{ display: "flex", gap: "0.4rem" }}>
                      {t.is_mandatory && <StatusBadge label="Mandatory" tone="warning" />}
                      <StatusBadge label={t.is_active ? "Active" : "Inactive"} tone={t.is_active ? "success" : "neutral"} />
                    </div>
                  </div>
                ))}
              </div>

              <PublishConsentForm
                busy={busy}
                onPublish={async (payload) => {
                  setBusy(true);
                  setError(null);
                  setNotice(null);
                  try {
                    await apiRequest("/admin/consent-templates", {
                      method: "POST",
                      body: payload,
                      ctx: headersCtx(),
                      onTokenRefreshed: applyAuthResponse,
                    });
                    setNotice("New bilingual consent template version published.");
                    await loadAll();
                  } catch (err) {
                    setError(err instanceof ApiClientError ? err.problem.detail : "Publish failed");
                  } finally {
                    setBusy(false);
                  }
                }}
              />
            </Card>
          </>
        )}
      </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
