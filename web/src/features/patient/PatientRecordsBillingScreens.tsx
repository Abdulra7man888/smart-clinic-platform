"use client";

import React, { useState } from "react";
import Link from "next/link";
import {
  M3Badge,
  M3Button,
  M3Card,
  M3Chip,
  M3Icon,
  M3RangeBar,
  M3ResponsiveTable,
  M3StatusBadge,
  M3Switch,
  type M3IconName,
} from "@/components/m3";
import { useI18n } from "@/lib/i18n";
import { L, PatientShell } from "./patient-shared";
export {
  PatientBillingInvoicesScreen,
  PatientPaymentMethodsScreen,
} from "./PatientBillingScreens";

interface TimelineEntry {
  id: string;
  kind: "visit" | "lab" | "prescription";
  categoryEn: string;
  categoryAr: string;
  titleEn: string;
  titleAr: string;
  clinicianEn: string;
  clinicianAr: string;
  summaryEn: string;
  summaryAr: string;
  dateEn: string;
  dateAr: string;
  status: string;
  href: string;
  actionEn: string;
  actionAr: string;
  icon: M3IconName;
  nodeTone: string;
}

const TIMELINE_ENTRIES: TimelineEntry[] = [
  {
    id: "e1",
    kind: "visit",
    categoryEn: "Clinic Visit",
    categoryAr: "زيارة طبية",
    titleEn: "Cardiology Follow-Up",
    titleAr: "متابعة أمراض القلب",
    clinicianEn: "Dr. Omar Hassan · Video Consultation",
    clinicianAr: "د. عمر حسن · استشارة مرئية",
    summaryEn: "Blood Pressure 120/78 · Heart rate steady · Continue Atorvastatin 20 mg nightly.",
    summaryAr: "ضغط الدم ١٢٠/٧٨ · نبض القلب منتظم · الاستمرار على أتورفاستاتين ٢٠ ملغ مساءً.",
    dateEn: "Today · 10:30 AM",
    dateAr: "اليوم · ١٠:٣٠ ص",
    status: "Completed",
    href: "/patient/records/care-plans",
    actionEn: "View Care Plan",
    actionAr: "عرض خطة الرعاية",
    icon: "stethoscope",
    nodeTone: "bg-primary-container text-primary",
  },
  {
    id: "e2",
    kind: "lab",
    categoryEn: "Lab Result",
    categoryAr: "نتيجة تحليل",
    titleEn: "Cholesterol & Blood Sugar Panel",
    titleAr: "تحليل الدهون والسكر الصائم",
    clinicianEn: "Al-Shifa Central Laboratory · Reviewed by Dr. Omar Hassan",
    clinicianAr: "مختبر الشفاء المركزي · تمت المراجعة من د. عمر حسن",
    summaryEn: "LDL Cholesterol 92 mg/dL (Optimal) · Fasting Glucose 91 mg/dL (Healthy).",
    summaryAr: "الكوليسترول الضار ٩٢ (مثالي) · السكر الصائم ٩١ (طبيعي).",
    dateEn: "3 days ago",
    dateAr: "قبل ٣ أيام",
    status: "Optimal",
    href: "/patient/records/labs",
    actionEn: "View Full Lab Report",
    actionAr: "عرض تقرير المختبر",
    icon: "science",
    nodeTone: "bg-tertiary-container text-on-tertiary-container",
  },
  {
    id: "e3",
    kind: "prescription",
    categoryEn: "Prescription",
    categoryAr: "وصفة طبية",
    titleEn: "Atorvastatin 20 mg",
    titleAr: "أتورفاستاتين ٢٠ ملغ",
    clinicianEn: "Prescribed by Dr. Omar Hassan · 30-day supply",
    clinicianAr: "بإشراف د. عمر حسن · تكفي ٣٠ يومًا",
    summaryEn: "Take 1 tablet by mouth every night after dinner · 2 refills remaining.",
    summaryAr: "قرص واحد عن طريق الفم كل مساء بعد العشاء · متبقي ٢ إعادة صرف.",
    dateEn: "1 week ago",
    dateAr: "قبل أسبوع",
    status: "Active",
    href: "/patient/records/prescriptions",
    actionEn: "Show Pharmacy Code",
    actionAr: "عرض رمز الصيدلية",
    icon: "medication",
    nodeTone: "bg-success-container text-on-success-container",
  },
];

