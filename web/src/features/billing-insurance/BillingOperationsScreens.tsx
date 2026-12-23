"use client";

import React from "react";
import {
  M3Badge,
  M3BarTrendChart,
  M3Button,
  M3Card,
  M3Row,
  M3StatsGrid,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

export { BillingPricingScreen } from "./BillingPricingScreen";
export { BillingRefundsScreen } from "./BillingRefundsScreen";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

function downloadCsv(filename: string, csv: string) {
  const url = URL.createObjectURL(new Blob([csv], { type: "text/csv;charset=utf-8;" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function BillingReportsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();

  return (
    <M3AppShell title={L(locale, "VAT & Payouts", "الضريبة والمستحقات")} activePath="/billing/reports">
      <div className="grid gap-4">
        <M3StatsGrid
          items={[
            { label: L(locale, "Gross Revenue (Q4)", "إجمالي الإيرادات"), value: "428,900 SAR", detail: "3 branches", tone: "primary" },
            { label: L(locale, "VAT Collected (15%)", "ضريبة القيمة المضافة"), value: "64,335 SAR", detail: "15% standard rate", tone: "warning" },
            { label: L(locale, "Doctor Payouts", "مستحقات الأطباء"), value: "214,450 SAR", detail: "18 clinicians", tone: "success" },
            { label: L(locale, "Refund Rate", "نسبة الاسترداد"), value: "1.4%", detail: "Healthy threshold" },
          ]}
        />

        <M3BarTrendChart
          title={L(locale, "Monthly Revenue Trend (SAR)", "اتجاه الإيرادات الشهرية (ر.س)")}
          subtitle={L(locale, "Last 6 months · Thousands SAR", "آخر ٦ أشهر · آلاف الريالات")}
          tone="success"
          points={[
            { label: "Jul", value: 112, displayValue: "112k" },
            { label: "Aug", value: 126, displayValue: "126k" },
            { label: "Sep", value: 134, displayValue: "134k" },
            { label: "Oct", value: 138, displayValue: "138k" },
            { label: "Nov", value: 144, displayValue: "144k" },
            { label: "Dec", value: 147, displayValue: "147k" },
          ]}
        />

        <M3Card variant="outlined" title={L(locale, "Exportable Financial Ledgers", "كشوفات قابلة للتصدير")} aside={<M3Badge tone="primary">Tax Ready</M3Badge>}>
          <div className="grid gap-2.5">
            <M3Row
              icon="download"
              title="Q4-2026 VAT Return Summary (CSV)"
              detail={L(locale, "Includes standard & exempt Saudi citizen health services", "يشمل الخدمات الخاضعة والمعفاة من الضريبة")}
              actions={
                <M3Button
                  variant="tonal"
                  icon="download"
                  onClick={() => {
                    downloadCsv("q4-2026-vat-return.csv", "Period,Gross_SAR,VAT_15_SAR\nQ4-2026,428900,64335\n");
                    showToast(L(locale, "Exported VAT Return CSV", "تم تصدير تقرير الضريبة (CSV)"));
                  }}
                >
                  {L(locale, "Download CSV", "تحميل CSV")}
                </M3Button>
              }
            />
            <M3Row
              icon="download"
              title="Monthly Clinician Settlement Batch (CSV)"
              detail={L(locale, "Split by branch, visit type, and commission tier", "مفصل حسب الفرع ونوع الزيارة ونسبة الطبيب")}
              actions={
                <M3Button
                  variant="outlined"
                  icon="download"
                  onClick={() => {
                    downloadCsv("clinician-payouts.csv", "Doctor,Visits,Net_SAR\nDr. Omar Hassan,142,31240\n");
                    showToast(L(locale, "Exported Clinician Payouts CSV", "تم تصدير كشف المستحقات (CSV)"));
                  }}
                >
                  {L(locale, "Download CSV", "تحميل CSV")}
                </M3Button>
              }
            />
          </div>
        </M3Card>
      </div>
    </M3AppShell>
  );
}
