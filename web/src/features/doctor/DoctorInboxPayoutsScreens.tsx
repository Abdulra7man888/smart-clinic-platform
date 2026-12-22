"use client";

import React from "react";
import Link from "next/link";
import {
  M3Badge,
  M3BarTrendChart,
  M3Button,
  M3ResponsiveTable,
  M3Row,
  M3StatsGrid,
  M3StatusBadge,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { useI18n } from "@/lib/i18n";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

export function DoctorFollowUpInboxScreen() {
  const { locale } = useI18n();
  return (
    <M3AppShell title={L(locale, "Follow-Up Inbox", "صندوق المتابعة")} activePath="/doctor/follow-up">
      <div className="grid gap-3">
        <M3Row
          icon="chat"
          title="Sara Al-Mansour · Morning Blood Pressure Readings"
          detail={L(locale, "Sent 25m ago · Cardiology follow-up", "قبل ٢٥ دقيقة · متابعة قلبية")}
          status={<M3StatusBadge status="Waiting" locale={locale} />}
          actions={
            <Link href="/doctor/async-visits">
              <M3Button variant="tonal" icon="chat">{L(locale, "Open Thread", "فتح المحادثة")}</M3Button>
            </Link>
          }
        />
        <M3Row
          icon="science"
          title="Faisal Al-Qahtani · HbA1c Clarification"
          detail={L(locale, "Sent 2h ago · Lab review follow-up", "قبل ساعتين · استفسار تحاليل")}
          status={<M3StatusBadge status="Pending" locale={locale} />}
          actions={
            <Link href="/doctor/labs">
              <M3Button variant="outlined" icon="science">{L(locale, "Open Labs", "فتح التحاليل")}</M3Button>
            </Link>
          }
        />
      </div>
    </M3AppShell>
  );
}

export function DoctorPayoutsScreen() {
  const { locale } = useI18n();
  return (
    <M3AppShell title={L(locale, "Activity & Payouts", "النشاط والمستحقات")} activePath="/doctor/payouts">
      <div className="grid gap-4">
        <M3StatsGrid
          items={[
            { label: L(locale, "Visits This Month", "زيارات هذا الشهر"), value: 142, detail: L(locale, "Video 68% · In-Person 32%", "مرئية ٦٨٪ · حضورية ٣٢٪"), tone: "primary" },
            { label: L(locale, "Earnings This Month", "مستحقات هذا الشهر"), value: "31,240 SAR", detail: L(locale, "Next transfer: 1st of month", "التحويل القادم: ١ الشهر"), tone: "success" },
            { label: L(locale, "Avg Rating", "متوسط التقييم"), value: "4.9 / 5", detail: "88 patient reviews" },
            { label: L(locale, "Pending Claims", "مطالبات معلّقة"), value: 6, detail: "Insurance clearing", tone: "warning" },
          ]}
        />

        <M3BarTrendChart
          title={L(locale, "Completed Visits Trend", "اتجاه الزيارات المكتملة")}
          subtitle={L(locale, "Last 6 months", "آخر ٦ أشهر")}
          points={[
            { label: "Jul", value: 118 },
            { label: "Aug", value: 124 },
            { label: "Sep", value: 131 },
            { label: "Oct", value: 129 },
            { label: "Nov", value: 138 },
            { label: "Dec", value: 142 },
          ]}
        />

        <M3ResponsiveTable
          ariaLabel={L(locale, "Doctor payout statements", "كشوف المستحقات")}
          columns={[L(locale, "Period", "الفترة"), L(locale, "Visits", "الزيارات"), L(locale, "Net Payout", "صافي المبلغ"), L(locale, "Status", "الحالة")]}
          rows={[
            { id: "p1", cells: ["Nov 2026", "138", "30,360 SAR", <M3StatusBadge key="p1" status="Paid" locale={locale} />] },
            { id: "p2", cells: ["Oct 2026", "129", "28,380 SAR", <M3StatusBadge key="p2" status="Paid" locale={locale} />] },
          ]}
        />
        <div className="flex justify-end">
          <M3Badge tone="neutral">SCR-039 · Tax Reconciled</M3Badge>
        </div>
      </div>
    </M3AppShell>
  );
}
