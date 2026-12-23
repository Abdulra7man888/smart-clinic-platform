"use client";

import React from "react";
import {
  M3RangeBar,
  M3ResponsiveTable,
  M3StatusBadge,
} from "@/components/m3";
import { useI18n } from "@/lib/i18n";
import { L, PatientShell } from "./patient-shared";
export {
  PatientBillingInvoicesScreen,
  PatientPaymentMethodsScreen,
} from "./PatientBillingScreens";
export { PatientCarePlansScreen } from "./PatientCarePlansScreen";
export { PatientPrescriptionsScreen } from "./PatientPrescriptionsScreen";
export { PatientTimelineScreen } from "./PatientTimelineScreen";

export function PatientLabsScreen() {
  const { locale } = useI18n();
  return (
    <PatientShell activePath="/patient/records/timeline" title={L(locale, "Lab Results", "نتائج التحاليل")}>
      <div className="grid gap-4">
        <div className="grid gap-3 @min-[760px]:grid-cols-3">
          <M3RangeBar
            label={L(locale, "LDL Cholesterol", "الكوليسترول الضار (LDL)")}
            value={92}
            unit="mg/dL"
            min={40}
            max={180}
            safeMin={40}
            safeMax={100}
            safeLabel="Below 100 mg/dL"
            status="Optimal"
            locale={locale}
          />
          <M3RangeBar
            label={L(locale, "Average Blood Sugar (HbA1c)", "السكر التراكمي (HbA1c)")}
            value={5.3}
            unit="%"
            min={3.5}
            max={9.0}
            safeMin={4.0}
            safeMax={5.6}
            safeLabel="4.0 – 5.6 %"
            status="Healthy"
            locale={locale}
          />
          <M3RangeBar
            label={L(locale, "Thyroid Function (TSH)", "وظائف الغدة الدرقية (TSH)")}
            value={2.1}
            unit="mIU/L"
            min={0.1}
            max={6.0}
            safeMin={0.4}
            safeMax={4.0}
            safeLabel="0.4 – 4.0 mIU/L"
            status="Healthy"
            locale={locale}
          />
        </div>

        <M3ResponsiveTable
          ariaLabel={L(locale, "Lab results", "نتائج التحاليل")}
          columns={[
            L(locale, "Test Name", "اسم التحليل"),
            L(locale, "Your Result", "النتيجة"),
            L(locale, "Healthy Range", "المدى الطبيعي"),
            L(locale, "Status", "الحالة"),
          ]}
          rows={[
            { id: "l1", cells: ["LDL Cholesterol", "92 mg/dL", "Below 100 mg/dL", <M3StatusBadge key="s1" status="Optimal" locale={locale} />] },
            { id: "l2", cells: ["Average Blood Sugar (HbA1c)", "5.3 %", "4.0 – 5.6 %", <M3StatusBadge key="s2" status="Healthy" locale={locale} />] },
            { id: "l3", cells: ["Thyroid Function (TSH)", "2.1 mIU/L", "0.4 – 4.0 mIU/L", <M3StatusBadge key="s3" status="Healthy" locale={locale} />] },
          ]}
        />
      </div>
    </PatientShell>
  );
}
