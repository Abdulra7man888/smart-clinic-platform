"use client";

import React, { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import {
  M3Badge,
  M3BrandMark,
  M3Button,
  M3Card,
  M3Row,
  M3SafetyBanner,
  M3StateView,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { formatClinicalDate } from "@/lib/clinical-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import type { PublicPrescriptionVerificationDto } from "@/lib/prescriptions-api";

/**
 * SCR-005 — Public Pharmacist Prescription Verification Portal (`/verify-rx/[qrHash]`).
 * Calls unauthenticated `GET /public/prescriptions/verify/{qrHash}` returning minimal non-PHI
 * signature validity, prescriber license, patient initials, and live status (`Signed`/`Dispensed`/`Revoked`).
 */
export function VerifyRxScreen({ qrHash }: { qrHash: string }) {
  const { locale, toggleLocale } = useI18n();
  const ar = locale === "ar";
  const [code, setCode] = useState(qrHash);
  const [record, setRecord] = useState<PublicPrescriptionVerificationDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const verifyCode = useCallback(
    async (hashToCheck: string) => {
      const cleaned = hashToCheck.trim();
      if (!cleaned) {
        setRecord(null);
        setLoading(false);
        return;
      }
      setLoading(true);
      setError(null);
      try {
        const res = await apiRequest<PublicPrescriptionVerificationDto>(
          `/public/prescriptions/verify/${encodeURIComponent(cleaned)}`,
          { ctx: { accessToken: null, locale } },
        );
        setRecord(res.data);
      } catch (err) {
        setRecord(null);
        setError(humanizeApiError(err, locale).detail);
      } finally {
        setLoading(false);
      }
    },
    [locale],
  );

  useEffect(() => {
    void verifyCode(qrHash);
  }, [qrHash, verifyCode]);

  const isRevoked = record?.status === "Revoked";
  const isDispensed = record?.status === "Dispensed";
  const isExpired = Boolean(
    record?.expires_at && new Date(`${record.expires_at}T23:59:59Z`).getTime() < Date.now(),
  );

  const headerStatus = isRevoked
    ? "Revoked"
    : isDispensed
      ? "Dispensed"
      : isExpired
        ? "Expired"
        : record
          ? "Signed"
          : "Pending";

  return (
    <main className="min-h-dvh bg-surface px-4 py-8 text-on-surface">
      <div className="mx-auto grid max-w-[640px] gap-4">
        <div className="flex items-center justify-between gap-3">
          <M3BrandMark
            title={ar ? "عيادات الشفاء" : "Al-Shifa"}
            subtitle={ar ? "التحقق من الوصفة الطبية" : "Pharmacist Prescription Verification"}
          />
          <M3Button variant="neutral" icon="language" onClick={toggleLocale}>
            {ar ? "English" : "العربية"}
          </M3Button>
        </div>

        <M3Card variant="outlined" className="grid gap-4 p-5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h1 className="text-title-lg text-on-surface">
              {ar ? "التحقق من رمز الوصفة الطبية" : "Verify Electronic Prescription"}
            </h1>
            {record && <M3StatusBadge status={headerStatus} locale={locale} />}
          </div>

          <div className="grid gap-2.5 @min-[480px]:grid-cols-[minmax(0,1fr)_auto]">
            <M3TextField
              label={ar ? "رمز التحقق من الوصفة" : "Prescription Verification Code"}
              leadingIcon="qr_code"
              value={code}
              onChange={(e) => setCode(e.target.value)}
            />
            <div className="flex items-end">
              <M3Button variant="filled" disabled={!code.trim() || loading} onClick={() => void verifyCode(code)}>
                {ar ? "تحقق" : "Verify"}
              </M3Button>
            </div>
          </div>

          {loading ? (
            <M3StateView variant="loading" title={ar ? "جارٍ التحقق من التوقيع الرقمي…" : "Verifying digital signature…"} />
          ) : error ? (
            <M3SafetyBanner
              variant="critical"
              title={ar ? "تعذر التحقق من رمز الوصفة" : "Verification Code Not Found"}
              description={error}
            />
          ) : record ? (
            <>
              {isRevoked ? (
                <M3SafetyBanner
                  variant="critical"
                  title={ar ? "وصفة ملغاة — لا يُصرف الدواء" : "Prescription Revoked — Do Not Dispense"}
                  description={
                    record.revocation_reason ??
                    (ar
                      ? "أُلغيت هذه الوصفة من قبل الطبيب المعالج."
                      : "This electronic prescription was revoked by the prescribing clinician.")
                  }
                />
              ) : isDispensed ? (
                <M3SafetyBanner
                  variant="info"
                  title={ar ? "تم صرف هذه الوصفة مسبقًا" : "Prescription Already Dispensed"}
                  description={
                    record.dispensed_at
                      ? `${ar ? "تاريخ الصرف:" : "Dispensed on"} ${formatClinicalDate(record.dispensed_at, locale)}`
                      : ar
                        ? "تم توثيق صرف هذه الوصفة."
                        : "Dispensing has already been recorded for this prescription."
                  }
                />
              ) : isExpired ? (
                <M3SafetyBanner
                  variant="warning"
                  title={ar ? "انتهت صلاحية الوصفة" : "Prescription Expired"}
                  description={
                    ar
                      ? `انتهت الصلاحية بتاريخ ${record.expires_at}. يلزم تجديدها من الطبيب.`
                      : `Validity ended on ${record.expires_at}. Please ask the patient to request a renewal.`
                  }
                />
              ) : null}

              <div className="grid gap-2.5">
                <M3Row
                  icon="verified"
                  title={ar ? `رقم الوصفة ${record.prescription_number}` : `Prescription #${record.prescription_number}`}
                  detail={`${record.doctor_full_name} · ${record.clinic_name} · ${ar ? "الترخيص" : "License"} ${record.doctor_license}`}
                />
                <M3Row
                  icon="medication"
                  title={ar ? `عدد الأدوية الموصوفة: ${record.item_count}` : `Prescribed Items: ${record.item_count}`}
                  detail={`${ar ? "الأحرف الأولى للمريض:" : "Patient initials:"} ${record.patient_initials}${record.expires_at ? ` · ${ar ? "صالحة حتى" : "Valid until"} ${record.expires_at}` : ""}`}
                />
                {record.signed_at && (
                  <M3Row
                    icon="shield"
                    title={ar ? "تاريخ التوقيع الرقمي" : "Digitally Signed"}
                    detail={formatClinicalDate(record.signed_at, locale)}
                    status={<M3StatusBadge status={headerStatus} locale={locale} />}
                  />
                )}
              </div>
            </>
          ) : null}

          <div className="flex flex-wrap items-center justify-between gap-2 border-t border-outline-variant pt-3">
            <Link href="/login">
              <M3Button variant="text" icon="arrow_back">
                {ar ? "العودة لتسجيل الدخول" : "Back to Sign In"}
              </M3Button>
            </Link>
            <M3Badge tone="neutral">{ar ? "بوابة التحقق العامة" : "Public Verification Portal"}</M3Badge>
          </div>
        </M3Card>
      </div>
    </main>
  );
}
