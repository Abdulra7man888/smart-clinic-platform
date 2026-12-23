"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import { useRouter } from "next/navigation";
import {
  M3ActionMenu,
  M3Button,
  M3Card,
  M3Dialog,
  M3ResponsiveTable,
  M3SafetyBanner,
  M3Select,
  M3StateView,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import type {
  AllergyDto,
  EncounterDetailDto,
  FormularyDrugDto,
  PatientLongitudinalChartDto,
} from "@/lib/clinical-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import type {
  CdsAlertDto,
  CdsCheckResponseDto,
  PrescriptionDto,
  RevokePrescriptionResponseDto,
} from "@/lib/prescriptions-api";
import { useToast } from "@/lib/toast";
import type { PatientSummaryDto } from "@/features/identity-tenancy/types";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

/**
 * SCR-033 — Doctor Electronic Prescriptions & Real-Time Safety Checks (`/doctor/prescriptions`).
 * Wired live to `GET /formulary/drugs`, `POST /prescriptions/cds-check`,
 * `POST /encounters/{id}/prescriptions`, `POST /prescriptions/{id}/sign`,
 * `POST /prescriptions/{id}/revoke`, `POST /prescriptions/{id}/dispense`,
 * and `GET /patients/{patientId}/prescriptions`.
 */
