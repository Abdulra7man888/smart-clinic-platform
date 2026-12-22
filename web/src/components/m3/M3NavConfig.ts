import type { UserProfileDto } from "@/lib/api-client";
import type { M3NavItem } from "./M3Navigation";

export type M3Role = UserProfileDto["role"];

type NavSpec = {
  id: string;
  icon: M3NavItem["icon"];
  en: string;
  ar: string;
  shortEn?: string;
  shortAr?: string;
  href: string;
  inRail?: boolean;
  inBar?: boolean;
};

/**
 * 1:1 Figma Navigation Matrix (Page 02 §31:67):
 * - Drawers: Patient 31:271, Doctor 31:325 / RTL 31:586, Nurse 31:396,
 *   Receptionist 31:429, Billing 31:472, Admin 31:522
 * - Tablet Rails: Patient 31:209 (6 items), Nurse 31:247 (3 items)
 * - Mobile Bars: Patient 31:117 / RTL 31:179 (5 items), Doctor 31:146 (4 items)
 */
const ROLE_NAV_SPECS: Record<M3Role, NavSpec[]> = {
  Patient: [
    { id: "home", icon: "home", en: "Home", ar: "الرئيسية", href: "/patient", inRail: true, inBar: true },
    { id: "care", icon: "search", en: "Find Care", ar: "الأطباء", shortEn: "Care", shortAr: "الأطباء", href: "/patient/doctors", inRail: true, inBar: true },
    { id: "visits", icon: "calendar", en: "My Visits", ar: "مواعيدي", shortEn: "Visits", shortAr: "مواعيدي", href: "/patient/appointments", inRail: true, inBar: true },
    { id: "records", icon: "folder", en: "Health Records", ar: "سجلاتي", shortEn: "Records", shortAr: "سجلاتي", href: "/patient/records/timeline", inRail: true, inBar: true },
    { id: "prescriptions", icon: "medication", en: "Prescriptions", ar: "الوصفات", shortEn: "Meds", shortAr: "الوصفات", href: "/patient/records/prescriptions" },
    { id: "billing", icon: "payments", en: "Billing & Plans", ar: "الفواتير", shortEn: "Billing", shortAr: "الفواتير", href: "/patient/billing/invoices", inRail: true },
    { id: "profile", icon: "person", en: "Profile & Family", ar: "حسابي", shortEn: "Profile", shortAr: "حسابي", href: "/patient/profile", inRail: true, inBar: true },
  ],
  Doctor: [
    { id: "queue", icon: "dashboard", en: "Daily Queue", ar: "الجدول اليومي", shortEn: "Queue", shortAr: "الجدول", href: "/doctor", inRail: true, inBar: true },
    { id: "availability", icon: "calendar", en: "Availability", ar: "أوقات العمل", shortEn: "Schedule", shortAr: "التوفر", href: "/doctor/schedule", inRail: true },
    { id: "waiting", icon: "schedule", en: "Waiting Room", ar: "غرفة الانتظار", shortEn: "Waiting", shortAr: "الانتظار", href: "/doctor/waiting-room", inRail: true, inBar: true },
    { id: "call", icon: "videocam", en: "Live Call", ar: "الاستشارة المباشرة", shortEn: "Call", shortAr: "مكالمة", href: "/doctor/waiting-room", inRail: true },
    { id: "labs", icon: "science", en: "Lab Reviews", ar: "نتائج التحاليل", shortEn: "Labs", shortAr: "التحاليل", href: "/doctor/labs", inRail: true, inBar: true },
    { id: "messages", icon: "chat", en: "Messages", ar: "الرسائل", shortEn: "Messages", shortAr: "الرسائل", href: "/doctor/follow-up", inRail: true },
    { id: "patients", icon: "person", en: "My Patients", ar: "ملفات المرضى", shortEn: "Patients", shortAr: "المرضى", href: "/doctor/patients", inRail: true, inBar: true },
    { id: "payouts", icon: "payments", en: "Activity & Pay", ar: "النشاط والمستحقات", shortEn: "Payouts", shortAr: "المستحقات", href: "/doctor/payouts" },
    { id: "credentials", icon: "verified", en: "Credentials", ar: "الاعتمادات", shortEn: "Licenses", shortAr: "الاعتمادات", href: "/doctor/credentials" },
  ],
  Nurse: [
    { id: "triage", icon: "dashboard", en: "Triage Board", ar: "لوحة الفرز", shortEn: "Triage", shortAr: "الفرز", href: "/nurse", inRail: true, inBar: true },
    { id: "vitals", icon: "monitor_heart", en: "Vitals Editor", ar: "العلامات الحيوية", shortEn: "Vitals", shortAr: "العلامات", href: "/nurse/triage/vitals", inRail: true, inBar: true },
    { id: "tasks", icon: "check_circle", en: "Follow-Up Tasks", ar: "مهام المتابعة", shortEn: "Follow-Ups", shortAr: "المتابعة", href: "/nurse/care-tasks", inRail: true, inBar: true },
  ],
  Receptionist: [
    { id: "calendar", icon: "calendar", en: "Master Calendar", ar: "الجدول الشامل", shortEn: "Calendar", shortAr: "الجدول", href: "/reception", inRail: true, inBar: true },
    { id: "book", icon: "add", en: "Book Visit", ar: "حجز موعد", shortEn: "Book", shortAr: "حجز", href: "/reception/book", inRail: true, inBar: true },
    { id: "rooms", icon: "meeting_room", en: "Check-In & Rooms", ar: "الحضور والغرف", shortEn: "Rooms", shortAr: "الغرف", href: "/reception/rooms", inRail: true, inBar: true },
    { id: "waitlist", icon: "schedule", en: "Waitlist", ar: "قائمة الانتظار", shortEn: "Waitlist", shortAr: "الانتظار", href: "/reception/waitlist", inRail: true, inBar: true },
    { id: "register", icon: "person_add", en: "Quick Register", ar: "تسجيل سريع", shortEn: "Register", shortAr: "تسجيل", href: "/reception/register-patient", inRail: true, inBar: true },
  ],
  BillingSpecialist: [
    { id: "invoices", icon: "receipt", en: "Invoices", ar: "الفواتير", shortEn: "Invoices", shortAr: "الفواتير", href: "/billing", inRail: true, inBar: true },
    { id: "insurance", icon: "verified_user", en: "Insurance", ar: "التأمين", shortEn: "Insurance", shortAr: "التأمين", href: "/billing/eligibility", inRail: true, inBar: true },
    { id: "claims", icon: "assignment", en: "Claims Queue", ar: "المطالبات", shortEn: "Claims", shortAr: "المطالبات", href: "/billing/claims", inRail: true, inBar: true },
    { id: "reports", icon: "bar_chart", en: "VAT & Payouts", ar: "الضريبة والمستحقات", shortEn: "Reports", shortAr: "التقارير", href: "/billing/reports", inRail: true, inBar: true },
    { id: "pricing", icon: "sell", en: "Pricing & Plans", ar: "التسعير والباقات", shortEn: "Pricing", shortAr: "التسعير", href: "/billing/pricing", inRail: true, inBar: true },
  ],
  Admin: [
    { id: "overview", icon: "dashboard", en: "Clinic Overview", ar: "نظرة عامة", shortEn: "Overview", shortAr: "نظرة عامة", href: "/admin", inRail: true, inBar: true },
    { id: "org", icon: "apartment", en: "Branches & Rooms", ar: "الفروع والغرف", shortEn: "Branches", shortAr: "الفروع", href: "/admin/organization", inRail: true, inBar: true },
    { id: "licenses", icon: "verified", en: "Doctor Licenses", ar: "تراخيص الأطباء", shortEn: "Licenses", shortAr: "التراخيص", href: "/admin/doctor-verification", inRail: true, inBar: true },
    { id: "staff", icon: "group", en: "Staff & Roles", ar: "الموظفون والصلاحيات", shortEn: "Staff", shortAr: "الموظفون", href: "/admin/staff", inRail: true },
    { id: "catalog", icon: "local_pharmacy", en: "Drug Catalog", ar: "دليل الأدوية", shortEn: "Catalog", shortAr: "الأدوية", href: "/admin/catalog", inRail: true },
    { id: "audit", icon: "shield", en: "Audit Log", ar: "سجل التدقيق", shortEn: "Audit", shortAr: "التدقيق", href: "/admin/audit-logs", inRail: true, inBar: true },
    { id: "emergency", icon: "warning", en: "Emergency Access", ar: "الوصول الطارئ", shortEn: "Emergency", shortAr: "الطوارئ", href: "/admin/break-glass", inRail: true },
    { id: "settings", icon: "settings", en: "Settings", ar: "الإعدادات", shortEn: "Settings", shortAr: "الإعدادات", href: "/admin/settings", inRail: true, inBar: true },
  ],
};

