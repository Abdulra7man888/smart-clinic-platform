"use client";

import React from "react";
import { useRouter } from "next/navigation";
import {
  M3Badge,
  M3BrandMark,
  M3Button,
  M3Card,
  M3Icon,
  M3Row,
  M3SegmentedButton,
  type M3IconName,
} from "@/components/m3";
import { useI18n } from "@/lib/i18n";
import { useTheme } from "@/lib/theme";
import {
  useWorkspaceMode,
  type DoctorWorkspaceMode,
  type GlobalStatePreview,
  type ViewportPreviewMode,
} from "@/lib/workspace-mode";

interface RoleCardSpec {
  roleKey: string;
  titleEn: string;
  titleAr: string;
  range: string;
  icon: M3IconName;
  summaryEn: string;
  summaryAr: string;
  homePath: string;
  extraActions?: Array<{
    labelEn: string;
    labelAr: string;
    path: string;
    viewport: ViewportPreviewMode;
    doctorMode?: DoctorWorkspaceMode;
    kind?: "filled" | "tonal" | "outlined";
  }>;
}

const ROLE_CARDS: RoleCardSpec[] = [
  {
    roleKey: "patient",
    titleEn: "Patient Portal",
    titleAr: "بوابة المريض",
    range: "SCR-010 – 027",
    icon: "person",
    summaryEn: "Appointments, telemedicine, prescriptions, labs, billing, and family profiles.",
    summaryAr: "المواعيد والاستشارات عن بُعد والوصفات والتحاليل والفواتير وملفات العائلة.",
    homePath: "/patient",
  },
  {
    roleKey: "doctor",
    titleEn: "Doctor Console",
    titleAr: "لوحة الطبيب",
    range: "SCR-028 – 040",
    icon: "stethoscope",
    summaryEn: "Full responsive desktop console plus focused 6-screen Companion Lite Mode.",
    summaryAr: "لوحة تحكم كاملة ومتجاوبة بالإضافة إلى الوضع السريع (٦ شاشات مرافقة).",
    homePath: "/doctor",
    extraActions: [
      {
        labelEn: "Lite Mode (6 Companion)",
        labelAr: "الوضع السريع (٦ شاشات)",
        path: "/doctor",
        viewport: "mobile",
        doctorMode: "lite",
        kind: "filled",
      },
      {
        labelEn: "Emergency Break-Glass",
        labelAr: "وصول الطوارئ",
        path: "/forbidden",
        viewport: "desktop",
        doctorMode: "full",
        kind: "outlined",
      },
    ],
  },
  {
    roleKey: "nurse",
    titleEn: "Nurse Workspace",
    titleAr: "مساحة التمريض",
    range: "SCR-041 – 043",
    icon: "monitor_heart",
    summaryEn: "Triage readiness board, bedside tablet vitals editor, and follow-up care tasks.",
    summaryAr: "لوحة جاهزية الفرز والعلامات الحيوية اللوحية ومهام المتابعة.",
    homePath: "/nurse",
  },
  {
    roleKey: "receptionist",
    titleEn: "Receptionist Workspace",
    titleAr: "مساحة الاستقبال",
    range: "SCR-044 – 048",
    icon: "meeting_room",
    summaryEn: "Master clinic calendar, assisted booking, room check-in, waitlist, and quick register.",
    summaryAr: "التقويم الشامل والحجز المساعد وتسجيل الحضور وقائمة الانتظار والتسجيل السريع.",
    homePath: "/reception",
  },
  {
    roleKey: "billing",
    titleEn: "Billing & Insurance",
    titleAr: "الفوترة والتأمين",
    range: "SCR-049 – 054",
    icon: "payments",
    summaryEn: "Invoices, NPHIES eligibility checks, claims queue, refunds, VAT payouts, and pricing.",
    summaryAr: "الفواتير والتحقق من الأهلية والمطالبات والاسترداد وتقارير الضريبة والباقات.",
    homePath: "/billing",
  },
  {
    roleKey: "admin",
    titleEn: "Admin Governance",
    titleAr: "الإدارة والحوكمة",
    range: "SCR-055 – 062",
    icon: "shield",
    summaryEn: "Clinic overview, branches & rooms, doctor license review, staff roles, catalog, and audit.",
    summaryAr: "نظرة عامة والفروع والغرف وتراخيص الأطباء والموظفين ودليل الأدوية وسجل التدقيق.",
    homePath: "/admin",
  },
];