export function PatientTimelineScreen() {
  const { locale } = useI18n();
  const ar = locale === "ar";
  const [filter, setFilter] = useState<"all" | "visit" | "lab" | "prescription">("all");

  const visible =
    filter === "all"
      ? TIMELINE_ENTRIES
      : TIMELINE_ENTRIES.filter((entry) => entry.kind === filter);

  const filterChips: Array<{ id: "all" | "visit" | "lab" | "prescription"; en: string; ar: string; icon: M3IconName }> = [
    { id: "all", en: "All Records", ar: "جميع السجلات", icon: "folder" },
    { id: "visit", en: "Clinic Visits", ar: "الزيارات", icon: "stethoscope" },
    { id: "lab", en: "Lab Results", ar: "نتائج التحاليل", icon: "science" },
    { id: "prescription", en: "Prescriptions", ar: "الوصفات الطبية", icon: "medication" },
  ];

  return (
    <PatientShell
      activePath="/patient/records/timeline"
      title={L(locale, "Health Records", "السجل الصحي")}
    >
      <div className="grid gap-5">
        {/* Quick Access Record Categories */}
        <div className="grid grid-cols-1 gap-3 @min-[560px]:grid-cols-3">
          {[
            {
              href: "/patient/records/prescriptions",
              icon: "medication" as const,
              title: L(locale, "Prescriptions", "الوصفات الطبية"),
              detail: L(locale, "1 active · Pharmacy pickup code", "١ نشطة · رمز الصيدلية"),
              tone: "bg-success-container text-on-success-container",
            },
            {
              href: "/patient/records/labs",
              icon: "science" as const,
              title: L(locale, "Lab Results", "نتائج التحاليل"),
              detail: L(locale, "3 recent tests · All healthy", "٣ تحاليل حديثة · طبيعية"),
              tone: "bg-tertiary-container text-on-tertiary-container",
            },
            {
              href: "/patient/records/care-plans",
              icon: "check_circle" as const,
              title: L(locale, "Care Plan", "خطة الرعاية"),
              detail: L(locale, "2 of 4 daily goals completed", "٢ من ٤ أهداف مكتملة"),
              tone: "bg-primary-container text-on-primary-container",
            },
          ].map((item) => (
            <Link
              key={item.href}
              href={item.href}
              className="flex items-center gap-3 rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-3.5 transition-colors hover:bg-surface-container-low"
            >
              <span className={`grid size-10 shrink-0 place-items-center rounded-m3-md ${item.tone}`}>
                <M3Icon name={item.icon} size={20} />
              </span>
              <span className="min-w-0 flex-1">
                <span className="block truncate text-title-sm text-on-surface">{item.title}</span>
                <span className="block truncate text-body-sm text-on-surface-variant">{item.detail}</span>
              </span>
              <M3Icon name="chevron_right" size={18} className="shrink-0 text-on-surface-variant" />
            </Link>
          ))}
        </div>

        {/* Plain-Language Filter Chips */}
        <div className="flex flex-wrap items-center gap-2" role="group" aria-label={L(locale, "Filter health records", "تصفية السجلات الصحية")}>
          {filterChips.map((chip) => (
            <M3Chip
              key={chip.id}
              variant="filter"
              icon={chip.icon}
              selected={filter === chip.id}
              onClick={() => setFilter(chip.id)}
            >
              {ar ? chip.ar : chip.en}
            </M3Chip>
          ))}
        </div>

        {/* Visual Vertical Health Timeline */}
        <ol className="relative grid gap-4 before:absolute before:bottom-4 before:start-5 before:top-4 before:w-0.5 before:bg-outline-variant/80">
          {visible.map((entry) => (
            <li key={entry.id} className="relative flex items-start gap-3.5">
              <span
                aria-hidden="true"
                className={`relative z-10 mt-1 grid size-10 shrink-0 place-items-center rounded-m3-full ring-4 ring-surface ${entry.nodeTone}`}
              >
                <M3Icon name={entry.icon} size={18} />
              </span>

              <div className="min-w-0 flex-1 rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-label-md text-primary">
                      {ar ? entry.categoryAr : entry.categoryEn}
                    </span>
                    <span className="text-label-sm text-on-surface-variant">
                      · {ar ? entry.dateAr : entry.dateEn}
                    </span>
                  </div>
                  <M3StatusBadge status={entry.status} locale={locale} />
                </div>

                <h2 className="mt-1.5 text-title-md text-on-surface">
                  {ar ? entry.titleAr : entry.titleEn}
                </h2>
                <p className="mt-0.5 text-label-md text-on-surface-variant">
                  {ar ? entry.clinicianAr : entry.clinicianEn}
                </p>
                <p className="mt-2 text-body-md text-on-surface-variant">
                  {ar ? entry.summaryAr : entry.summaryEn}
                </p>

                <div className="mt-3 flex justify-end border-t border-outline-variant/60 pt-3">
                  <Link href={entry.href}>
                    <M3Button variant="tonal" trailingIcon="chevron_right">
                      {ar ? entry.actionAr : entry.actionEn}
                    </M3Button>
                  </Link>
                </div>
              </div>
            </li>
          ))}
        </ol>
      </div>
    </PatientShell>
  );
}

