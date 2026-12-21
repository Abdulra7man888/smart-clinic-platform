"use client";

import React, { useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge } from "@/ui/primitives";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { ApiClientError, apiRequest, type ConsentTemplateDto } from "@/lib/api-client";

export default function ScreenSCR004Page() {
  const router = useRouter();
  const { user, activePatientProfileId, headersCtx, applyAuthResponse, workspaceHomeForRole } = useAuth();
  const { t, locale } = useI18n();

  const [templates, setTemplates] = useState<ConsentTemplateDto[]>([]);
  const [checked, setChecked] = useState<Record<string, boolean>>({});
  const [loading, setLoading] = useState(true);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!user) {
      setLoading(false);
      return;
    }
    apiRequest<{ pending_templates: ConsentTemplateDto[] }>("/consents/pending", {
      ctx: headersCtx(),
      onTokenRefreshed: applyAuthResponse,
    })
      .then(({ data }) => {
        setTemplates(data.pending_templates);
      })
      .catch((err) => {
        setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load mandatory consents");
      })
      .finally(() => setLoading(false));
  }, [user, headersCtx, applyAuthResponse]);

  async function handleSignAll() {
    const patientId = activePatientProfileId ?? user?.patient_id;
    if (!patientId) {
      setError("No active patient profile selected.");
      return;
    }
    setSubmitting(true);
    setError(null);
    try {
      for (const tpl of templates) {
        await apiRequest("/consents/records", {
          method: "POST",
          ctx: headersCtx(),
          onTokenRefreshed: applyAuthResponse,
          body: {
            patient_id: patientId,
            consent_template_id: tpl.id,
            accepted: true,
          },
        });
      }
      router.push(workspaceHomeForRole(user?.role));
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to record digital consent");
    } finally {
      setSubmitting(false);
    }
  }

  const allChecked = templates.length > 0 && templates.every((tpl) => checked[tpl.id]);

  return (
    <AppShell screenId="SCR-004" title={t("consent.title")}>
      <div style={{ maxWidth: 760, margin: "1rem auto", display: "flex", flexDirection: "column", gap: "1rem" }}>
        {error && <Banner tone="critical">{error}</Banner>}

        {loading ? (
          <StateView state="loading" title={t("common.loading")} />
        ) : !user ? (
          <StateView
            state="empty"
            title="Authentication Required"
            description="Sign in to review and sign mandatory digital consent policies."
            action={<Button onClick={() => router.push("/login")}>{t("nav.signIn")}</Button>}
          />
        ) : templates.length === 0 ? (
          <StateView
            state="empty"
            title="All Mandatory Consents Are Up to Date"
            description="You have signed the latest Telemedicine and Privacy Policy versions."
            action={
              <Button onClick={() => router.push(workspaceHomeForRole(user.role))}>
                Continue to Workspace
              </Button>
            }
          />
        ) : (
          <>
            <Banner tone="warning">{t("consent.subtitle")}</Banner>
            {templates.map((tpl) => (
              <Card
                key={tpl.id}
                title={locale === "ar" ? tpl.title_ar : tpl.title}
                subtitle={`Type: ${tpl.consent_type} · Version ${tpl.version}`}
              >
                <div style={{ display: "flex", gap: "0.5rem", marginBottom: "0.75rem" }}>
                  <StatusBadge label={`v${tpl.version}`} />
                  {tpl.is_mandatory && <StatusBadge label="Mandatory" tone="warning" />}
                </div>
                <div
                  style={{
                    maxHeight: 200,
                    overflowY: "auto",
                    padding: "0.9rem",
                    borderRadius: "var(--m3-radius-sm)",
                    background: "var(--m3-surface-container-low)",
                    whiteSpace: "pre-wrap",
                    fontSize: "0.875rem",
                    lineHeight: 1.55,
                  }}
                >
                  {locale === "ar" ? tpl.body_markdown_ar : tpl.body_markdown}
                </div>
                <label style={{ display: "flex", alignItems: "center", gap: "0.6rem", marginTop: "0.9rem", fontWeight: 600 }}>
                  <input
                    type="checkbox"
                    checked={Boolean(checked[tpl.id])}
                    onChange={(e) => setChecked((prev) => ({ ...prev, [tpl.id]: e.target.checked }))}
                  />
                  <span>I have read and accept this policy version (append-only legal signature).</span>
                </label>
              </Card>
            ))}
            <div style={{ display: "flex", justifyContent: "flex-end" }}>
              <Button disabled={!allChecked || submitting} onClick={handleSignAll}>
                {submitting ? t("common.loading") : t("consent.acceptBtn")}
              </Button>
            </div>
          </>
        )}
      </div>
    </AppShell>
  );
}
