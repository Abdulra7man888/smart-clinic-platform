"use client";
import { PatientShell } from "@/features/patient/patient-shared";
import { DoctorsScreen } from "@/features/patient/DoctorsScreen";
import { useI18n } from "@/lib/i18n";
import { L } from "@/features/auth/auth-api";
export default function Page() {
  const { locale } = useI18n();
  return <PatientShell activePath="/patient/doctors" title={L(locale, "Find Care", "ابحث عن رعاية")}><DoctorsScreen /></PatientShell>;
}
