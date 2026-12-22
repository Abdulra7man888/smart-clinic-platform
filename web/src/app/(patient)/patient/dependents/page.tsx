"use client";
import { PatientShell } from "@/features/patient/patient-shared";
import { DependentsScreen } from "@/features/patient/DependentsScreen";
import { useI18n } from "@/lib/i18n";
import { L } from "@/features/auth/auth-api";
export default function Page() {
  const { locale } = useI18n();
  return <PatientShell activePath="/patient/dependents" title={L(locale, "Profile & Family", "الملف والعائلة")}><DependentsScreen /></PatientShell>;
}