export function PatientCarePlansScreen() {
  const { locale } = useI18n();
  const [tasks, setTasks] = useState([
    { id: "t1", en: "Take Atorvastatin 20 mg after dinner", ar: "تناول أتورفاستاتين ٢٠ ملغ بعد العشاء", done: true },
    { id: "t2", en: "Log morning blood pressure (target below 125/80)", ar: "تسجيل ضغط الدم الصباحي", done: true },
    { id: "t3", en: "30-minute brisk walk (5 days per week)", ar: "المشي السريع ٣٠ دقيقة (٥ أيام/أسبوع)", done: false },
    { id: "t4", en: "Repeat fasting cholesterol test in 12 weeks", ar: "إعادة تحليل الدهون الصائم بعد ١٢ أسبوعًا", done: false },
  ]);

  const doneCount = tasks.filter((t) => t.done).length;
  return (
    <PatientShell activePath="/patient/records/timeline" title={L(locale, "Care Plan & Goals", "خطة الرعاية والأهداف")}>
      <div className="grid gap-4 @min-[760px]:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
        <M3Card
          variant="outlined"
          title={L(locale, "Heart Health Care Plan", "خطة رعاية القلب النشطة")}
          aside={<M3Badge tone="success">{doneCount}/{tasks.length}</M3Badge>}
        >
          <div className="grid gap-1">
            {tasks.map((task) => (
              <M3Switch
                key={task.id}
                label={locale === "ar" ? task.ar : task.en}
                checked={task.done}
                onChange={(checked) =>
                  setTasks((prev) => prev.map((t) => (t.id === task.id ? { ...t, done: checked } : t)))
                }
              />
            ))}
          </div>
        </M3Card>

        <M3Card variant="outlined" title={L(locale, "Doctor's Guidance", "توجيه الطبيب")}>
          <p className="text-body-md text-on-surface-variant">
            {L(
              locale,
              "Prescribed by Dr. Omar Hassan · Next cardiology check-in scheduled in 4 weeks.",
              "بإشراف د. عمر حسن · المراجعة القادمة بعد ٤ أسابيع.",
            )}
          </p>
        </M3Card>
      </div>
    </PatientShell>
  );
}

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
