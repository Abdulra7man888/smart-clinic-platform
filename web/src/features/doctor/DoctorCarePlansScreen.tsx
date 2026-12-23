"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  M3ActionMenu,
  M3Button,
  M3Card,
  M3Row,
  M3Select,
  M3StateView,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import type { PatientLongitudinalChartDto } from "@/lib/clinical-api";
import type {
  CarePlanDto,
  EncounterDetailFullDto,
  ReferralDto,
} from "@/lib/ehr-notes-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import type { PatientSummaryDto } from "@/features/identity-tenancy/types";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

interface GoalItem {
  id: string;
  title: string;
  cadence: string;
}

/**
 * SCR-036 — Doctor Care Plans & Specialist Referrals (`/doctor/care-plans`).
 * Wired live to `GET /doctors/me/patients`, `GET /patients/{id}/chart`,
 * `POST/PATCH /encounters/{id}/care-plan`, and `POST /encounters/{id}/referrals`.
 */
export function DoctorCarePlansScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [patients, setPatients] = useState<PatientSummaryDto[]>([]);
  const [selectedPatientId, setSelectedPatientId] = useState("");
  const [encounters, setEncounters] = useState<EncounterDetailFullDto[]>([]);
  const [selectedEncounterId, setSelectedEncounterId] = useState("");
  const [activePlan, setActivePlan] = useState<CarePlanDto | null>(null);
  const [referrals, setReferrals] = useState<ReferralDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [planTitle, setPlanTitle] = useState("");
  const [lifestyleNotes, setLifestyleNotes] = useState("");
  const [goals, setGoals] = useState<GoalItem[]>([]);
  const [newGoal, setNewGoal] = useState("");
  const [newCadence, setNewCadence] = useState("");
  const [editingGoalId, setEditingGoalId] = useState<string | null>(null);

  const [refFacility, setRefFacility] = useState("");
  const [refSpecialist, setRefSpecialist] = useState("");
  const [refUrgency, setRefUrgency] = useState<"Routine" | "Urgent" | "Emergency">("Routine");
  const [refSummary, setRefSummary] = useState("");
  const [refReason, setRefReason] = useState("");

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const syncFromEncounter = useCallback((enc: EncounterDetailFullDto | null) => {
    if (!enc) {
      setActivePlan(null);
      setPlanTitle("");
      setLifestyleNotes("");
      setGoals([]);
      setReferrals([]);
      return;
    }
    setReferrals(enc.referrals ?? []);
    const plan = enc.care_plan ?? null;
    setActivePlan(plan);
    setPlanTitle(plan?.title ?? "");
    setLifestyleNotes(plan?.lifestyle_instructions ?? "");
    setGoals(
      (plan?.goals ?? []).map((g, idx) => ({
        id: `g-${idx}`,
        title: String(g.title ?? g.goal ?? ""),
        cadence: String(g.cadence ?? g.target ?? "Ongoing"),
      })),
    );
  }, []);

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

  const loadPatientEncounters = useCallback(
    async (pid: string) => {
      if (!pid || !accessToken) return;
      try {
        const res = await apiRequest<PatientLongitudinalChartDto>(`/patients/${pid}/chart`, {
          ctx: headersRef.current({ breakGlassId: null }),
          onTokenRefreshed: applyAuthRef.current,
        });
        const list = (res.data.encounters ?? []) as EncounterDetailFullDto[];
        setEncounters(list);
        const first = list[0] ?? null;
        setSelectedEncounterId(first?.id ?? "");
        syncFromEncounter(first);
      } catch (err) {
        showToast(humanizeApiError(err, locale).detail);
      }
    },
    [accessToken, locale, showToast, syncFromEncounter],
  );

  useEffect(() => {
    if (selectedPatientId) void loadPatientEncounters(selectedPatientId);
  }, [loadPatientEncounters, selectedPatientId]);

  const persistCarePlan = async (nextGoals: GoalItem[]) => {
    if (!selectedEncounterId) return;
    setBusy(true);
    try {
      const payload = {
        title: planTitle.trim() || L(locale, "Ongoing Care Plan", "خطة الرعاية المستمرة"),
        goals: nextGoals.map((g) => ({ title: g.title, cadence: g.cadence })),
        lifestyle_instructions: lifestyleNotes.trim() || null,
        status: activePlan?.status ?? ("Active" as const),
      };
      const method = activePlan ? "PATCH" : "POST";
      const res = await apiRequest<CarePlanDto>(`/encounters/${selectedEncounterId}/care-plan`, {
        method,
        body: payload,
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      setActivePlan(res.data);
      setGoals(nextGoals);
      showToast(L(locale, "Care plan saved to patient record", "تم حفظ خطة الرعاية في ملف المريض"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const handleSaveGoal = async () => {
    if (!newGoal.trim()) return;
    const nextGoals = editingGoalId
      ? goals.map((g) =>
          g.id === editingGoalId
            ? { ...g, title: newGoal.trim(), cadence: newCadence.trim() || g.cadence }
            : g,
        )
      : [...goals, { id: `g-${Date.now()}`, title: newGoal.trim(), cadence: newCadence.trim() || "Daily" }];
    setEditingGoalId(null);
    setNewGoal("");
    setNewCadence("");
    await persistCarePlan(nextGoals);
  };

  const handleCreateReferral = async () => {
    if (!selectedEncounterId || !refFacility.trim() || !refSummary.trim() || !refReason.trim()) return;
    setBusy(true);
    try {
      const res = await apiRequest<ReferralDto>(`/encounters/${selectedEncounterId}/referrals`, {
        method: "POST",
        body: {
          referral_type: "External",
          external_facility_name: refFacility.trim(),
          external_specialist_name: refSpecialist.trim() || null,
          urgency: refUrgency,
          clinical_summary: refSummary.trim(),
          reason_for_referral: refReason.trim(),
        },
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      setReferrals((prev) => [res.data, ...prev]);
      setRefFacility("");
      setRefSpecialist("");
      setRefSummary("");
      setRefReason("");
      showToast(L(locale, "Specialist referral issued", "تم إصدار الإحالة التخصصية"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  return (
    <M3AppShell title={L(locale, "Care Plan & Referrals", "خطط الرعاية والإحالات")} activePath="/doctor/patients">
      <div className="grid min-w-0 max-w-full gap-4">
        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading care plans…", "جارٍ تحميل خطط الرعاية…")} />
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
                onChange={(e) => {
                  setSelectedEncounterId(e.target.value);
                  syncFromEncounter(encounters.find((x) => x.id === e.target.value) ?? null);
                }}
              >
                {encounters.length === 0 ? (
                  <option value="">{L(locale, "No visits yet", "لا توجد زيارات بعد")}</option>
                ) : (
                  encounters.map((enc) => (
                    <option key={enc.id} value={enc.id}>
                      {enc.encounter_number} · {enc.encounter_type} ({enc.status})
                    </option>
                  ))
                )}
              </M3Select>
            </div>

            <div className="grid gap-4 @min-[820px]:grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)]">
              <M3Card variant="outlined" title={L(locale, "Patient Care Plan Goals", "أهداف خطة الرعاية")}>
                <div className="grid gap-3">
                  <M3TextField
                    label={L(locale, "Care Plan Title", "عنوان خطة الرعاية")}
                    value={planTitle}
                    onChange={(e) => setPlanTitle(e.target.value)}
                    placeholder={L(locale, "e.g. Heart Health Care Plan", "مثال: خطة رعاية صحة القلب")}
                  />
                  <M3TextField
                    label={L(locale, "Lifestyle & Home Guidance", "إرشادات نمط الحياة")}
                    value={lifestyleNotes}
                    onChange={(e) => setLifestyleNotes(e.target.value)}
                  />
                  {goals.map((g) => (
                    <M3Row
                      key={g.id}
                      icon="check_circle"
                      title={g.title}
                      detail={g.cadence}
                      menu={
                        <M3ActionMenu
                          ariaLabel={L(locale, "Actions for goal", "إجراءات الهدف")}
                          items={[
                            {
                              id: "edit",
                              label: L(locale, "Edit Goal", "تعديل الهدف"),
                              icon: "edit",
                              onClick: () => {
                                setEditingGoalId(g.id);
                                setNewGoal(g.title);
                                setNewCadence(g.cadence);
                              },
                            },
                            {
                              id: "remove",
                              label: L(locale, "Remove Goal", "حذف الهدف"),
                              icon: "delete",
                              danger: true,
                              onClick: () => void persistCarePlan(goals.filter((x) => x.id !== g.id)),
                            },
                          ]}
                        />
                      }
                    />
                  ))}
                  <div className="grid gap-2.5 border-t border-outline-variant pt-3">
                    <M3TextField
                      label={editingGoalId ? L(locale, "Edit Goal", "تعديل الهدف") : L(locale, "Add New Goal", "إضافة هدف جديد")}
                      value={newGoal}
                      onChange={(e) => setNewGoal(e.target.value)}
                      placeholder={L(locale, "e.g. 30-minute walk 5 days/week", "مثال: المشي ٣٠ دقيقة ٥ أيام أسبوعيًا")}
                    />
                    <M3TextField
                      label={L(locale, "Schedule / Target", "التكرار أو الهدف")}
                      value={newCadence}
                      onChange={(e) => setNewCadence(e.target.value)}
                      placeholder={L(locale, "e.g. Daily · 12 weeks", "مثال: يوميًا · ١٢ أسبوعًا")}
                    />
                    <div className="flex flex-wrap gap-2">
                      <M3Button
                        variant="filled"
                        icon="add"
                        disabled={busy || !selectedEncounterId || !newGoal.trim()}
                        onClick={() => void handleSaveGoal()}
                      >
                        {editingGoalId ? L(locale, "Update Goal", "تحديث الهدف") : L(locale, "Add Goal & Save", "إضافة وحفظ")}
                      </M3Button>
                      <M3Button
                        variant="outlined"
                        disabled={busy || !selectedEncounterId || !planTitle.trim()}
                        onClick={() => void persistCarePlan(goals)}
                      >
                        {L(locale, "Save Plan Details", "حفظ تفاصيل الخطة")}
                      </M3Button>
                      {editingGoalId && (
                        <M3Button
                          variant="outlined"
                          onClick={() => {
                            setEditingGoalId(null);
                            setNewGoal("");
                            setNewCadence("");
                          }}
                        >
                          {L(locale, "Cancel", "إلغاء")}
                        </M3Button>
                      )}
                    </div>
                  </div>
                </div>
              </M3Card>

              <M3Card variant="outlined" title={L(locale, "Specialist Referrals", "الإحالات التخصصية")}>
                <div className="grid gap-3">
                  {referrals.length === 0 ? (
                    <p className="text-body-sm text-on-surface-variant">
                      {L(locale, "No referrals issued for this visit yet.", "لم تُصدر إحالات لهذه الزيارة بعد.")}
                    </p>
                  ) : (
                    referrals.map((r) => (
                      <M3Row
                        key={r.id}
                        icon="stethoscope"
                        title={r.external_facility_name ?? L(locale, "Internal Department Referral", "إحالة لقسم داخلي")}
                        detail={`${r.urgency} · ${r.reason_for_referral}`}
                        status={<M3StatusBadge status={r.status} locale={locale} />}
                      />
                    ))
                  )}
                  <div className="grid gap-2.5 border-t border-outline-variant pt-3">
                    <M3TextField
                      label={L(locale, "Facility / Specialty Center", "المركز الطبي أو المستشفى")}
                      value={refFacility}
                      onChange={(e) => setRefFacility(e.target.value)}
                    />
                    <M3TextField
                      label={L(locale, "Specialist Name (optional)", "اسم الأخصائي (اختياري)")}
                      value={refSpecialist}
                      onChange={(e) => setRefSpecialist(e.target.value)}
                    />
                    <M3Select
                      label={L(locale, "Urgency", "درجة الاستعجال")}
                      value={refUrgency}
                      onChange={(e) => setRefUrgency(e.target.value as "Routine" | "Urgent" | "Emergency")}
                    >
                      <option value="Routine">{L(locale, "Routine", "اعتيادية")}</option>
                      <option value="Urgent">{L(locale, "Urgent", "عاجلة")}</option>
                      <option value="Emergency">{L(locale, "Emergency", "طارئة")}</option>
                    </M3Select>
                    <M3TextField
                      label={L(locale, "Reason for Referral", "سبب الإحالة")}
                      value={refReason}
                      onChange={(e) => setRefReason(e.target.value)}
                    />
                    <M3TextField
                      label={L(locale, "Clinical Summary (min. 5 chars)", "الملخص السريري")}
                      value={refSummary}
                      onChange={(e) => setRefSummary(e.target.value)}
                    />
                    <M3Button
                      variant="tonal"
                      icon="add"
                      disabled={busy || !selectedEncounterId || !refFacility.trim() || refSummary.trim().length < 5 || refReason.trim().length < 3}
                      onClick={() => void handleCreateReferral()}
                    >
                      {L(locale, "Issue Referral", "إصدار إحالة")}
                    </M3Button>
                  </div>
                </div>
              </M3Card>
            </div>
          </>
        )}
      </div>
    </M3AppShell>
  );
}
