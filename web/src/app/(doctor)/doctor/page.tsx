"use client";

import React, { useEffect, useState } from "react";
import Link from "next/link";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import type { DoctorDashboardDto } from "@/features/identity-tenancy/types";

export default function DoctorDashboardPage() {
  const { user, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t } = useI18n();
  const [data, setData] = useState<DoctorDashboardDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (isHydrating || !user) return;
    setLoading(true);
    apiRequest<DoctorDashboardDto>("/doctors/me/dashboard", {
      ctx: headersCtx(),
      onTokenRefreshed: applyAuthResponse,
    })
      .then((res) => setData(res.data))
      .catch((err) => setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load doctor dashboard"))
      .finally(() => setLoading(false));
  }, [applyAuthResponse, headersCtx, isHydrating, user]);

  return (
    <AppShell title={t("scr.028.title")} screenId="SCR-028">
      <WorkspaceGuard>
        <div style={{ display: "grid", gap: "1.25rem" }}>
          {error && <Banner tone="critical">{error}</Banner>}
          {loading && <StateView state="loading" title={t("scr.028.loading")} />}

          {!loading && data && (
            <>
              {(data.license_expiry_warning || data.verification_status !== "Approved") && (
                <Banner
                  tone={data.verification_status === "Approved" ? "warning" : "critical"}
                  action={
                    <Link href="/doctor/credentials">
                      <Button variant="tonal">{t("scr.028.manageLicense")}</Button>
                    </Link>
                  }
                >
                  {t("scr.028.licenseStatus")}: <strong>{data.verification_status}</strong> ·{" "}
                  {t("scr.028.expiresOn")} <strong>{data.license_expires_at}</strong>.
                </Banner>
              )}

              <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(210px, 1fr))", gap: "1rem" }}>
                <Card title={t("scr.028.todayAppts")}>
                  <div style={{ fontSize: "2rem", fontWeight: 800, color: "var(--m3-primary)" }}>
                    {data.today_appointments_count}
                  </div>
                </Card>
                <Card title={t("scr.028.waitingRoom")}>
                  <div style={{ fontSize: "2rem", fontWeight: 800 }}>{data.waiting_room_count}</div>
                </Card>
                <Card title={t("scr.028.urgentLabs")}>
                  <div style={{ fontSize: "2rem", fontWeight: 800, color: data.urgent_abnormal_labs_count > 0 ? "var(--clinical-critical)" : "inherit" }}>
                    {data.urgent_abnormal_labs_count}
                  </div>
                </Card>
                <Card title={t("scr.028.pendingAsync")}>
                  <div style={{ fontSize: "2rem", fontWeight: 800 }}>{data.async_evisits_pending_count}</div>
                </Card>
              </div>

              <Card title={t("scr.028.quickActions")} subtitle={t("scr.028.quickActionsSub")}>
                <div style={{ display: "flex", gap: "0.75rem", flexWrap: "wrap", alignItems: "center" }}>
                  <Link href="/doctor/patients"><Button>{t("nav.doctorPatients")}</Button></Link>
                  <Link href="/doctor/credentials"><Button variant="tonal">{t("nav.doctorCredentials")}</Button></Link>
                  <Link href="/doctor/schedule"><Button variant="outlined">{t("nav.doctorSchedule")}</Button></Link>
                  <Link href="/forbidden"><Button variant="outlined">{t("nav.doctorBreakGlass")}</Button></Link>
                  <StatusBadge
                    label={`${t("scr.028.verification")}: ${data.verification_status}`}
                    tone={data.verification_status === "Approved" ? "success" : "warning"}
                  />
                </div>
              </Card>
            </>
          )}
        </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
