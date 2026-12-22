"use client";
import { PatientShell } from "@/features/patient/patient-shared";
import { HealthProfileScreen } from "@/features/patient/HealthProfileScreen";
import { useI18n } from "@/lib/i18n";
import { L } from "@/features/auth/auth-api";
export default function Page() {
  const { locale } = useI18n();
  return <PatientShell activePath="/patient/profile" title={L(locale, "Health Profile", "الملف الصحي")}><HealthProfileScreen /></PatientShell>;
}