export const M3_PORTAL_LABELS: Record<M3Role, [string, string]> = {
  Patient: ["Patient Portal", "بوابة المريض"],
  Doctor: ["Doctor Console", "لوحة الطبيب"],
  Nurse: ["Nurse Triage", "فرز التمريض"],
  Receptionist: ["Front Desk", "الاستقبال"],
  BillingSpecialist: ["Billing", "الفوترة"],
  Admin: ["Admin", "الإدارة"],
};

function toNavItem(spec: NavSpec, locale: "en" | "ar", compact = false): M3NavItem {
  const label = compact
    ? (locale === "ar" ? (spec.shortAr ?? spec.ar) : (spec.shortEn ?? spec.en))
    : (locale === "ar" ? spec.ar : spec.en);
  return { id: spec.id, icon: spec.icon, label, href: spec.href };
}

export function m3NavItemsForRole(role: M3Role, locale: "en" | "ar"): M3NavItem[] {
  return ROLE_NAV_SPECS[role].map((s) => toNavItem(s, locale, false));
}

export function m3RailItemsForRole(role: M3Role, locale: "en" | "ar"): M3NavItem[] {
  const filtered = ROLE_NAV_SPECS[role].filter((s) => s.inRail);
  return (filtered.length ? filtered : ROLE_NAV_SPECS[role].slice(0, 6)).map((s) => toNavItem(s, locale, true));
}

export function m3BarItemsForRole(role: M3Role, locale: "en" | "ar"): M3NavItem[] {
  const filtered = ROLE_NAV_SPECS[role].filter((s) => s.inBar);
  return (filtered.length ? filtered : ROLE_NAV_SPECS[role].slice(0, 5)).map((s) => toNavItem(s, locale, true));
}

export const M3_ROLE_NAV: Record<"patient" | "doctor", M3NavItem[]> = {
  patient: m3NavItemsForRole("Patient", "en"),
  doctor: m3NavItemsForRole("Doctor", "en"),
};