const PUBLIC_ROUTES: Array<{ id: string; path: string; en: string; ar: string; icon: M3IconName }> = [
  { id: "SCR-001", path: "/login", en: "Sign In", ar: "تسجيل الدخول", icon: "login" },
  { id: "SCR-002", path: "/signup", en: "Sign Up & OTP", ar: "إنشاء حساب والتحقق", icon: "person_add" },
  { id: "SCR-003", path: "/reset-password", en: "Reset Password", ar: "إعادة تعيين كلمة المرور", icon: "lock" },
  { id: "SCR-004", path: "/consent-gate", en: "Patient Consent Gate", ar: "بوابة موافقة المريض", icon: "verified" },
  { id: "SCR-005", path: "/verify-rx/demo-rx-2026", en: "Verify Prescription QR", ar: "التحقق من الوصفة", icon: "qr_code" },
  { id: "SCR-006", path: "/guest-join/demo-token", en: "Guest Video Join", ar: "انضمام ضيف للفيديو", icon: "videocam" },
  { id: "SCR-007B", path: "/forbidden", en: "403 / Emergency Access", ar: "٤٠٣ / وصول الطوارئ", icon: "shield" },
  { id: "SCR-008", path: "/account", en: "Account & Privacy", ar: "الحساب والخصوصية", icon: "settings" },
  { id: "TOKENS", path: "/?view=tokens", en: "M3 Design System", ar: "نظام التصميم", icon: "dashboard" },
];

const GLOBAL_STATES: Array<{ id: Exclude<GlobalStatePreview, "">; en: string; ar: string }> = [
  { id: "loading", en: "01 Loading", ar: "٠١ جارٍ التحميل" },
  { id: "empty", en: "02 Empty", ar: "٠٢ لا توجد بيانات" },
  { id: "conflict", en: "03 409 Conflict", ar: "٠٣ تعارض ٤٠٩" },
  { id: "audioOnly", en: "04 Audio-Only", ar: "٠٤ صوت فقط" },
  { id: "incorrectCode", en: "05 Bad OTP", ar: "٠٥ رمز خاطئ" },
  { id: "offline", en: "06 Offline", ar: "٠٦ غير متصل" },
  { id: "paymentDeclined", en: "07 Card Declined", ar: "٠٧ دفع مرفوض" },
  { id: "cameraAccess", en: "08 Camera Blocked", ar: "٠٨ إذن الكاميرا" },
  { id: "autoRefunded", en: "09 Auto-Refunded", ar: "٠٩ استرداد تلقائي" },
  { id: "error", en: "10 System Error", ar: "١٠ خطأ النظام" },
];

