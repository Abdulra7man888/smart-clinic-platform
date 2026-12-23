"use client";

import React from "react";
import Link from "next/link";
import {
  M3Button,
  M3Card,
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
export { PatientTimelineScreen } from "./PatientTimelineScreen";

export function PatientPrescriptionsScreen() {
  const { locale } = useI18n();
  const prescriptions = [
    { id: "RX-2026-9941", drug: "Atorvastatin 20 mg", sig: "1 tablet by mouth once every night", prescriber: "Dr. Omar Hassan", refills: 2, status: "Active" },
    { id: "RX-2026-8810", drug: "Vitamin D3 50,000 IU", sig: "1 capsule weekly for 8 weeks", prescriber: "Dr. Lina Al-Harbi", refills: 0, status: "Completed" },
  ];

  return (
    <PatientShell activePath="/patient/records/prescriptions" title={L(locale, "Prescriptions", "الوصفات الطبية")}>
      <div className="grid gap-3">
        {prescriptions.map((rx) => (
          <M3Card key={rx.id} variant="outlined" className="grid gap-3 p-4">
            <div className="flex flex-wrap items-start justify-between gap-2">
              <div>
                <h2 className="text-title-md text-on-surface">{rx.drug}</h2>
                <p className="text-body-sm text-on-surface-variant">
                  {rx.sig} · {rx.prescriber}
                </p>
              </div>
              <M3StatusBadge status={rx.status} locale={locale} />
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2 border-t border-outline-variant pt-3">
              <span className="text-label-md text-on-surface-variant">
                {L(locale, `Ref #${rx.id} · ${rx.refills} refills remaining`, `رقم ${rx.id} · المتبقي ${rx.refills} إعادة صرف`)}
              </span>
              <Link href={`/verify-rx/${rx.id}`}>
                <M3Button variant="tonal" icon="qr_code">
                  {L(locale, "Show Pharmacy Code", "عرض رمز الصيدلية")}
                </M3Button>
              </Link>
            </div>
          </M3Card>
        ))}
      </div>
    </PatientShell>
  );
}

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
