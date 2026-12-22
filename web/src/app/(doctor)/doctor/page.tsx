"use client";

import React, { useEffect, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  M3Badge,
  M3Button,
  M3Card,
  M3Row,
  M3SafetyBanner,
  M3StateView,
  M3StatsGrid,
  M3StatusBadge,
} from "@/components/m3";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { useWorkspaceMode } from "@/lib/workspace-mode";
import { AppShell } from "@/ui/AppShell";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import type { DoctorDashboardDto } from "@/features/identity-tenancy/types";

export default function DoctorDashboardPage() {
  const router = useRouter();
  const { user, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { locale, t } = useI18n();
  const { doctorMode } = useWorkspaceMode();
  const ar = locale === "ar";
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
      .catch((err) =>
        setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load doctor dashboard"),
      )
      .finally(() => setLoading(false));
  }, [applyAuthResponse, headersCtx, isHydrating, user]);

  const isLite = doctorMode === "lite";
  const title = ar ? "الجدول اليومي" : "Daily Queue";

  return (
    <AppShell title={title}>
      <WorkspaceGuard>
        <div className="grid gap-4">
          {error && <M3SafetyBanner variant="critical" title={error} />}
          {loading && <M3StateView variant="loading" title={t("scr.028.loading")} />}

          {!loading && data && isLite && (
            /* 1:1 Figma 69:1222 — Doctor Companion Mobile (Lite Mode) */
            <div className="grid gap-3">
              <section className="grid gap-1 rounded-m3-lg bg-primary-container p-4 text-on-primary-container">
                <strong className="text-title-md">
                  {ar
                    ? `${data.today_appointments_count} زيارات اليوم · ${data.waiting_room_count} في الانتظار`
                    : `${data.today_appointments_count} Visits Today · ${data.waiting_room_count} Waiting`}
                </strong>
                <p className="text-body-sm opacity-90">
                  {ar
                    ? "انقر على غرفة الانتظار لإدخال المريض التالي مباشرة."
                    : "Tap Admit Video Call to start with your next waiting patient."}
                </p>
              </section>

              <div className="flex flex-wrap gap-2">
                <M3Badge tone="success">
                  {ar ? `${data.waiting_room_count} في الانتظار` : `${data.waiting_room_count} Waiting`}
                </M3Badge>
                <M3Badge tone={data.urgent_abnormal_labs_count > 0 ? "warning" : "neutral"}>
                  {ar ? `${data.urgent_abnormal_labs_count} تحاليل عاجلة` : `${data.urgent_abnormal_labs_count} Urgent Labs`}
                </M3Badge>
                <M3Badge tone="primary">
                  {ar ? `${data.async_evisits_pending_count} رسائل` : `${data.async_evisits_pending_count} Messages`}
                </M3Badge>
              </div>

              <M3Row
                icon="science"
                title={ar ? "مراجعة التحاليل العاجلة" : "Urgent Lab Alerts"}
                detail={
                  ar
                    ? `${data.urgent_abnormal_labs_count} نتيجة بانتظار الاعتماد · اضغط للمراجعة`
                    : `${data.urgent_abnormal_labs_count} result(s) awaiting review · Tap to open`
                }
                onClick={() => router.push("/doctor/labs")}
              />

              <p className="pt-1 text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">
                {ar ? "التالي اليوم" : "UP NEXT TODAY"}
              </p>
              <div className="grid gap-2">
                <M3Row
                  icon="videocam"
                  title={ar ? "غرفة الانتظار الافتراضية" : "Virtual Waiting Room"}
                  detail={ar ? `${data.waiting_room_count} مرضى جاهزون للاستشارة` : `${data.waiting_room_count} patient(s) ready to admit`}
                  aside={<M3StatusBadge status="Waiting" locale={locale} />}
                  onClick={() => router.push("/doctor/waiting-room")}
                />
                <M3Row
                  icon="medication"
                  title={ar ? "كتابة وصفة طبية سريعة" : "Write Quick Prescription"}
                  detail={ar ? "إصدار وصفة موقّعة مع فحص تلقائي للحساسية" : "Sign prescription with automatic allergy safety check"}
                  onClick={() => router.push("/doctor/prescriptions")}
                />
                <M3Row
                  icon="warning"
                  title={ar ? "الوصول الطارئ لملف المريض" : "Emergency Chart Access"}
                  detail={ar ? "وصول سريع لمدة ٦٠ دقيقة مسجل في التدقيق" : "Audited 60-minute emergency read-only patient record"}
                  onClick={() => router.push("/forbidden")}
                />
              </div>

              <div className="pt-2">
                <M3Button
                  variant="filled"
                  icon="videocam"
                  fullWidth
                  onClick={() => router.push("/doctor/waiting-room")}
                >
                  {ar ? "بدء الاستشارة المرئية" : "Admit Video Call"}
                </M3Button>
              </div>
            </div>
          )}

          {!loading && data && !isLite && (
            /* Full Mode — Responsive Desktop / Tablet / Mobile Console */
            <>
              {(data.license_expiry_warning || data.verification_status !== "Approved") && (
                <M3SafetyBanner
                  variant={data.verification_status === "Approved" ? "warning" : "critical"}
                  title={`${t("scr.028.licenseStatus")}: ${data.verification_status}`}
                  description={`${t("scr.028.expiresOn")} ${data.license_expires_at}`}
                  action={
                    <Link href="/doctor/credentials">
                      <M3Button variant="tonal">{t("scr.028.manageLicense")}</M3Button>
                    </Link>
                  }
                />
              )}

              <M3StatsGrid
                items={[
                  {
                    label: t("scr.028.todayAppts"),
                    value: data.today_appointments_count,
                    detail: ar ? "مواعيد اليوم" : "Scheduled today",
                    tone: "primary",
                  },
                  {
                    label: t("scr.028.waitingRoom"),
                    value: data.waiting_room_count,
                    detail: ar ? "جاهزون للدخول" : "Ready to admit",
                    tone: "success",
                    onClick: () => router.push("/doctor/waiting-room"),
                  },
                  {
                    label: t("scr.028.urgentLabs"),
                    value: data.urgent_abnormal_labs_count,
                    detail: ar ? "تتطلب مراجعة" : "Needs review",
                    tone: data.urgent_abnormal_labs_count > 0 ? "error" : undefined,
                    onClick: () => router.push("/doctor/labs"),
                  },
                  {
                    label: t("scr.028.pendingAsync"),
                    value: data.async_evisits_pending_count,
                    detail: ar ? "رسائل المتابعة" : "Message follow-ups",
                    onClick: () => router.push("/doctor/async-visits"),
                  },
                ]}
              />

              <M3Card
                variant="outlined"
                title={t("scr.028.quickActions")}
                aside={
                  <M3StatusBadge
                    status={data.verification_status === "Approved" ? "Active" : "Pending"}
                    locale={locale}
                  />
                }
              >
                <div className="flex flex-wrap items-center gap-2.5">
                  <Link href="/doctor/waiting-room">
                    <M3Button variant="filled" icon="videocam">
                      {ar ? "غرفة الانتظار" : "Waiting Room"}
                    </M3Button>
                  </Link>
                  <Link href="/doctor/patients">
                    <M3Button variant="tonal" icon="person">
                      {t("nav.doctorPatients")}
                    </M3Button>
                  </Link>
                  <Link href="/doctor/schedule">
                    <M3Button variant="outlined" icon="calendar">
                      {t("nav.doctorSchedule")}
                    </M3Button>
                  </Link>
                  <Link href="/doctor/prescriptions">
                    <M3Button variant="outlined" icon="medication">
                      {ar ? "الوصفات" : "Prescriptions"}
                    </M3Button>
                  </Link>
                  <Link href="/doctor/credentials">
                    <M3Button variant="outlined" icon="verified">
                      {t("nav.doctorCredentials")}
                    </M3Button>
                  </Link>
                  <Link href="/forbidden">
                    <M3Button variant="neutral" icon="warning">
                      {t("nav.doctorBreakGlass")}
                    </M3Button>
                  </Link>
                </div>
              </M3Card>
            </>
          )}
        </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
