"use client";

import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import Link from "next/link";
import {
  M3Badge,
  M3BarTrendChart,
  M3Card,
  M3Row,
  M3StateView,
  M3StatsGrid,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { formatMoney } from "@/lib/billing-api";
import { currentMonthRange } from "@/lib/insurance-payouts-api";
import type { AdminKpisDto } from "@/lib/admin-governance-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useClinicRealtime } from "@/lib/ws-client";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

/**
 * SCR-055 — Clinic Admin Operations Overview & Live KPIs (`/admin`).
 * Wired live to `GET /admin/analytics/kpis` and `/ws/v1` `clinic.{clinicId}.compliance_alerts`.
 */
export function AdminOverviewScreen() {
  const { locale } = useI18n();
  const { accessToken, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const initial = currentMonthRange();
  const [dateFrom, setDateFrom] = useState(initial.start);
  const [dateTo, setDateTo] = useState(initial.end);
  const [kpis, setKpis] = useState<AdminKpisDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadKpis = useCallback(async () => {
    if (isHydrating || !accessToken || !activeClinicId) {
      setLoading(false);
      return;
    }
    if (dateTo < dateFrom) {
      setError(L(locale, "End date must be on or after start date.", "يجب أن يكون تاريخ النهاية بعد البداية."));
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const res = await apiRequest<AdminKpisDto>(
        `/admin/analytics/kpis?date_from=${encodeURIComponent(dateFrom)}&date_to=${encodeURIComponent(dateTo)}`,
        { ctx: headersRef.current(), onTokenRefreshed: applyAuthRef.current },
      );
      setKpis(res.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, activeClinicId, dateFrom, dateTo, isHydrating, locale]);

  useEffect(() => {
    void loadKpis();
  }, [loadKpis]);

  const channels = useMemo(
    () => (activeClinicId ? [`clinic.${activeClinicId}.compliance_alerts`] : []),
    [activeClinicId],
  );
  const { status: wsStatus } = useClinicRealtime({
    accessToken,
    channels,
    enabled: !isHydrating && Boolean(accessToken && activeClinicId),
    onEvent: () => {
      void loadKpis();
    },
  });

  return (
    <M3AppShell title={L(locale, "Clinic Overview", "نظرة عامة")} activePath="/admin">
      <div className="grid min-w-0 max-w-full gap-4">
        <div className="flex flex-wrap items-end justify-between gap-2">
          <div className="flex flex-wrap gap-2">
            <M3TextField label={L(locale, "From", "من")} type="date" value={dateFrom} onChange={(e) => setDateFrom(e.target.value)} />
            <M3TextField label={L(locale, "To", "إلى")} type="date" value={dateTo} onChange={(e) => setDateTo(e.target.value)} />
          </div>
          <M3Badge tone={wsStatus === "connected" ? "success" : "neutral"}>
            {wsStatus === "connected" ? L(locale, "Compliance Alerts Live", "تنبيهات الامتثال مباشرة") : L(locale, "Synced", "متزامن")}
          </M3Badge>
        </div>

        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading clinic metrics…", "جارٍ تحميل مؤشرات العيادة…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadKpis()} />
        ) : (
          <>
            <M3StatsGrid
              items={[
                { label: L(locale, "Active Branches", "الفروع النشطة"), value: kpis?.active_branches_count ?? 0, detail: L(locale, `${kpis?.pending_doctor_verifications ?? 0} pending license review`, `${kpis?.pending_doctor_verifications ?? 0} بانتظار اعتماد الترخيص`), tone: "primary" },
                { label: L(locale, "Completed Visits", "الزيارات المكتملة"), value: kpis?.completed_visits ?? 0, detail: L(locale, `No-show rate ${(kpis?.no_show_rate_percent ?? 0).toFixed(1)}%`, `نسبة عدم الحضور ${(kpis?.no_show_rate_percent ?? 0).toFixed(1)}%`), tone: "success" },
                { label: L(locale, "Collected Revenue", "الإيرادات المحصلة"), value: formatMoney(kpis?.total_revenue ?? 0, kpis?.currency), detail: L(locale, `Avg wait ${(kpis?.average_wait_minutes ?? 0).toFixed(1)} min`, `متوسط الانتظار ${(kpis?.average_wait_minutes ?? 0).toFixed(1)} دقيقة`) },
                { label: L(locale, "Emergency Access", "وصول الطوارئ"), value: kpis?.pending_break_glass_reviews ?? 0, detail: L(locale, "Awaiting compliance sign-off", "بانتظار مراجعة الامتثال"), tone: (kpis?.pending_break_glass_reviews ?? 0) > 0 ? "warning" : "success" },
              ]}
            />

            {kpis && (
              <M3BarTrendChart
                title={L(locale, "Clinic Operations Snapshot", "ملخص عمليات العيادة")}
                subtitle={L(locale, `${dateFrom} → ${dateTo}`, `${dateFrom} ← ${dateTo}`)}
                points={[
                  { label: L(locale, "Completed", "مكتملة"), value: kpis.completed_visits },
                  { label: L(locale, "Branches", "الفروع"), value: kpis.active_branches_count },
                  { label: L(locale, "Pending Licenses", "تراخيص معلقة"), value: kpis.pending_doctor_verifications },
                  { label: L(locale, "Emergency Reviews", "مراجعات طارئة"), value: kpis.pending_break_glass_reviews },
                ]}
              />
            )}

            <div className="grid gap-4 @min-[820px]:grid-cols-2">
              <M3Card variant="outlined" title={L(locale, "Governance Shortcuts", "اختصارات الحوكمة")}>
                <div className="grid gap-2.5">
                  <Link href="/admin/organization">
                    <M3Row icon="apartment" title={L(locale, "Branches, Departments & Rooms", "الفروع والأقسام والغرف")} detail={L(locale, "Manage multi-clinic hierarchy", "إدارة هيكل العيادات")} />
                  </Link>
                  <Link href="/admin/doctor-verification">
                    <M3Row icon="verified" title={L(locale, "Doctor License Verification", "اعتماد تراخيص الأطباء")} detail={L(locale, "Approve or reject medical credentials", "مراجعة اعتمادات الأطباء")} status={(kpis?.pending_doctor_verifications ?? 0) > 0 ? <M3Badge tone="warning">{kpis?.pending_doctor_verifications}</M3Badge> : undefined} />
                  </Link>
                  <Link href="/admin/staff">
                    <M3Row icon="group" title={L(locale, "Staff & Role Assignments", "الموظفون والصلاحيات")} detail={L(locale, "Staff accounts & clinic permissions", "حسابات الموظفين والصلاحيات")} />
                  </Link>
                </div>
              </M3Card>

              <M3Card variant="outlined" title={L(locale, "Compliance & Safety", "الامتثال والسلامة")}>
                <div className="grid gap-2.5">
                  <Link href="/admin/audit-logs">
                    <M3Row icon="shield" title={L(locale, "Security & Audit Log", "سجل التدقيق والأمان")} detail={L(locale, "Patient record access & security events", "سجل الوصول للبيانات الصحية والأمان")} />
                  </Link>
                  <Link href="/admin/break-glass">
                    <M3Row icon="warning" title={L(locale, "Emergency Access & Privacy", "الوصول الطارئ والخصوصية")} detail={L(locale, `${kpis?.pending_break_glass_reviews ?? 0} emergency reviews pending`, `${kpis?.pending_break_glass_reviews ?? 0} مراجعة طارئة معلقة`)} status={(kpis?.pending_break_glass_reviews ?? 0) > 0 ? <M3Badge tone="warning">{kpis?.pending_break_glass_reviews}</M3Badge> : undefined} />
                  </Link>
                  <Link href="/admin/settings">
                    <M3Row icon="settings" title={L(locale, "Clinic Policies & Hours", "سياسات العيادة والإعدادات")} detail={L(locale, "Cancellation rules, tax, and booking holds", "قواعد الإلغاء والضريبة ومدة الحجز")} />
                  </Link>
                </div>
              </M3Card>
            </div>
          </>
        )}
      </div>
    </M3AppShell>
  );
}
