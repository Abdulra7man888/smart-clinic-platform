"use client";
/**
 * SCR-010 Patient Home — 1:1 Figma 67:2233 Desktop / 66:2349 Mobile.
 * 2-column asymmetric split: Main "Upcoming & Health" card on the left,
 * Allergy Banner + "Quick Summary" card on the right (320px).
 */
import { useRouter } from "next/navigation";
import { M3Button, M3Icon, M3Row } from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import type { PatientDashboardDto } from "@/features/identity-tenancy/types";
import { formatLocalDateTime } from "@/features/scheduling/types";
import { L, LoadingOrError, PatientShell, pickStr, useLoad } from "./patient-shared";

function StatusPill({
  label,
  tone = "teal",
}: {
  label: string;
  tone?: "teal" | "green" | "warning" | "neutral";
}) {
  const cls =
    tone === "green"
      ? "bg-success-container text-on-success-container"
      : tone === "warning"
        ? "bg-warning-container text-on-warning-container"
        : tone === "neutral"
          ? "bg-surface-container-high text-on-surface-variant"
          : "bg-primary-container text-on-primary-container";
  return (
    <span className={`shrink-0 rounded-m3-full px-3 py-1 text-label-sm ${cls}`}>
      {label}
    </span>
  );
}

export function PatientHomeScreen({ initialDashboard }: {
  initialDashboard?: PatientDashboardDto;
}) {
  const auth = useAuth();
  const { locale } = useI18n();
  const router = useRouter();
  const { data, error, loading, reload } = useLoad<PatientDashboardDto>(async () => {
    const { data: res } = await apiRequest<PatientDashboardDto>(
      "/patients/me/dashboard",
      { ctx: auth.headersCtx(), onTokenRefreshed: auth.applyAuthResponse },
    );
    return res;
  }, [], initialDashboard);

  const next = data?.next_appointment ?? null;
  const allergy = pickStr(data, ["active_allergy", "allergy_alert"]);
  const nextDoctor = pickStr(next, ["doctor_name", "doctor_full_name"]);
  const nextSpecialty = pickStr(next, ["specialty", "department_name"]);

  const topAction = (
    <button
      type="button"
      onClick={() => router.push("/patient/async-visits")}
      className="hidden h-9 items-center gap-2 rounded-m3-full bg-secondary-container px-4 text-label-lg text-on-secondary-container transition-opacity hover:opacity-90 @min-[768px]:inline-flex"
    >
      <M3Icon name="chat" size={18} />
      <span>{L(locale, "Message Visit", "استشارة كتابية")}</span>
    </button>
  );

  const rxCount = data?.active_prescriptions_count ?? 0;

  return (
    <PatientShell
      activePath="/patient"
      title={L(locale, "Home", "الرئيسية")}
      topAction={topAction}
      notificationBadge={data?.unread_notifications_count}
    >
      <LoadingOrError loading={loading && !data} error={error} onRetry={() => void reload()} />

      {/* Mobile Home Layout (1:1 Figma 66:2349 — visible < 768px only) */}
      <div className="grid min-w-0 gap-3 @min-[768px]:hidden">
        {/* Exact Figma 66:2375 First Hero Card — consistent 3-part layout */}
        <section className="grid gap-3 rounded-m3-lg bg-primary-container p-4 text-on-primary-container">
          <div className="flex items-center justify-between gap-2">
            <strong className="text-label-lg">
              {next
                ? formatLocalDateTime(next.scheduled_start_at)
                : L(locale, "Today · Next Visit", "اليوم · الزيارة القادمة")}
            </strong>
            <span className="shrink-0 rounded-m3-full bg-surface-container-lowest/80 px-2.5 py-0.5 text-label-sm text-primary">
              {next ? next.status : L(locale, "Available", "متاح")}
            </span>
          </div>
          <div className="flex items-center gap-3">
            <span className="grid size-10 shrink-0 place-items-center rounded-m3-full bg-primary text-label-lg text-on-primary">
              {next ? (
                (nextDoctor ?? "DR").replace(/^Dr\.?\s+/i, "").slice(0, 2).toUpperCase()
              ) : (
                <M3Icon name="stethoscope" size={20} />
              )}
            </span>
            <div className="min-w-0">
              <p className="truncate text-title-md text-on-primary-container">
                {next
                  ? (nextDoctor ?? next.appointment_number)
                  : L(locale, "Book Your Next Consultation", "احجز استشارتك القادمة")}
              </p>
              <p className="truncate text-body-sm text-on-primary-container/80">
                {next
                  ? [nextSpecialty, `${next.visit_type} ${L(locale, "Visit", "زيارة")}`].filter(Boolean).join(" · ")
                  : L(locale, "Video or In-Clinic · Verified Doctors", "فيديو أو حضوري · أطباء معتمدون")}
              </p>
            </div>
          </div>
          <M3Button
            variant="filled"
            icon={next ? "videocam" : "calendar"}
            fullWidth
            onClick={() =>
              router.push(next ? `/patient/appointments/${next.id}/triage` : "/patient/doctors")
            }
          >
            {next ? L(locale, "Check In", "تأكيد الحضور") : L(locale, "Book a Visit", "حجز موعد")}
          </M3Button>
        </section>

        {/* Exact 4 Figma Mobile Quick Cards (66:2349) */}
        <div className="grid grid-cols-2 gap-2.5">
          {[
            {
              id: "rx",
              icon: "medication" as const,
              label: L(locale, "Prescriptions", "الوصفات الطبية"),
              value: rxCount ? L(locale, `${rxCount} Ready`, `${rxCount} جاهزة`) : L(locale, "Up to Date", "محدّث"),
              detail: L(locale, "Pharmacy pickup", "صرف الصيدلية"),
              href: "/patient/records/prescriptions",
              danger: false,
            },
            {
              id: "labs",
              icon: "science" as const,
              label: L(locale, "Lab Results", "نتائج التحاليل"),
              value: L(locale, "1 New", "١ جديدة"),
              detail: L(locale, "Test reports", "تقارير المختبر"),
              href: "/patient/records/labs",
              danger: false,
            },
            {
              id: "plan",
              icon: "check_circle" as const,
              label: L(locale, "Care Plan", "خطة الرعاية"),
              value: L(locale, "On Track", "على المسار"),
              detail: L(locale, "Daily goals", "المتابعة اليومية"),
              href: "/patient/records/care-plans",
              danger: false,
            },
            {
              id: "allergy",
              icon: "error" as const,
              label: L(locale, "Allergy", "الحساسية"),
              value: allergy ?? L(locale, "None", "لا توجد"),
              detail: allergy ? L(locale, "Severe · Active", "شديدة · نشطة") : L(locale, "Health Profile", "الملف الصحي"),
              href: "/patient/profile",
              danger: Boolean(allergy),
            },
          ].map((tile) => (
            <button
              key={tile.id}
              type="button"
              onClick={() => router.push(tile.href)}
              className={`grid min-w-0 gap-1 rounded-m3-lg border p-3.5 text-start transition-colors ${
                tile.danger
                  ? "border-transparent bg-error-container text-on-error-container"
                  : "border-outline-variant bg-surface-container-lowest text-on-surface hover:bg-surface-container-low"
              }`}
            >
              <span className="flex items-center justify-between gap-2">
                <M3Icon
                  name={tile.icon}
                  size={20}
                  className={tile.danger ? "text-on-error-container" : tile.id === "plan" ? "text-success" : "text-primary"}
                />
                <M3Icon name="chevron_right" size={16} className="opacity-70" />
              </span>
              <span className="truncate text-label-sm opacity-80">{tile.label}</span>
              <strong className="truncate text-title-md">{tile.value}</strong>
              <span className="truncate text-body-sm opacity-80">{tile.detail}</span>
            </button>
          ))}
        </div>

        {/* Exact 3 Figma Mobile Action Rows (66:2349) */}
        <M3Row
          icon="chat"
          title={L(locale, "Message a Doctor (E-Visit)", "راسل طبيبًا (زيارة إلكترونية)")}
          detail={L(locale, "Submit symptoms & photos · Reply < 2h", "أرسل الأعراض والصور · الرد خلال ساعتين")}
          onClick={() => router.push("/patient/async-visits")}
        />
        <M3Row
          icon="calendar"
          title={L(locale, "Book a Visit", "حجز موعد")}
          detail={L(locale, "Video or clinic branches", "فيديو أو فروع العيادة")}
          onClick={() => router.push("/patient/doctors")}
        />
        <M3Row
          icon="payments"
          title={L(locale, "Billing & Insurance", "الفوترة والتأمين")}
          detail={
            data?.unpaid_invoices_count
              ? L(locale, `${data.unpaid_invoices_count} unpaid invoice(s)`, `${data.unpaid_invoices_count} فاتورة مستحقة`)
              : L(locale, "Bupa Gold · 0 SAR due", "٠ ر.س مستحقة")
          }
          onClick={() => router.push("/patient/billing/invoices")}
        />
      </div>

      {/* Desktop / Tablet 2-column Asymmetric Layout (Figma 67:2233 — visible >= 768px only) */}
      <div className="hidden gap-5 @min-[768px]:grid @min-[960px]:grid-cols-[1fr_320px]">
        {/* Left Main Card: Upcoming & Health (Figma 67:2233) */}
        <section className="min-w-0 rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-5 @min-[640px]:p-6">
          <div className="flex items-center justify-between gap-3">
            <h2 className="text-title-md text-on-surface">
              {L(locale, "Upcoming & Health", "المواعيد والصحة")}
            </h2>
            <StatusPill label={L(locale, "Today", "اليوم")} tone="teal" />
          </div>

          <div className="mt-4 flex flex-col gap-3">
            {/* Row 1: Next Appointment */}
            <button
              type="button"
              onClick={() =>
                router.push(next ? `/patient/appointments/${next.id}/triage` : "/patient/doctors")
              }
              className="flex w-full items-center justify-between gap-4 rounded-m3-md border border-outline-variant bg-surface-container-low px-4 py-3.5 text-start transition-colors hover:border-outline"
            >
              <div className="min-w-0">
                <p className="truncate text-title-sm text-on-surface">
                  {next
                    ? `${nextDoctor ?? next.appointment_number} · ${formatLocalDateTime(next.scheduled_start_at)}`
                    : L(locale, "No upcoming visit scheduled", "لا توجد زيارة قادمة مجدولة")}
                </p>
                <p className="mt-0.5 truncate text-body-sm text-on-surface-variant">
                  {next
                    ? [nextSpecialty, `${next.visit_type} ${L(locale, "Visit", "زيارة")}`].filter(Boolean).join(" · ")
                    : L(locale, "Browse verified doctors and pick a time slot", "تصفح الأطباء المعتمدين واختر موعدًا")}
                </p>
              </div>
              <StatusPill
                label={next ? next.status : L(locale, "Book Now", "احجز الآن")}
                tone="teal"
              />
            </button>

            {/* Row 2: Active Prescriptions */}
            <button
              type="button"
              onClick={() => router.push("/patient/records/prescriptions")}
              className="flex w-full items-center justify-between gap-4 rounded-m3-md border border-outline-variant bg-surface-container-low px-4 py-3.5 text-start transition-colors hover:border-outline"
            >
              <div className="min-w-0">
                <p className="truncate text-title-sm text-on-surface">
                  {L(locale, "Prescriptions", "الوصفات الطبية")}
                </p>
                <p className="mt-0.5 truncate text-body-sm text-on-surface-variant">
                  {data?.active_prescriptions_count
                    ? L(
                        locale,
                        `${data.active_prescriptions_count} active prescription(s) ready for pharmacy pickup`,
                        `${data.active_prescriptions_count} وصفة نشطة جاهزة للاستلام`,
                      )
                    : L(locale, "View signed e-prescriptions and QR codes", "عرض الوصفات الموقّعة ورموز QR")}
                </p>
              </div>
              <StatusPill
                label={
                  data?.active_prescriptions_count
                    ? L(locale, `${data.active_prescriptions_count} Active`, `${data.active_prescriptions_count} نشطة`)
                    : L(locale, "Up to Date", "محدّث")
                }
                tone="green"
              />
            </button>

            {/* Row 3: Pre-Visit Triage */}
            <button
              type="button"
              onClick={() =>
                router.push(next ? `/patient/appointments/${next.id}/triage` : "/patient/appointments")
              }
              className="flex w-full items-center justify-between gap-4 rounded-m3-md border border-outline-variant bg-surface-container-low px-4 py-3.5 text-start transition-colors hover:border-outline"
            >
              <div className="min-w-0">
                <p className="truncate text-title-sm text-on-surface">
                  {L(locale, "Pre-Visit Triage & Vitals", "فرز ما قبل الزيارة")}
                </p>
                <p className="mt-0.5 truncate text-body-sm text-on-surface-variant">
                  {data?.pending_triage_count
                    ? L(
                        locale,
                        `${data.pending_triage_count} visit(s) waiting for symptom check-in`,
                        `${data.pending_triage_count} زيارة بانتظار إدخال الأعراض`,
                      )
                    : L(locale, "All pre-visit triage questionnaires complete", "جميع استبيانات الفرز مكتملة")}
                </p>
              </div>
              <StatusPill
                label={
                  data?.pending_triage_count
                    ? L(locale, "Action Needed", "مطلوب إجراء")
                    : L(locale, "Complete", "مكتمل")
                }
                tone={data?.pending_triage_count ? "warning" : "green"}
              />
            </button>

            {/* Row 4: Billing & Health Profile */}
            <button
              type="button"
              onClick={() => router.push("/patient/profile")}
              className="flex w-full items-center justify-between gap-4 rounded-m3-md border border-outline-variant bg-surface-container-low px-4 py-3.5 text-start transition-colors hover:border-outline"
            >
              <div className="min-w-0">
                <p className="truncate text-title-sm text-on-surface">
                  {L(locale, "Health Baseline & Family", "الملف الصحي والعائلة")}
                </p>
                <p className="mt-0.5 truncate text-body-sm text-on-surface-variant">
                  {L(locale, "Blood type, emergency contact, and dependent profiles", "فصيلة الدم وجهة الطوارئ وملفات التابعين")}
                </p>
              </div>
              <StatusPill label={L(locale, "On Track", "مكتمل")} tone="green" />
            </button>
          </div>

          <div className="mt-5 flex flex-wrap items-center gap-3">
            <M3Button
              onClick={() =>
                router.push(next ? `/patient/appointments/${next.id}/triage` : "/patient/appointments")
              }
            >
              {L(locale, "Check In", "تسجيل الوصول")}
            </M3Button>
            <M3Button variant="tonal" onClick={() => router.push("/patient/doctors")}>
              {L(locale, "Book a Visit", "احجز زيارة")}
            </M3Button>
          </div>
        </section>

        {/* Right Summary Column (320px — Figma 67:2233) */}
        <aside className="flex flex-col gap-4">
          {allergy && (
            <div
              role="alert"
              className="flex items-start gap-3 rounded-m3-lg bg-error-container px-4 py-3.5 text-on-error-container"
            >
              <M3Icon name="error" size={20} className="mt-0.5 shrink-0 text-error" />
              <div className="min-w-0">
                <p className="text-title-sm">{allergy}</p>
                <p className="text-body-sm opacity-90">
                  {L(locale, "Severe · Active", "شديدة · نشطة")}
                </p>
              </div>
            </div>
          )}

          <div className="rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-5">
            <h2 className="text-title-md text-on-surface">
              {L(locale, "Quick Summary", "ملخص سريع")}
            </h2>
            <dl className="mt-4 flex flex-col gap-3.5">
              <div>
                <dt className="text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">
                  {L(locale, "Next Appointment", "الموعد القادم")}
                </dt>
                <dd className="mt-0.5 text-title-sm text-on-surface">
                  {next
                    ? `${formatLocalDateTime(next.scheduled_start_at)}${nextDoctor ? ` · ${nextDoctor}` : ""}`
                    : L(locale, "None scheduled", "لا يوجد موعد")}
                </dd>
              </div>
              <div>
                <dt className="text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">
                  {L(locale, "Billing & Invoices", "الفواتير")}
                </dt>
                <dd className="mt-0.5 text-title-sm text-on-surface">
                  {data?.unpaid_invoices_count
                    ? L(locale, `${data.unpaid_invoices_count} unpaid invoice(s)`, `${data.unpaid_invoices_count} فاتورة غير مدفوعة`)
                    : L(locale, "0 SAR due", "0 ر.س مستحقة")}
                </dd>
              </div>
              <div>
                <dt className="text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">
                  {L(locale, "Pending Triage", "الفرز المعلّق")}
                </dt>
                <dd className="mt-0.5 text-title-sm text-on-surface">
                  {data?.pending_triage_count ?? 0}
                </dd>
              </div>
              <div>
                <dt className="text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">
                  {L(locale, "Active Prescriptions", "الوصفات النشطة")}
                </dt>
                <dd className="mt-0.5 text-title-sm text-on-surface">
                  {data?.active_prescriptions_count ?? 0}
                </dd>
              </div>
            </dl>
          </div>
        </aside>
      </div>
    </PatientShell>
  );
}

export default PatientHomeScreen;
