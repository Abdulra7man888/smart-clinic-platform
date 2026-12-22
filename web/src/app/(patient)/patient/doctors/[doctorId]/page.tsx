"use client";
import { use } from "react";
import { PatientShell } from "@/features/patient/patient-shared";
import { DoctorProfileScreen } from "@/features/patient/DoctorProfileScreen";
import { useI18n } from "@/lib/i18n";
import { L } from "@/features/auth/auth-api";
export default function Page({ params }: { params: Promise<{ doctorId: string }> }) {
  const { doctorId } = use(params); const { locale } = useI18n();
  return <PatientShell activePath="/patient/doctors" title={L(locale, "Doctor Profile", "ملف الطبيب")}><DoctorProfileScreen doctorId={doctorId} /></PatientShell>;
}
