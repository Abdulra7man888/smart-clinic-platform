"use client";

import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import Link from "next/link";
import {
  M3ActionMenu,
  M3Badge,
  M3BottomSheet,
  M3Button,
  M3Card,
  M3Dialog,
  M3Row,
  M3SafetyBanner,
  M3Select,
  M3StateView,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { ApiClientError, apiRequest, type BreakGlassEventDto } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import {
  formatClinicalDate,
  formatRemainingCountdown,
  type AllergenType,
  type AllergyDto,
  type AllergyInputDto,
  type AllergySeverity,
  type PatientLongitudinalChartDto,
} from "@/lib/clinical-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

/**
 * SCR-037B — Unified Doctor/Nurse Longitudinal Patient Chart (`/doctor/patients/[patientId]/chart`).
 * Supports normal ReBAC access AND time-boxed Read-Only Emergency Access (Break-Glass) with live countdown.
 */
export function DoctorPatientChartScreen({ patientId }: { patientId: string }) {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const {
    accessToken,
    activeClinicId,
    activeBreakGlass,
    setActiveBreakGlass,
    revokeBreakGlass,
    headersCtx,
    applyAuthResponse,
    isHydrating,
  } = useAuth();

  const [chart, setChart] = useState<PatientLongitudinalChartDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [breakGlassEligible, setBreakGlassEligible] = useState(false);
  const [justification, setJustification] = useState("");
  const [activatingBg, setActivatingBg] = useState(false);
  const [nowMs, setNowMs] = useState(() => Date.now());

  // Allergy Create/Edit sheet & Refute dialog
  const [sheetOpen, setSheetOpen] = useState(false);
  const [editingAllergy, setEditingAllergy] = useState<AllergyDto | null>(null);
  const [allergenName, setAllergenName] = useState("");
  const [allergenType, setAllergenType] = useState<AllergenType>("Drug");
  const [severity, setSeverity] = useState<AllergySeverity>("Severe");
  const [reaction, setReaction] = useState("");
  const [rxCode, setRxCode] = useState("");
  const [savingAllergy, setSavingAllergy] = useState(false);
  const [refuteTarget, setRefuteTarget] = useState<AllergyDto | null>(null);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const scopedBreakGlassId =
    activeBreakGlass && activeBreakGlass.patientId === patientId ? activeBreakGlass.id : null;

  const loadChart = useCallback(
    async (breakGlassOverrideId?: string | null) => {
      if (isHydrating || !accessToken) {
        setLoading(false);
        return;
      }
      setLoading(true);
      setError(null);
      setBreakGlassEligible(false);
      try {
        const effectiveBgId =
          breakGlassOverrideId !== undefined ? breakGlassOverrideId : scopedBreakGlassId;
        const ctx = headersRef.current({ breakGlassId: effectiveBgId });
        const res = await apiRequest<PatientLongitudinalChartDto>(
          `/patients/${patientId}/chart`,
          { ctx, onTokenRefreshed: applyAuthRef.current },
        );
        setChart(res.data);
      } catch (err) {
        if (err instanceof ApiClientError && err.problem.status === 403 && err.problem.break_glass_eligible) {
          setBreakGlassEligible(true);
        }
        setError(humanizeApiError(err, locale).detail);
      } finally {
        setLoading(false);
      }
    },
    [accessToken, isHydrating, locale, patientId, scopedBreakGlassId],
  );

  useEffect(() => {
    void loadChart();
  }, [activeClinicId, scopedBreakGlassId, loadChart]);

  const activeBanner = chart?.break_glass_banner ?? null;
  useEffect(() => {
    if (!activeBanner) return;
    const expiresMs = new Date(activeBanner.expires_at).getTime();
    setNowMs(Date.now());
    const id = window.setInterval(() => {
      const now = Date.now();
      setNowMs(now);
      if (now >= expiresMs) {
        window.clearInterval(id);
        setActiveBreakGlass(null);
        setChart(null);
        void loadChart(null);
      }
    }, 1000);
    return () => window.clearInterval(id);
  }, [activeBanner, loadChart, setActiveBreakGlass]);

  const activeAllergies = useMemo(
    () => (chart?.allergies ?? []).filter((a) => a.status === "Active"),
    [chart],
  );

  const recentDiagnoses = useMemo(
    () => (chart?.encounters ?? []).flatMap((enc) => enc.diagnoses),
    [chart],
  );

  const isReadOnly = chart?.is_read_only ?? false;

  const activateBreakGlass = async () => {
    if (justification.trim().length < 15) return;
    setActivatingBg(true);
    try {
      const res = await apiRequest<BreakGlassEventDto>("/compliance/break-glass", {
        method: "POST",
        body: {
          patient_id: patientId,
          clinical_justification: justification.trim(),
        },
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      setActiveBreakGlass({
        id: res.data.id,
        patientId: res.data.patient_id,
        expiresAt: res.data.expires_at,
      });
      setJustification("");
      showToast(L(locale, "Emergency read-only chart access granted", "تم منح الوصول الطارئ للقراءة فقط"));
      await loadChart(res.data.id);
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setActivatingBg(false);
    }
  };

  const endBreakGlassEarly = async () => {
    try {
      await revokeBreakGlass();
      showToast(L(locale, "Emergency access session ended", "تم إنهاء جلسة الوصول الطارئ"));
      setChart(null);
      await loadChart(null);
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    }
  };

  const openAddAllergy = () => {
    setEditingAllergy(null);
    setAllergenName("");
    setAllergenType("Drug");
    setSeverity("Severe");
    setReaction("");
    setRxCode("");
    setSheetOpen(true);
  };

  const openEditAllergy = (al: AllergyDto) => {
    setEditingAllergy(al);
    setAllergenName(al.allergen_name);
    setAllergenType(al.allergen_type);
    setSeverity(al.severity);
    setReaction(al.reaction);
    setRxCode(al.rxnorm_or_atc_code ?? "");
    setSheetOpen(true);
  };

  const saveAllergy = async () => {
    if (!allergenName.trim() || !reaction.trim()) return;
    setSavingAllergy(true);
    try {
      const payload: AllergyInputDto = {
        allergen_name: allergenName.trim(),
        allergen_type: allergenType,
        rxnorm_or_atc_code: rxCode.trim() || null,
        reaction: reaction.trim(),
        severity,
        status: editingAllergy?.status ?? "Active",
      };
      if (editingAllergy) {
        await apiRequest<AllergyDto>(`/patients/${patientId}/allergies/${editingAllergy.id}`, {
          method: "PATCH",
          body: payload,
          ctx: headersRef.current({ breakGlassId: null }),
          onTokenRefreshed: applyAuthRef.current,
        });
        showToast(L(locale, "Allergy updated on patient chart", "تم تحديث الحساسية في ملف المريض"));
      } else {
        await apiRequest<AllergyDto>(`/patients/${patientId}/allergies`, {
          method: "POST",
          body: payload,
          ctx: headersRef.current({ breakGlassId: null }),
          onTokenRefreshed: applyAuthRef.current,
        });
        showToast(L(locale, "Allergy recorded on patient chart", "تم توثيق الحساسية في ملف المريض"));
      }
      setSheetOpen(false);
      await loadChart();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSavingAllergy(false);
    }
  };

  const confirmRefuteAllergy = async () => {
    if (!refuteTarget) return;
    setSavingAllergy(true);
    try {
      await apiRequest(`/patients/${patientId}/allergies/${refuteTarget.id}`, {
        method: "DELETE",
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      showToast(
        L(locale, `Marked ${refuteTarget.allergen_name} allergy as refuted`, `تم تحديث حالة حساسية ${refuteTarget.allergen_name}`),
      );
      setRefuteTarget(null);
      await loadChart();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setSavingAllergy(false);
    }
  };

  const patientDisplayName = chart
    ? locale === "ar" && chart.patient.full_name_ar
      ? chart.patient.full_name_ar
      : `${chart.patient.first_name} ${chart.patient.last_name}`
    : L(locale, "Patient Chart", "ملف المريض السريري");

  return (
    <M3AppShell title={patientDisplayName} activePath="/doctor/patients">
      <div className="grid min-w-0 max-w-full gap-4">
        {loading && !chart ? (
          <M3StateView variant="loading" title={L(locale, "Loading patient chart…", "جارٍ تحميل ملف المريض…")} />
        ) : breakGlassEligible ? (
          <M3Card
            variant="outlined"
            title={L(locale, "Emergency Chart Access Required", "يلزم طلب وصول طارئ للملف")}
          >
            <div className="grid gap-3">
              <M3SafetyBanner
                variant="warning"
                title={L(locale, "Restricted Patient Record", "ملف مريض محمي")}
                description={L(
                  locale,
                  "You do not have an active care relationship with this patient. In an emergency, document your clinical justification to open a time-limited Read-Only chart.",
                  "لا توجد علاقة رعاية نشطة مع هذا المريض. في الحالات الطارئة يمكنك توثيق السبب الطبي لفتح الملف للقراءة فقط لفترة محدودة.",
                )}
              />
              <div className="flex w-full min-w-0 max-w-full flex-col gap-1.5">
                <label htmlFor="bg-justification" className="text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">
                  {L(locale, "Clinical Justification (min. 15 characters)", "المبرر الطبي (١٥ حرفًا على الأقل)")}
                </label>
                <textarea
                  id="bg-justification"
                  rows={3}
                  value={justification}
                  onChange={(e) => setJustification(e.target.value)}
                  placeholder={L(locale, "e.g. Acute emergency triage consult requiring immediate allergy and medication review", "مثال: استشارة طارئة تتطلب مراجعة فورية للحساسية والأدوية النشطة")}
                  className="w-full min-w-0 rounded-m3-md border border-outline-variant bg-surface-container-lowest p-3 text-body-md text-on-surface outline-none transition-colors focus:border-2 focus:border-primary"
                />
              </div>
              <div className="flex flex-wrap gap-2">
                <M3Button
                  variant="filled"
                  icon="warning"
                  disabled={activatingBg || justification.trim().length < 15}
                  onClick={() => void activateBreakGlass()}
                >
                  {L(locale, "Open Read-Only Emergency Chart", "فتح الملف الطارئ للقراءة فقط")}
                </M3Button>
                <Link href="/doctor/patients">
                  <M3Button variant="outlined">{L(locale, "Back to Patients", "العودة لقائمة المرضى")}</M3Button>
                </Link>
              </div>
            </div>
          </M3Card>
        ) : error || !chart ? (
          <M3StateView
            variant="error"
            description={error ?? L(locale, "Unable to load patient chart", "تعذر تحميل ملف المريض")}
            onAction={() => void loadChart()}
          />
        ) : (
          <>
            {/* Break-Glass Read-Only Countdown Banner (SCR-037B) */}
            {activeBanner && (
              <M3SafetyBanner
                variant="breakGlass"
                title={L(
                  locale,
                  `Emergency Read-Only Access · Expires in ${formatRemainingCountdown(activeBanner.expires_at, nowMs)}`,
                  `وصول طارئ للقراءة فقط · ينتهي خلال ${formatRemainingCountdown(activeBanner.expires_at, nowMs)}`,
                )}
                description={L(
                  locale,
                  `All views are audited. Editing and prescribing are disabled. Justification: ${activeBanner.clinical_justification}`,
                  `جميع المشاهدات مسجلة بالتدقيق. التعديل ووصف الأدوية معطلان. المبرر: ${activeBanner.clinical_justification}`,
                )}
                action={
                  <M3Button variant="outlined" onClick={() => void endBreakGlassEarly()}>
                    {L(locale, "End Access", "إنهاء الوصول")}
                  </M3Button>
                }
              />
            )}

            {/* Critical Allergy Banner */}
            <M3SafetyBanner
              variant={activeAllergies.length > 0 ? "critical" : "success"}
              title={
                activeAllergies.length > 0
                  ? `${L(locale, "Active Allergies", "الحساسية النشطة")}: ${activeAllergies
                      .map((a) => `${a.allergen_name} (${a.severity})`)
                      .join(", ")}`
                  : L(locale, "No Active Allergies Documented", "لا توجد حساسية نشطة موثقة")
              }
              description={`${L(locale, "Record #", "رقم الملف ")} ${chart.patient.mrn} · ${L(locale, "Blood Type", "فصيلة الدم")}: ${chart.patient.blood_type ?? L(locale, "Unknown", "غير محدد")} · ${L(locale, "DOB", "تاريخ الميلاد")}: ${chart.patient.date_of_birth}`}
            />

            <div className="grid gap-4 @min-[820px]:grid-cols-2">
              <M3Card
                variant="outlined"
                title={L(locale, "Documented Allergies", "الحساسية الموثقة")}
                aside={
                  !isReadOnly ? (
                    <M3Button variant="tonal" icon="add" onClick={openAddAllergy}>
                      {L(locale, "Add Allergy", "إضافة حساسية")}
                    </M3Button>
                  ) : (
                    <M3Badge tone="warning">{L(locale, "Read-Only", "قراءة فقط")}</M3Badge>
                  )
                }
              >
                <div className="grid gap-2.5">
                  {chart.allergies.length === 0 ? (
                    <p className="text-body-sm text-on-surface-variant">
                      {L(locale, "No allergies recorded for this patient.", "لا توجد حساسية مسجلة لهذا المريض.")}
                    </p>
                  ) : (
                    chart.allergies.map((al) => (
                      <M3Row
                        key={al.id}
                        icon="warning"
                        title={al.allergen_name}
                        detail={`${al.allergen_type} · ${al.severity} · ${al.reaction}`}
                        status={<M3StatusBadge status={al.status} locale={locale} />}
                        menu={
                          !isReadOnly && al.status === "Active" ? (
                            <M3ActionMenu
                              ariaLabel={L(locale, `Actions for ${al.allergen_name}`, `إجراءات ${al.allergen_name}`)}
                              items={[
                                { id: "edit", label: L(locale, "Edit Allergy", "تعديل الحساسية"), icon: "edit", onClick: () => openEditAllergy(al) },
                                { id: "refute", label: L(locale, "Mark Refuted", "تحديد كغير مؤكدة"), icon: "delete", danger: true, onClick: () => setRefuteTarget(al) },
                              ]}
                            />
                          ) : undefined
                        }
                      />
                    ))
                  )}
                </div>
              </M3Card>

              <M3Card variant="outlined" title={L(locale, "Diagnoses & Conditions", "التشخيصات والحالات المزمنة")}>
                <div className="grid gap-2.5">
                  {recentDiagnoses.length === 0 && chart.patient.chronic_conditions.length === 0 ? (
                    <p className="text-body-sm text-on-surface-variant">
                      {L(locale, "No active diagnoses or chronic conditions recorded.", "لا توجد تشخيصات أو حالات مزمنة مسجلة.")}
                    </p>
                  ) : (
                    <>
                      {recentDiagnoses.map((d) => (
                        <M3Row
                          key={d.id}
                          icon="monitor_heart"
                          title={`${d.icd10_code} — ${d.icd10_description}`}
                          detail={d.diagnosis_type}
                          status={<M3StatusBadge status={d.clinical_status} locale={locale} />}
                        />
                      ))}
                      {chart.patient.chronic_conditions.map((cond, idx) => (
                        <M3Row
                          key={`cc-${idx}`}
                          icon="monitor_heart"
                          title={typeof cond === "string" ? cond : String((cond as Record<string, unknown>).name ?? JSON.stringify(cond))}
                          status={<M3StatusBadge status="Active" locale={locale} />}
                        />
                      ))}
                    </>
                  )}
                </div>
              </M3Card>
            </div>

            <div className="grid gap-4 @min-[820px]:grid-cols-2">
              <M3Card variant="outlined" title={L(locale, "Active Medications", "الأدوية النشطة")}>
                <div className="grid gap-2.5">
                  {chart.active_prescriptions.length === 0 ? (
                    <p className="text-body-sm text-on-surface-variant">
                      {L(locale, "No active prescriptions.", "لا توجد وصفات نشطة.")}
                    </p>
                  ) : (
                    chart.active_prescriptions.map((rx) => (
                      <M3Row
                        key={rx.id}
                        icon="medication"
                        title={
                          rx.items.length > 0
                            ? rx.items.map((i) => `${i.drug_name_snapshot} ${i.strength_snapshot}`).join(", ")
                            : rx.prescription_number
                        }
                        detail={`${rx.prescription_number}${rx.selected_pharmacy_name ? ` · ${rx.selected_pharmacy_name}` : ""}`}
                        status={<M3StatusBadge status={rx.status} locale={locale} />}
                      />
                    ))
                  )}
                </div>
              </M3Card>

              <M3Card variant="outlined" title={L(locale, "Recent Lab & Imaging Orders", "طلبات التحاليل والأشعة")}>
                <div className="grid gap-2.5">
                  {chart.recent_lab_orders.length === 0 ? (
                    <p className="text-body-sm text-on-surface-variant">
                      {L(locale, "No recent diagnostic orders.", "لا توجد طلبات تحاليل حديثة.")}
                    </p>
                  ) : (
                    chart.recent_lab_orders.map((lo) => (
                      <M3Row
                        key={lo.id}
                        icon="science"
                        title={lo.test_name}
                        detail={`${lo.order_number} · ${lo.test_code}${lo.has_abnormal_results ? ` · ${L(locale, "Abnormal result", "نتيجة غير طبيعية")}` : ""}`}
                        status={<M3StatusBadge status={lo.has_abnormal_results ? "High" : lo.status} locale={locale} />}
                      />
                    ))
                  )}
                </div>
              </M3Card>
            </div>

            <M3Card variant="outlined" title={L(locale, "Recent Visits & Quick Actions", "الزيارات الأخيرة والإجراءات")}>
              <div className="grid gap-3">
                {chart.encounters.slice(0, 5).map((enc) => (
                  <M3Row
                    key={enc.id}
                    icon="stethoscope"
                    title={`${enc.encounter_number} · ${enc.encounter_type}`}
                    detail={formatClinicalDate(enc.started_at, locale)}
                    status={<M3StatusBadge status={enc.status} locale={locale} />}
                  />
                ))}
                {!isReadOnly && (
                  <div className="flex flex-wrap gap-2 pt-1">
                    <Link href="/doctor/prescriptions">
                      <M3Button variant="filled" icon="medication">{L(locale, "Write Prescription", "كتابة وصفة")}</M3Button>
                    </Link>
                    <Link href="/doctor/care-plans">
                      <M3Button variant="tonal" icon="folder">{L(locale, "Care Plan", "خطة رعاية")}</M3Button>
                    </Link>
                    <Link href="/doctor/labs">
                      <M3Button variant="outlined" icon="science">{L(locale, "Order Lab", "طلب تحليل")}</M3Button>
                    </Link>
                  </div>
                )}
              </div>
            </M3Card>
          </>
        )}
      </div>

      {/* Add / Edit Allergy Sheet */}
      <M3BottomSheet
        open={sheetOpen}
        onClose={() => setSheetOpen(false)}
        title={editingAllergy ? L(locale, "Edit Allergy", "تعديل الحساسية") : L(locale, "Document Allergy", "توثيق حساسية جديدة")}
      >
        <div className="grid gap-3">
          <M3TextField label={L(locale, "Allergen / Medication", "المادة أو الدواء")} value={allergenName} onChange={(e) => setAllergenName(e.target.value)} />
          <div className="grid gap-3 @min-[520px]:grid-cols-2">
            <M3Select label={L(locale, "Category", "الفئة")} value={allergenType} onChange={(e) => setAllergenType(e.target.value as AllergenType)}>
              <option value="Drug">{L(locale, "Medication", "دواء")}</option>
              <option value="Food">{L(locale, "Food", "طعام")}</option>
              <option value="Environmental">{L(locale, "Environmental", "بيئي")}</option>
              <option value="Latex">{L(locale, "Latex", "لاتكس")}</option>
              <option value="Other">{L(locale, "Other", "أخرى")}</option>
            </M3Select>
            <M3Select label={L(locale, "Severity", "الشدة")} value={severity} onChange={(e) => setSeverity(e.target.value as AllergySeverity)}>
              <option value="Mild">{L(locale, "Mild", "خفيفة")}</option>
              <option value="Moderate">{L(locale, "Moderate", "متوسطة")}</option>
              <option value="Severe">{L(locale, "Severe", "شديدة")}</option>
              <option value="LifeThreatening">{L(locale, "Life-Threatening", "مهددة للحياة")}</option>
            </M3Select>
          </div>
          <M3TextField label={L(locale, "Reaction", "الأعراض")} value={reaction} onChange={(e) => setReaction(e.target.value)} />
          <M3TextField label={L(locale, "Drug Code (optional)", "رمز الدواء (اختياري)")} value={rxCode} onChange={(e) => setRxCode(e.target.value)} />
          <M3Button variant="filled" disabled={savingAllergy || !allergenName.trim() || !reaction.trim()} onClick={() => void saveAllergy()}>
            {L(locale, "Save Allergy", "حفظ الحساسية")}
          </M3Button>
        </div>
      </M3BottomSheet>

      <M3Dialog
        open={refuteTarget !== null}
        onClose={() => setRefuteTarget(null)}
        icon="warning"
        destructive
        title={L(locale, "Mark Allergy as Refuted?", "تحديث حالة الحساسية كغير مؤكدة؟")}
        confirmLabel={L(locale, "Confirm", "تأكيد")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() => void confirmRefuteAllergy()}
      >
        <p>{L(locale, `Mark "${refuteTarget?.allergen_name}" as refuted? The record remains preserved in the clinical audit trail.`, `سيتم تحديد "${refuteTarget?.allergen_name}" كغير مؤكدة مع الاحتفاظ بها في السجل الطبي.`)}</p>
      </M3Dialog>
    </M3AppShell>
  );
}
