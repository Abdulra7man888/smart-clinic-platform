"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import Link from "next/link";
import {
  M3BottomSheet,
  M3Button,
  M3Card,
  M3StateView,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import type {
  PresignedDownloadResponseDto,
  PrescriptionDto,
} from "@/lib/prescriptions-api";
import { useToast } from "@/lib/toast";
import { L, PatientShell } from "./patient-shared";

/**
 * SCR-022 — Patient Prescriptions & Pharmacy Fulfillment (`/patient/records/prescriptions`).
 * Wired live to `GET /patients/{patientId}/prescriptions`, `PATCH /prescriptions/{id}/pharmacy`,
 * `GET /prescriptions/{id}/pdf-url`, and public verification links (`/verify-rx/{qrHash}`).
 */
export function PatientPrescriptionsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, user, activePatientProfileId, headersCtx, applyAuthResponse, isHydrating } =
    useAuth();

  const patientId = activePatientProfileId ?? user?.patient_id ?? null;

  const [prescriptions, setPrescriptions] = useState<PrescriptionDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [pharmacyTarget, setPharmacyTarget] = useState<PrescriptionDto | null>(null);
  const [pharmacyName, setPharmacyName] = useState("");

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadPrescriptions = useCallback(async () => {
    if (isHydrating || !accessToken || !patientId) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const res = await apiRequest<{ data: PrescriptionDto[] }>(
        `/patients/${patientId}/prescriptions?limit=30`,
        { ctx: headersRef.current(), onTokenRefreshed: applyAuthRef.current },
      );
      setPrescriptions(res.data.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, isHydrating, locale, patientId]);

  useEffect(() => {
    void loadPrescriptions();
  }, [loadPrescriptions]);

  const handleSavePharmacy = async () => {
    if (!pharmacyTarget || pharmacyName.trim().length < 2) return;
    setBusyId(pharmacyTarget.id);
    try {
      const res = await apiRequest<PrescriptionDto>(
        `/prescriptions/${pharmacyTarget.id}/pharmacy`,
        {
          method: "PATCH",
          body: {
            selected_pharmacy_name: pharmacyName.trim(),
            dispatch_e_dispensing: true,
          },
          ctx: headersRef.current(),
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      setPrescriptions((prev) => prev.map((x) => (x.id === pharmacyTarget.id ? res.data : x)));
      setPharmacyTarget(null);
      setPharmacyName("");
      showToast(
        L(
          locale,
          `Prescription sent to ${res.data.selected_pharmacy_name ?? "selected pharmacy"}`,
          `تم إرسال الوصفة إلى ${res.data.selected_pharmacy_name ?? "الصيدلية المختارة"}`,
        ),
      );
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusyId(null);
    }
  };

  const handleDownloadPdf = async (rx: PrescriptionDto) => {
    setBusyId(rx.id);
    try {
      const res = await apiRequest<PresignedDownloadResponseDto>(
        `/prescriptions/${rx.id}/pdf-url`,
        { ctx: headersRef.current(), onTokenRefreshed: applyAuthRef.current },
      );
      window.open(res.data.download_url, "_blank", "noopener,noreferrer");
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusyId(null);
    }
  };

  return (
    <PatientShell
      activePath="/patient/records/prescriptions"
      title={L(locale, "Prescriptions", "الوصفات الطبية")}
    >
      <div className="grid min-w-0 max-w-full gap-3">
        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading prescriptions…", "جارٍ تحميل الوصفات…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadPrescriptions()} />
        ) : prescriptions.length === 0 ? (
          <M3StateView
            variant="empty"
            title={L(locale, "No prescriptions yet", "لا توجد وصفات طبية بعد")}
            description={L(
              locale,
              "Signed electronic prescriptions from your visits will appear here with pharmacy verification codes.",
              "ستظهر وصفاتك الطبية الموقّعة هنا مع رموز التحقق الخاصة بالصيدلية.",
            )}
          />
        ) : (
          prescriptions.map((rx) => {
            const firstItem = rx.items[0];
            const headline = firstItem
              ? `${firstItem.drug_name_snapshot} ${firstItem.strength_snapshot}${rx.items.length > 1 ? ` (+${rx.items.length - 1})` : ""}`
              : rx.prescription_number;
            const instructions = firstItem
              ? `${firstItem.dosage_instruction} · ${firstItem.frequency} (${firstItem.duration_days} ${L(locale, "days", "أيام")})`
              : L(locale, "Draft prescription", "مسودة وصفة");
            const refills = firstItem?.refills_allowed ?? 0;

            return (
              <M3Card key={rx.id} variant="outlined" className="grid gap-3 p-4">
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <div className="min-w-0">
                    <h2 className="text-title-md text-on-surface">{headline}</h2>
                    <p className="text-body-sm text-on-surface-variant">{instructions}</p>
                    {rx.selected_pharmacy_name && (
                      <p className="mt-1 text-label-md text-primary">
                        {L(locale, `Pharmacy: ${rx.selected_pharmacy_name}`, `الصيدلية: ${rx.selected_pharmacy_name}`)}
                      </p>
                    )}
                  </div>
                  <M3StatusBadge status={rx.status} locale={locale} />
                </div>

                <div className="flex flex-wrap items-center justify-between gap-2 border-t border-outline-variant pt-3">
                  <span className="text-label-md text-on-surface-variant">
                    {L(
                      locale,
                      `Ref #${rx.prescription_number} · ${refills} refills${rx.expires_at ? ` · Valid until ${rx.expires_at}` : ""}`,
                      `رقم ${rx.prescription_number} · ${refills} إعادة صرف${rx.expires_at ? ` · صالحة حتى ${rx.expires_at}` : ""}`,
                    )}
                  </span>
                  <div className="flex flex-wrap gap-2">
                    {rx.status === "Signed" && (
                      <M3Button
                        variant="outlined"
                        icon="medication"
                        disabled={busyId === rx.id}
                        onClick={() => {
                          setPharmacyTarget(rx);
                          setPharmacyName(rx.selected_pharmacy_name ?? "");
                        }}
                      >
                        {L(locale, "Select Pharmacy", "اختيار الصيدلية")}
                      </M3Button>
                    )}
                    {rx.status !== "Draft" && (
                      <M3Button
                        variant="outlined"
                        icon="download"
                        disabled={busyId === rx.id}
                        onClick={() => void handleDownloadPdf(rx)}
                      >
                        {L(locale, "Download PDF", "تحميل PDF")}
                      </M3Button>
                    )}
                    {rx.qr_verification_hash && (
                      <Link href={`/verify-rx/${rx.qr_verification_hash}`}>
                        <M3Button variant="tonal" icon="qr_code">
                          {L(locale, "Show Pharmacy Code", "عرض رمز الصيدلية")}
                        </M3Button>
                      </Link>
                    )}
                  </div>
                </div>
              </M3Card>
            );
          })
        )}
      </div>

      <M3BottomSheet
        open={pharmacyTarget !== null}
        onClose={() => setPharmacyTarget(null)}
        title={L(locale, "Select Fulfillment Pharmacy", "اختيار صيدلية الصرف")}
      >
        <div className="grid gap-3">
          <M3TextField
            label={L(locale, "Pharmacy Name & Branch", "اسم الصيدلية والفرع")}
            value={pharmacyName}
            onChange={(e) => setPharmacyName(e.target.value)}
            placeholder={L(locale, "e.g. Al-Nahdi Pharmacy — Olaya", "مثال: صيدلية النهدي — العليا")}
          />
          <div className="flex gap-2 pt-2">
            <M3Button variant="outlined" fullWidth onClick={() => setPharmacyTarget(null)}>
              {L(locale, "Cancel", "إلغاء")}
            </M3Button>
            <M3Button
              variant="filled"
              fullWidth
              disabled={!pharmacyTarget || pharmacyName.trim().length < 2 || busyId === pharmacyTarget.id}
              onClick={() => void handleSavePharmacy()}
            >
              {L(locale, "Send to Pharmacy", "إرسال للصيدلية")}
            </M3Button>
          </div>
        </div>
      </M3BottomSheet>
    </PatientShell>
  );
}
