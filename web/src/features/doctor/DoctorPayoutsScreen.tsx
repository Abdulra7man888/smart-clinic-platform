"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  M3Badge,
  M3BarTrendChart,
  M3Button,
  M3ResponsiveTable,
  M3SafetyBanner,
  M3StateView,
  M3StatsGrid,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { formatMoney, type PresignedDownloadDto } from "@/lib/billing-api";
import {
  currentMonthRange,
  type DoctorActivitySummaryDto,
  type DoctorOwnPayoutsResponseDto,
  type DoctorPayoutDto,
} from "@/lib/insurance-payouts-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

/**
 * SCR-039 — Doctor Clinical Activity & Consultant Revenue-Share Payouts (`/doctor/payouts`).
 * Wired live to `GET /doctors/me/activity-summary`, `GET /doctors/me/payouts`,
 * and `GET /doctor-payouts/{id}/statement-url`.
 */
export function DoctorPayoutsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [month, setMonth] = useState(() => currentMonthRange().month);
  const [activity, setActivity] = useState<DoctorActivitySummaryDto | null>(null);
  const [payoutsResp, setPayoutsResp] = useState<DoctorOwnPayoutsResponseDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadData = useCallback(async () => {
    if (isHydrating || !accessToken) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const ctx = headersRef.current();
      const [actRes, payRes] = await Promise.all([
        apiRequest<DoctorActivitySummaryDto>(
          `/doctors/me/activity-summary?month=${encodeURIComponent(month)}`,
          { ctx, onTokenRefreshed: applyAuthRef.current },
        ),
        apiRequest<DoctorOwnPayoutsResponseDto>("/doctors/me/payouts", {
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        }),
      ]);
      setActivity(actRes.data);
      setPayoutsResp(payRes.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, isHydrating, locale, month]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const handleDownloadStatement = async (p: DoctorPayoutDto) => {
    try {
      const res = await apiRequest<PresignedDownloadDto>(`/doctor-payouts/${p.id}/statement-url`, {
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      if (typeof window !== "undefined") {
        window.open(res.data.download_url, "_blank", "noopener,noreferrer");
      }
      showToast(L(locale, `Opened statement ${p.payout_batch_number}`, `تم فتح كشف المستحقات ${p.payout_batch_number}`));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    }
  };

  const totalNet = (payoutsResp?.data ?? []).reduce((sum, p) => sum + p.doctor_net_payout, 0);

  return (
    <M3AppShell title={L(locale, "Activity & Payouts", "النشاط والمستحقات")} activePath="/doctor/payouts">
      <div className="grid min-w-0 max-w-full gap-4">
        <div className="flex flex-wrap items-end justify-between gap-2">
          <div className="w-[180px]">
            <M3TextField
              label={L(locale, "Reporting Month", "شهر التقرير")}
              type="month"
              value={month}
              onChange={(e) => setMonth(e.target.value)}
            />
          </div>
          {activity && (
            <M3Badge tone="primary">
              {L(locale, `Contract: ${activity.compensation_model}`, `نظام التعاقد: ${activity.compensation_model}`)}
            </M3Badge>
          )}
        </div>

        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading activity & payout statements…", "جارٍ تحميل النشاط والمستحقات…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadData()} />
        ) : (
          <>
            <M3StatsGrid
              items={[
                {
                  label: L(locale, "Completed Visits", "الزيارات المكتملة"),
                  value: activity?.completed_encounters_count ?? 0,
                  detail: L(
                    locale,
                    `Video ${activity?.video_count ?? 0} · In-Person ${activity?.in_person_count ?? 0} · Written ${activity?.async_count ?? 0}`,
                    `مرئية ${activity?.video_count ?? 0} · حضورية ${activity?.in_person_count ?? 0} · كتابية ${activity?.async_count ?? 0}`,
                  ),
                  tone: "primary",
                },
                {
                  label: L(locale, "Average Rating", "متوسط التقييم"),
                  value: `${(activity?.average_rating ?? 0).toFixed(2)} / 5`,
                  detail: L(locale, "Verified patient feedback", "تقييمات المرضى الموثقة"),
                  tone: "success",
                },
                {
                  label: L(locale, "Consultant Payouts", "مستحقات الاستشاري"),
                  value: payoutsResp?.salaried_excluded
                    ? L(locale, "Salaried", "راتب ثابت")
                    : formatMoney(totalNet),
                  detail: payoutsResp?.salaried_excluded
                    ? L(locale, "Fixed monthly payroll", "راتب شهري ثابت")
                    : L(locale, `${payoutsResp?.data.length ?? 0} settlement statements`, `${payoutsResp?.data.length ?? 0} كشف مستحقات`),
                  tone: payoutsResp?.salaried_excluded ? "primary" : "success",
                },
              ]}
            />

            {activity && (
              <M3BarTrendChart
                title={L(locale, `Visit Mix (${activity.month})`, `توزيع الزيارات (${activity.month})`)}
                subtitle={L(locale, "Finalized consultations by channel", "الاستشارات المكتملة حسب القناة")}
                points={[
                  { label: L(locale, "Video", "مرئية"), value: activity.video_count },
                  { label: L(locale, "In-Person", "حضورية"), value: activity.in_person_count },
                  { label: L(locale, "Written", "كتابية"), value: activity.async_count },
                ]}
              />
            )}

            {payoutsResp?.salaried_excluded ? (
              <M3SafetyBanner
                variant="info"
                title={L(locale, "Salaried Staff Physician", "طبيب متفرغ براتب ثابت")}
                description={L(
                  locale,
                  "Your contract uses fixed salaried compensation. Revenue-share payout statements apply only to Commission and Hybrid consultants.",
                  "تعاقدك بنظام الراتب الثابت؛ كشوف العمولة تنطبق فقط على الاستشاريين بنظام النسبة أو المختلط.",
                )}
              />
            ) : (
              <M3ResponsiveTable
                ariaLabel={L(locale, "Doctor payout statements", "كشوف المستحقات")}
                emptyTitle={L(locale, "No payout statements yet", "لا توجد كشوف مستحقات بعد")}
                emptyDetail={L(
                  locale,
                  "Approved revenue-share settlement batches from clinic billing will appear here.",
                  "ستظهر كشوف المستحقات المعتمدة من قسم الفوترة هنا.",
                )}
                columns={[
                  L(locale, "Batch #", "رقم الكشف"),
                  L(locale, "Period", "الفترة"),
                  L(locale, "Visits", "الزيارات"),
                  L(locale, "Net Payout", "صافي المستحق"),
                  L(locale, "Status", "الحالة"),
                  L(locale, "Statement", "الكشف"),
                ]}
                rows={(payoutsResp?.data ?? []).map((p) => ({
                  id: p.id,
                  cells: [
                    p.payout_batch_number,
                    `${p.period_start_date} → ${p.period_end_date}`,
                    String(p.completed_encounters_count),
                    `${formatMoney(p.doctor_net_payout, p.currency)} (${p.commission_rate_percent}%)`,
                    <M3StatusBadge key={`st-${p.id}`} status={p.status === "Transferred" ? "Paid" : p.status} locale={locale} />,
                    <M3Button key={`dl-${p.id}`} variant="text" icon="download" onClick={() => void handleDownloadStatement(p)}>
                      {L(locale, "PDF", "PDF")}
                    </M3Button>,
                  ],
                }))}
              />
            )}
          </>
        )}
      </div>
    </M3AppShell>
  );
}
