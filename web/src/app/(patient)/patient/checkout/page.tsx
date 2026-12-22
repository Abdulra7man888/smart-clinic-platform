"use client";
import { Suspense } from "react";
import { PatientShell } from "@/features/patient/patient-shared";
import { CheckoutScreen } from "@/features/patient/CheckoutScreen";
import { useI18n } from "@/lib/i18n";
import { L } from "@/features/auth/auth-api";
export default function Page() {
  const { locale } = useI18n();
  return <PatientShell activePath="/patient/appointments" title={L(locale, "Checkout", "إتمام الحجز")}><Suspense><CheckoutScreen /></Suspense></PatientShell>;
}