export function TestCoverScreen() {
  const router = useRouter();
  const { locale, setLocale } = useI18n();
  const { resolvedTheme, setPreference } = useTheme();
  const { setDoctorMode, setViewportPreview, setStatePreview } = useWorkspaceMode();
  const ar = locale === "ar";

  const launchRole = (
    roleKey: string,
    path: string,
    viewport: ViewportPreviewMode,
    doctorMode: DoctorWorkspaceMode = "full",
    state: GlobalStatePreview = "",
  ) => {
    setViewportPreview(viewport);
    setDoctorMode(doctorMode);
    setStatePreview(state);
    const params = new URLSearchParams();
    params.set("viewport", viewport);
    if (roleKey === "doctor") params.set("mode", doctorMode);
    if (state) params.set("state", state);
    const targetWithQuery = `${path}?${params.toString()}`;
    window.location.assign(
      `/api/dev-preview?role=${encodeURIComponent(roleKey)}&to=${encodeURIComponent(targetWithQuery)}`,
    );
  };

  const launchPublic = (path: string, viewport: ViewportPreviewMode = "responsive") => {
    setViewportPreview(viewport);
    setStatePreview("");
    router.push(path);
  };

  return (
    <div className="min-h-dvh bg-surface px-4 py-6 text-on-surface lg:px-8">
      <div className="mx-auto grid max-w-[1280px] gap-6">
        <header className="flex flex-wrap items-center justify-between gap-4 rounded-m3-lg border border-outline-variant bg-surface-container-lowest p-5">
          <div className="flex flex-col gap-1">
            <M3BrandMark
              title={ar ? "عيادات الشفاء — غلاف الاختبار" : "Al-Shifa — Interactive Test Cover"}
              subtitle={
                ar
                  ? "فحص جميع الأدوار (٦٣ شاشة) · تصميم Figma M3 + خادم Rust الحي"
                  : "Inspect all 6 roles & 63 screens · Unified Figma M3 UI + Live Rust Backend"
              }
            />
          </div>

          <div className="flex flex-wrap items-center gap-3">
            <M3SegmentedButton
              ariaLabel={ar ? "المظهر" : "Theme"}
              value={resolvedTheme}
              onChange={(v) => setPreference(v === "dark" ? "Dark" : "Light")}
              segments={[
                { value: "light", label: ar ? "فاتح" : "Light" },
                { value: "dark", label: ar ? "داكن" : "Dark", icon: "dark_mode" },
              ]}
            />
            <M3SegmentedButton
              ariaLabel={ar ? "اللغة" : "Language"}
              value={locale}
              onChange={(v) => setLocale(v === "ar" ? "ar" : "en")}
              segments={[
                { value: "en", label: "English" },
                { value: "ar", label: "العربية" },
              ]}
            />
          </div>
        </header>

        <section className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          {ROLE_CARDS.map((card) => (
            <M3Card
              key={card.roleKey}
              variant="outlined"
              className="flex flex-col justify-between gap-4 p-5"
            >
              <div className="grid gap-2">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2.5">
                    <span className="grid size-10 place-items-center rounded-m3-md bg-primary-container text-on-primary-container">
                      <M3Icon name={card.icon} size={20} />
                    </span>
                    <h2 className="text-title-md text-on-surface">
                      {ar ? card.titleAr : card.titleEn}
                    </h2>
                  </div>
                  <M3Badge tone="neutral">{card.range}</M3Badge>
                </div>
                <p className="text-body-md text-on-surface-variant">
                  {ar ? card.summaryAr : card.summaryEn}
                </p>
              </div>

              <div className="flex flex-wrap gap-2">
                <M3Button
                  variant="filled"
                  onClick={() => launchRole(card.roleKey, card.homePath, "desktop", "full")}
                >
                  {ar ? "سطح المكتب" : "Desktop (1440)"}
                </M3Button>
                <M3Button
                  variant="tonal"
                  onClick={() => launchRole(card.roleKey, card.homePath, "tablet", "full")}
                >
                  {card.roleKey === "nurse"
                    ? ar
                      ? "لوحي بجانب السرير"
                      : "Bedside Tablet"
                    : ar
                      ? "لوحي (900)"
                      : "Tablet (900)"}
                </M3Button>
                <M3Button
                  variant="outlined"
                  onClick={() => launchRole(card.roleKey, card.homePath, "mobile", "full")}
                >
                  {ar ? "جوال (412)" : "Mobile (412)"}
                </M3Button>
                {card.extraActions?.map((extra) => (
                  <M3Button
                    key={extra.labelEn}
                    variant={extra.kind ?? "tonal"}
                    onClick={() =>
                      launchRole(
                        card.roleKey,
                        extra.path,
                        extra.viewport,
                        extra.doctorMode ?? "full",
                      )
                    }
                  >
                    {ar ? extra.labelAr : extra.labelEn}
                  </M3Button>
                ))}
              </div>
            </M3Card>
          ))}
        </section>

        <section className="grid gap-4 lg:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
          <M3Card
            variant="outlined"
            title={ar ? "شاشات الضيف والهوية العامة" : "Guest, Public & Auth Screens"}
            aside={<M3Badge tone="info">SCR-001 – 008</M3Badge>}
          >
            <div className="grid gap-2 sm:grid-cols-2">
              {PUBLIC_ROUTES.map((route) => (
                <M3Row
                  key={route.id}
                  icon={route.icon}
                  title={ar ? route.ar : route.en}
                  detail={`${route.id} · ${route.path}`}
                  onClick={() => launchPublic(route.path, "responsive")}
                />
              ))}
            </div>
          </M3Card>

          <M3Card
            variant="outlined"
            title={ar ? "معاينة الحالات العامة" : "Global States QA"}
            aside={<M3Badge tone="warning">QA</M3Badge>}
          >
            <p className="mb-3 text-body-sm text-on-surface-variant">
              {ar
                ? "افتح أي حالة نظام مباشرة داخل بوابة المريض للتحقق من المظهر في الوضعين الفاتح والداكن."
                : "Launch any global UI state inside the Patient workspace to inspect Light/Dark & RTL fidelity."}
            </p>
            <div className="flex flex-wrap gap-2">
              {GLOBAL_STATES.map((st) => (
                <M3Button
                  key={st.id}
                  variant="neutral"
                  onClick={() => launchRole("patient", "/patient", "desktop", "full", st.id)}
                >
                  {ar ? st.ar : st.en}
                </M3Button>
              ))}
            </div>
          </M3Card>
        </section>
      </div>
    </div>
  );
}
