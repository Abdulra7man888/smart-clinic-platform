"use client";
import { PatientShell } from "@/features/patient/patient-shared";
import { VisitsScreen } from "@/features/patient/VisitsScreen";
import { useI18n } from "@/lib/i18n";
import { L } from "@/features/auth/auth-api";
export default function Page() {
  const { locale } = useI18n();
  return <PatientShell activePath="/patient/appointments" title={L(locale, "My Visits", "زياراتي")}><VisitsScreen /></PatientShell>;
}
