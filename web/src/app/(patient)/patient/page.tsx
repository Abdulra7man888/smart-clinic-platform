"use client";

import React, { useEffect, useState } from "react";
import Link from "next/link";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import type { PatientDashboardDto } from "@/features/identity-tenancy/types";

export default function PatientDashboardPage() {
  const { user, activePatientProfileId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t } = useI18n();
  const [data, setData] = useState<PatientDashboardDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (isHydrating || !user) return;
    setLoading(true);
    apiRequest<PatientDashboardDto>("/patients/me/dashboard", {
      ctx: headersCtx(),
      onTokenRefreshed: applyAuthResponse,
    })
      .then((res) => setData(res.data))
      .catch((err) => setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load patient dashboard"))
      .finally(() => setLoading(false));
  }, [activePatientProfileId, applyAuthResponse, headersCtx, isHydrating, user]);

  return (
    <AppShell title={t("scr.010.title")} screenId="SCR-010">
      <WorkspaceGuard>
        <div style={{ display: "grid", gap: "1.25rem" }}>
          {error && <Banner tone="critical">{error}</Banner>}
          {activePatientProfileId && user?.patient_id && activePatientProfileId !== user.patient_id && (
            <Banner
              tone="info"
              action={
                <Link href="/patient/dependents">
                  <Button variant="tonal">{t("scr.010.switchProfile")}</Button>
                </Link>
              }
            >
              {t("scr.010.dependentBanner")} <code>{activePatientProfileId.slice(0, 8)}</code>.
            </Banner>
          )}

          {loading && <StateView state="loading" title={t("scr.010.loading")} />}

          {!loading && data && (
            <>
              <Card title={t("scr.010.upcomingTitle")} subtitle={t("scr.010.upcomingSubtitle")}>
                {data.next_appointment ? (
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: "0.75rem" }}>
                    <div>
                      <strong>{data.next_appointment.appointment_number}</strong> · {data.next_appointment.visit_type}
                      <div style={{ fontSize: "0.85rem", color: "var(--m3-on-surface-variant)" }}>
                        {new Date(data.next_appointment.scheduled_start_at).toLocaleString()}
                      </div>
                    </div>
                    <div style={{ display: "flex", gap: "0.5rem", alignItems: "center", flexWrap: "wrap" }}>
                      <StatusBadge label={data.next_appointment.status} tone="success" />
                      <Link href={`/patient/appointments/${data.next_appointment.id}/triage`}>
                        <Button variant="tonal">{t("scr.014.preVisitTriage")}</Button>
                      </Link>
                    </div>
                  </div>
                ) : (
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: "0.75rem" }}>
                    <span style={{ color: "var(--m3-on-surface-variant)" }}>{t("scr.010.noUpcoming")}</span>
                    <Link href="/patient/doctors"><Button>{t("scr.010.findDoctor")}</Button></Link>
                  </div>
                )}
              </Card>

              <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(190px, 1fr))", gap: "1rem" }}>
                <Card title={t("scr.010.pendingTriage")}>
                  <div style={{ fontSize: "2rem", fontWeight: 800, color: "var(--m3-primary)" }}>{data.pending_triage_count}</div>
                </Card>
                <Card title={t("scr.010.unpaidInvoices")}>
                  <div style={{ fontSize: "2rem", fontWeight: 800 }}>{data.unpaid_invoices_count}</div>
                </Card>
                <Card title={t("scr.010.activeRx")}>
                  <div style={{ fontSize: "2rem", fontWeight: 800 }}>{data.active_prescriptions_count}</div>
                </Card>
                <Card title={t("scr.010.unreadNotifs")}>
                  <div style={{ fontSize: "2rem", fontWeight: 800 }}>{data.unread_notifications_count}</div>
                </Card>
              </div>

              <Card title={t("scr.010.quickActions")}>
                <div style={{ display: "flex", gap: "0.75rem", flexWrap: "wrap" }}>
                  <Link href="/patient/doctors"><Button>{t("scr.010.bookAppointment")}</Button></Link>
                  <Link href="/patient/appointments"><Button variant="tonal">{t("scr.010.myAppointments")}</Button></Link>
                  <Link href="/patient/profile"><Button variant="tonal">{t("scr.010.healthProfile")}</Button></Link>
                  <Link href="/patient/dependents"><Button variant="outlined">{t("scr.010.dependents")}</Button></Link>
                  <Link href="/account"><Button variant="outlined">{t("nav.account")}</Button></Link>
                </div>
              </Card>
            </>
          )}
        </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
