"use client";
import { use } from "react";
import { PatientShell } from "@/features/patient/patient-shared";
import { TriageScreen } from "@/features/patient/TriageScreen";
import { useI18n } from "@/lib/i18n";
import { L } from "@/features/auth/auth-api";
export default function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params); const { locale } = useI18n();
  return <PatientShell activePath="/patient/appointments" title={L(locale, "Pre-Visit Triage", "فرز ما قبل الزيارة")}><TriageScreen appointmentId={id} /></PatientShell>;
}