export function DoctorPrescriptionsScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const router = useRouter();
  const { accessToken, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [patients, setPatients] = useState<PatientSummaryDto[]>([]);
  const [selectedPatientId, setSelectedPatientId] = useState("");
  const [encounters, setEncounters] = useState<EncounterDetailDto[]>([]);
  const [selectedEncounterId, setSelectedEncounterId] = useState("");
  const [allergies, setAllergies] = useState<AllergyDto[]>([]);
  const [prescriptions, setPrescriptions] = useState<PrescriptionDto[]>([]);

  const [drugQuery, setDrugQuery] = useState("");
  const [formularyResults, setFormularyResults] = useState<FormularyDrugDto[]>([]);
  const [selectedDrug, setSelectedDrug] = useState<FormularyDrugDto | null>(null);
  const [dosage, setDosage] = useState("1 tablet by mouth nightly");
  const [frequency, setFrequency] = useState("Once daily");
  const [durationDays, setDurationDays] = useState("30");
  const [quantity, setQuantity] = useState("30");
  const [refills, setRefills] = useState("1");

  const [cdsAlerts, setCdsAlerts] = useState<CdsAlertDto[]>([]);
  const [hasHighSeverity, setHasHighSeverity] = useState(false);
  const [overrideReason, setOverrideReason] = useState("");

  const [revokeTarget, setRevokeTarget] = useState<PrescriptionDto | null>(null);
  const [revokeReason, setRevokeReason] = useState("");
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadPatients = useCallback(async () => {
    if (isHydrating || !accessToken || !activeClinicId) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const res = await apiRequest<{ data: PatientSummaryDto[] }>("/doctors/me/patients?limit=50", {
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      setPatients(res.data.data);
      if (res.data.data.length > 0) {
        const firstId = res.data.data[0].id;
        setSelectedPatientId((prev) => prev || firstId);
      }
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, activeClinicId, isHydrating, locale]);

  useEffect(() => {
    void loadPatients();
  }, [loadPatients]);

  const loadPatientData = useCallback(
    async (pid: string) => {
      if (!pid || !accessToken) return;
      const ctx = headersRef.current({ breakGlassId: null });
      try {
        const [chartRes, rxRes] = await Promise.all([
          apiRequest<PatientLongitudinalChartDto>(`/patients/${pid}/chart`, {
            ctx,
            onTokenRefreshed: applyAuthRef.current,
          }),
          apiRequest<{ data: PrescriptionDto[] }>(`/patients/${pid}/prescriptions?limit=30`, {
            ctx,
            onTokenRefreshed: applyAuthRef.current,
          }),
        ]);
        const activeAllergies = (chartRes.data.allergies ?? []).filter((a) => a.status === "Active");
        setAllergies(activeAllergies);
        const encs = chartRes.data.encounters ?? [];
        setEncounters(encs);
        setSelectedEncounterId(encs[0]?.id ?? "");
        setPrescriptions(rxRes.data.data);
      } catch (err) {
        showToast(humanizeApiError(err, locale).detail);
      }
    },
    [accessToken, locale, showToast],
  );

  useEffect(() => {
    setSelectedDrug(null);
    setDrugQuery("");
    setFormularyResults([]);
    setCdsAlerts([]);
    setHasHighSeverity(false);
    setOverrideReason("");
    if (selectedPatientId) void loadPatientData(selectedPatientId);
  }, [loadPatientData, selectedPatientId]);

  const searchFormulary = async (q: string) => {
    setDrugQuery(q);
    if (q.trim().length < 2) {
      setFormularyResults([]);
      return;
    }
    try {
      const res = await apiRequest<{ data: FormularyDrugDto[] }>(
        `/formulary/drugs?q=${encodeURIComponent(q.trim())}&limit=10`,
        { ctx: headersRef.current({ breakGlassId: null }), onTokenRefreshed: applyAuthRef.current },
      );
      setFormularyResults(res.data.data);
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    }
  };

  const selectDrugAndRunSafetyCheck = async (drug: FormularyDrugDto) => {
    setSelectedDrug(drug);
    setDrugQuery(`${drug.generic_name} ${drug.strength}`);
    setFormularyResults([]);
    setOverrideReason("");
    if (!selectedPatientId) return;
    try {
      const res = await apiRequest<CdsCheckResponseDto>("/prescriptions/cds-check", {
        method: "POST",
        body: { patient_id: selectedPatientId, formulary_drug_ids: [drug.id] },
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      setCdsAlerts(res.data.alerts);
      setHasHighSeverity(res.data.has_high_severity_alerts);
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    }
  };

  const handleSignNewPrescription = async () => {
    if (!selectedEncounterId || !selectedDrug) return;
    if (hasHighSeverity && overrideReason.trim().length < 5) {
      showToast(
        L(
          locale,
          "Enter a clinical justification (min. 5 characters) to override this safety alert.",
          "يرجى إدخال مبرر طبي (٥ أحرف على الأقل) لتجاوز تنبيه السلامة.",
        ),
      );
      return;
    }
    setBusy(true);
    const ctx = headersRef.current({ breakGlassId: null });
    try {
      const draftRes = await apiRequest<PrescriptionDto>(
        `/encounters/${selectedEncounterId}/prescriptions`,
        {
          method: "POST",
          body: {
            items: [
              {
                formulary_drug_id: selectedDrug.id,
                dosage_instruction: dosage.trim(),
                frequency: frequency.trim(),
                duration_days: Math.max(1, Number(durationDays) || 30),
                quantity: Math.max(1, Number(quantity) || 30),
                refills_allowed: Math.max(0, Number(refills) || 0),
                cds_override_reason: hasHighSeverity ? overrideReason.trim() : null,
              },
            ],
          },
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      const signRes = await apiRequest<PrescriptionDto>(
        `/prescriptions/${draftRes.data.id}/sign`,
        {
          method: "POST",
          body: {
            cds_override_logged: hasHighSeverity,
            cds_override_reason: hasHighSeverity ? overrideReason.trim() : null,
          },
          ctx,
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      setPrescriptions((prev) => [signRes.data, ...prev]);
      setSelectedDrug(null);
      setDrugQuery("");
      setCdsAlerts([]);
      setHasHighSeverity(false);
      setOverrideReason("");
      showToast(
        L(
          locale,
          `Signed prescription ${signRes.data.prescription_number}`,
          `تم توقيع الوصفة ${signRes.data.prescription_number}`,
        ),
      );
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
      if (selectedPatientId) void loadPatientData(selectedPatientId);
    } finally {
      setBusy(false);
    }
  };

  const confirmRevoke = async () => {
    if (!revokeTarget) return;
    if (revokeReason.trim().length < 5) {
      showToast(
        L(
          locale,
          "Please enter a revocation reason (min. 5 characters).",
          "يرجى إدخال سبب الإلغاء (٥ أحرف على الأقل).",
        ),
      );
      return;
    }
    setBusy(true);
    try {
      const res = await apiRequest<RevokePrescriptionResponseDto>(
        `/prescriptions/${revokeTarget.id}/revoke`,
        {
          method: "POST",
          body: { revocation_reason: revokeReason.trim(), create_replacement_draft: false },
          ctx: headersRef.current({ breakGlassId: null }),
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      setPrescriptions((prev) =>
        prev.map((x) => (x.id === revokeTarget.id ? res.data.revoked_prescription : x)),
      );
      setRevokeTarget(null);
      setRevokeReason("");
      showToast(
        L(
          locale,
          `Revoked ${res.data.revoked_prescription.prescription_number} — verification code invalidated`,
          `تم إلغاء الوصفة ${res.data.revoked_prescription.prescription_number} وإبطال رمز التحقق`,
        ),
      );
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
      if (selectedPatientId) void loadPatientData(selectedPatientId);
    } finally {
      setBusy(false);
    }
  };

  const markDispensed = async (rx: PrescriptionDto) => {
    setBusy(true);
    try {
      const res = await apiRequest<PrescriptionDto>(`/prescriptions/${rx.id}/dispense`, {
        method: "POST",
        body: { dispensed_by_pharmacy_ref: rx.selected_pharmacy_name ?? "Clinic Pharmacy" },
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      setPrescriptions((prev) => prev.map((x) => (x.id === rx.id ? res.data : x)));
      showToast(L(locale, "Prescription marked dispensed", "تم تسجيل صرف الوصفة"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
      if (selectedPatientId) void loadPatientData(selectedPatientId);
    } finally {
      setBusy(false);
    }
  };

  return (
    <M3AppShell
      title={L(locale, "Write & Manage Prescriptions", "الوصفات الطبية")}
      activePath="/doctor/prescriptions"
    >
      <div className="grid min-w-0 max-w-full gap-4">
        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading prescriptions…", "جارٍ تحميل الوصفات…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadPatients()} />
        ) : (
          <>
            <div className="grid gap-3 @min-[640px]:grid-cols-2">
              <M3Select
                label={L(locale, "Patient", "المريض")}
                value={selectedPatientId}
                onChange={(e) => setSelectedPatientId(e.target.value)}
              >
                {patients.length === 0 ? (
                  <option value="">{L(locale, "No patients assigned yet", "لا يوجد مرضى معينون بعد")}</option>
                ) : (
                  patients.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.first_name} {p.last_name} ({p.mrn})
                    </option>
                  ))
                )}
              </M3Select>
              <M3Select
                label={L(locale, "Clinical Visit", "الزيارة السريرية")}
                value={selectedEncounterId}
                onChange={(e) => setSelectedEncounterId(e.target.value)}
              >
                {encounters.length === 0 ? (
                  <option value="">{L(locale, "No visits available", "لا توجد زيارات متاحة")}</option>
                ) : (
                  encounters.map((enc) => (
                    <option key={enc.id} value={enc.id}>
                      {enc.encounter_number} · {enc.encounter_type} ({enc.status})
                    </option>
                  ))
                )}
              </M3Select>
            </div>

            {allergies.length > 0 && (
              <M3SafetyBanner
                variant="critical"
                title={L(
                  locale,
                  `Active Allergies: ${allergies.map((a) => a.allergen_name).join(", ")}`,
                  `الحساسية النشطة: ${allergies.map((a) => a.allergen_name).join("، ")}`,
                )}
                description={L(
                  locale,
                  "Medication safety checks automatically screen every selected drug against documented allergies and active prescriptions.",
                  "يتم فحص كل دواء تلقائيًا ضد سجل الحساسية والوصفات النشطة قبل التوقيع.",
                )}
              />
            )}

            <div className="grid gap-4 @min-[820px]:grid-cols-[minmax(0,1fr)_minmax(0,1.5fr)]">
              <M3Card variant="outlined" title={L(locale, "New Electronic Prescription", "وصفة إلكترونية جديدة")}>
                <div className="grid gap-3">
                  <M3TextField
                    label={L(locale, "Search Approved Medication Catalog", "البحث في دليل الأدوية المعتمد")}
                    value={drugQuery}
                    onChange={(e) => void searchFormulary(e.target.value)}
                    placeholder={L(locale, "Type at least 2 letters (e.g. Atorvastatin)", "أدخل حرفين على الأقل")}
                  />
                  {formularyResults.length > 0 && (
                    <div className="grid gap-1 rounded-m3-md border border-outline-variant bg-surface-container-low p-2">
                      {formularyResults.map((drug) => (
                        <button
                          key={drug.id}
                          type="button"
                          onClick={() => void selectDrugAndRunSafetyCheck(drug)}
                          className="rounded-m3-sm px-2.5 py-2 text-start text-body-md text-on-surface hover:bg-surface-container-high"
                        >
                          <strong>{drug.generic_name}</strong> {drug.strength} ({drug.dosage_form})
                          {drug.brand_name ? ` · ${drug.brand_name}` : ""}
                        </button>
                      ))}
                    </div>
                  )}

                  {cdsAlerts.map((al, idx) => (
                    <M3SafetyBanner
                      key={`${al.formulary_drug_id}-${idx}`}
                      variant={al.requires_override_justification ? "critical" : "warning"}
                      title={`${L(locale, "Clinical Safety Alert", "تنبيه السلامة الدوائية")}: ${al.conflicting_allergen_or_drug}`}
                      description={al.message}
                    />
                  ))}

                  {hasHighSeverity && (
                    <M3TextField
                      label={L(locale, "Clinical Override Justification (min. 5 chars)", "مبرر التجاوز الطبي (٥ أحرف على الأقل)")}
                      value={overrideReason}
                      onChange={(e) => setOverrideReason(e.target.value)}
                    />
                  )}

                  <M3TextField
                    label={L(locale, "Dosage Instructions", "تعليمات الجرعة")}
                    value={dosage}
                    onChange={(e) => setDosage(e.target.value)}
                  />
                  <div className="grid gap-2.5 @min-[480px]:grid-cols-2">
                    <M3TextField
                      label={L(locale, "Frequency", "التكرار")}
                      value={frequency}
                      onChange={(e) => setFrequency(e.target.value)}
                    />
                    <M3TextField
                      label={L(locale, "Duration (Days)", "المدة (أيام)")}
                      type="number"
                      min={1}
                      max={365}
                      value={durationDays}
                      onChange={(e) => setDurationDays(e.target.value)}
                    />
                  </div>
                  <div className="grid gap-2.5 @min-[480px]:grid-cols-2">
                    <M3TextField
                      label={L(locale, "Quantity", "الكمية")}
                      type="number"
                      min={1}
                      value={quantity}
                      onChange={(e) => setQuantity(e.target.value)}
                    />
                    <M3TextField
                      label={L(locale, "Refills Allowed", "عدد مرات إعادة الصرف")}
                      type="number"
                      min={0}
                      max={12}
                      value={refills}
                      onChange={(e) => setRefills(e.target.value)}
                    />
                  </div>
                  <M3Button
                    variant="filled"
                    icon="qr_code"
                    disabled={
                      busy ||
                      !selectedEncounterId ||
                      !selectedDrug ||
                      !dosage.trim() ||
                      (hasHighSeverity && overrideReason.trim().length < 5)
                    }
                    onClick={() => void handleSignNewPrescription()}
                  >
                    {L(locale, "Sign & Generate Code", "توقيع وإصدار الرمز")}
                  </M3Button>
                </div>
              </M3Card>

              <M3ResponsiveTable
                ariaLabel={L(locale, "Issued prescriptions", "الوصفات الصادرة")}
                emptyTitle={L(locale, "No prescriptions issued yet", "لا توجد وصفات صادرة بعد")}
                emptyDetail={L(
                  locale,
                  "Select a medication from the catalog to run safety screening and issue a signed prescription.",
                  "اختر دواءً من الدليل لإجراء فحص السلامة وإصدار وصفة موقّعة.",
                )}
                columns={[
                  L(locale, "Number", "الرقم"),
                  L(locale, "Medications", "الأدوية"),
                  L(locale, "Status", "الحالة"),
                  L(locale, "Actions", "إجراءات"),
                ]}
                rows={prescriptions.map((rx) => ({
                  id: rx.id,
                  cells: [
                    rx.prescription_number,
                    rx.items.length > 0
                      ? rx.items.map((it) => `${it.drug_name_snapshot} ${it.strength_snapshot}`).join(", ")
                      : L(locale, "Draft (no items)", "مسودة"),
                    <M3StatusBadge key={`st-${rx.id}`} status={rx.status} locale={locale} />,
                    rx.status === "Signed" ? (
                      <M3ActionMenu
                        key={`act-${rx.id}`}
                        ariaLabel={L(locale, `Actions for ${rx.prescription_number}`, `إجراءات ${rx.prescription_number}`)}
                        items={[
                          ...(rx.qr_verification_hash
                            ? [
                                {
                                  id: "verify",
                                  label: L(locale, "Open Verification Code", "عرض رمز التحقق"),
                                  icon: "qr_code" as const,
                                  onClick: () => router.push(`/verify-rx/${rx.qr_verification_hash}`),
                                },
                              ]
                            : []),
                          {
                            id: "dispense",
                            label: L(locale, "Mark Dispensed", "تسجيل الصرف"),
                            icon: "check_circle",
                            onClick: () => void markDispensed(rx),
                          },
                          {
                            id: "revoke",
                            label: L(locale, "Revoke Prescription", "إلغاء الوصفة"),
                            icon: "delete",
                            danger: true,
                            onClick: () => {
                              setRevokeTarget(rx);
                              setRevokeReason("");
                            },
                          },
                        ]}
                      />
                    ) : (
                      "—"
                    ),
                  ],
                }))}
              />
            </div>
          </>
        )}
      </div>

      <M3Dialog
        open={revokeTarget !== null}
        onClose={() => setRevokeTarget(null)}
        icon="warning"
        destructive
        title={L(locale, "Revoke Prescription?", "إلغاء الوصفة الطبية؟")}
        confirmLabel={L(locale, "Revoke Prescription", "تأكيد الإلغاء")}
        cancelLabel={L(locale, "Keep Active", "إبقاء نشطة")}
        onConfirm={() => void confirmRevoke()}
      >
        <div className="grid gap-3">
          <p>
            {L(
              locale,
              `Revoking ${revokeTarget?.prescription_number ?? ""} immediately invalidates its pharmacy verification code so it cannot be dispensed.`,
              `سيؤدي إلغاء ${revokeTarget?.prescription_number ?? ""} إلى إبطال رمز التحقق فورًا لمنع صرفها.`,
            )}
          </p>
          <M3TextField
            label={L(locale, "Reason for Revocation (min. 5 chars)", "سبب الإلغاء (٥ أحرف على الأقل)")}
            value={revokeReason}
            onChange={(e) => setRevokeReason(e.target.value)}
          />
        </div>
      </M3Dialog>
    </M3AppShell>
  );
}
