"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import Link from "next/link";
import {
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
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { formatClinicalDate } from "@/lib/clinical-api";
import type {
  AmendmentSection,
  ClinicalNoteDto,
  EncounterDetailFullDto,
  NoteAmendmentDto,
} from "@/lib/ehr-notes-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

/**
 * SCR-032 — Doctor Visit Note Sign-Off & Signed Addenda (`/doctor/notes/[noteId]`).
 * Supports loading an encounter (when `noteId` is an encounter ID) OR an existing note's addenda,
 * saving unsigned drafts (`PATCH /clinical-notes/{id}` with `If-Match`), permanent digital sign-off
 * (`POST /clinical-notes/{id}/sign`), append-only addenda (`POST /clinical-notes/{id}/amendments`),
 * ICD-10 diagnosis capture (`POST /encounters/{id}/diagnoses`), and encounter finalization.
 */
export function DoctorNoteSignOffScreen({ noteId }: { noteId: string }) {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [encounter, setEncounter] = useState<EncounterDetailFullDto | null>(null);
  const [activeNote, setActiveNote] = useState<ClinicalNoteDto | null>(null);
  const [noteEtag, setNoteEtag] = useState<string | null>(null);
  const [amendments, setAmendments] = useState<NoteAmendmentDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const [subjective, setSubjective] = useState("");
  const [objective, setObjective] = useState("");
  const [assessment, setAssessment] = useState("");
  const [plan, setPlan] = useState("");

  const [icdCode, setIcdCode] = useState("");
  const [icdDesc, setIcdDesc] = useState("");
  const [confirmSignOpen, setConfirmSignOpen] = useState(false);
  const [confirmFinalizeOpen, setConfirmFinalizeOpen] = useState(false);

  const [amendSection, setAmendSection] = useState<AmendmentSection>("General");
  const [amendReason, setAmendReason] = useState("");
  const [amendText, setAmendText] = useState("");

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const hydrateNoteFields = (note: ClinicalNoteDto) => {
    setActiveNote(note);
    setSubjective(note.subjective ?? "");
    setObjective(note.objective ?? "");
    setAssessment(note.assessment ?? "");
    setPlan(note.plan ?? "");
    setAmendments(note.amendments ?? []);
  };

  const loadContext = useCallback(async () => {
    if (isHydrating || !accessToken) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    const ctx = headersRef.current({ breakGlassId: null });
    try {
      const encRes = await apiRequest<EncounterDetailFullDto>(`/encounters/${noteId}`, {
        ctx,
        onTokenRefreshed: applyAuthRef.current,
      });
      setEncounter(encRes.data);
      const firstNote = encRes.data.clinical_notes[0] ?? null;
      if (firstNote) hydrateNoteFields(firstNote);
    } catch {
      try {
        const amendRes = await apiRequest<{ data: NoteAmendmentDto[] }>(
          `/clinical-notes/${noteId}/amendments`,
          { ctx, onTokenRefreshed: applyAuthRef.current },
        );
        setAmendments(amendRes.data.data);
      } catch (err) {
        setError(humanizeApiError(err, locale).detail);
      }
    } finally {
      setLoading(false);
    }
  }, [accessToken, isHydrating, locale, noteId]);

  useEffect(() => {
    void loadContext();
  }, [activeClinicId, loadContext]);

  const resolvedNoteId = activeNote?.id ?? (encounter ? null : noteId);
  const isSigned = activeNote?.is_signed ?? (encounter === null && amendments.length > 0);

  const saveDraft = async () => {
    setBusy(true);
    try {
      const payload = {
        note_type: activeNote?.note_type ?? "SOAP",
        subjective: subjective.trim() || null,
        objective: objective.trim() || null,
        assessment: assessment.trim() || null,
        plan: plan.trim() || null,
        structured_fields: activeNote?.structured_fields ?? {},
      };
      if (resolvedNoteId) {
        const res = await apiRequest<ClinicalNoteDto>(`/clinical-notes/${resolvedNoteId}`, {
          method: "PATCH",
          body: payload,
          ctx: headersRef.current({ breakGlassId: null, ifMatch: noteEtag }),
          onTokenRefreshed: applyAuthRef.current,
        });
        setNoteEtag(res.etag);
        hydrateNoteFields(res.data);
        showToast(L(locale, "Visit note draft saved", "تم حفظ مسودة الملاحظة"));
      } else if (encounter) {
        const res = await apiRequest<ClinicalNoteDto>(
          `/encounters/${encounter.id}/clinical-notes`,
          {
            method: "POST",
            body: payload,
            ctx: headersRef.current({ breakGlassId: null }),
            onTokenRefreshed: applyAuthRef.current,
          },
        );
        setNoteEtag(res.etag);
        hydrateNoteFields(res.data);
        showToast(L(locale, "Visit note draft created", "تم إنشاء مسودة الملاحظة"));
      }
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const signNote = async () => {
    if (!resolvedNoteId) return;
    setBusy(true);
    try {
      const res = await apiRequest<ClinicalNoteDto>(`/clinical-notes/${resolvedNoteId}/sign`, {
        method: "POST",
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      setNoteEtag(res.etag);
      hydrateNoteFields(res.data);
      setConfirmSignOpen(false);
      showToast(L(locale, "Visit note signed and permanently locked", "تم توقيع الملاحظة وإغلاقها نهائيًا"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const appendAddendum = async () => {
    if (!resolvedNoteId || amendReason.trim().length < 5 || amendText.trim().length < 5) return;
    setBusy(true);
    try {
      const res = await apiRequest<NoteAmendmentDto>(
        `/clinical-notes/${resolvedNoteId}/amendments`,
        {
          method: "POST",
          body: {
            section_amended: amendSection,
            reason: amendReason.trim(),
            amendment_text: amendText.trim(),
          },
          ctx: headersRef.current({ breakGlassId: null }),
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      setAmendments((prev) => [...prev, res.data]);
      setAmendReason("");
      setAmendText("");
      showToast(L(locale, "Signed addendum appended", "تمت إضافة الملحق الموقّع"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally { setBusy(false); }
  };

  const addDiagnosis = async () => {
    if (!encounter || !icdCode.trim() || !icdDesc.trim()) return;
    setBusy(true);
    try {
      await apiRequest(`/encounters/${encounter.id}/diagnoses`, {
        method: "POST",
        body: {
          icd10_code: icdCode.trim().toUpperCase(),
          icd10_description: icdDesc.trim(),
          diagnosis_type: "Primary",
          clinical_status: "Active",
        },
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      setIcdCode("");
      setIcdDesc("");
      showToast(L(locale, "Diagnosis recorded on visit", "تم تسجيل التشخيص في الزيارة"));
      await loadContext();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const finalizeEncounter = async () => {
    if (!encounter) return;
    setBusy(true);
    try {
      const res = await apiRequest<EncounterDetailFullDto>(
        `/encounters/${encounter.id}/finalize`,
        {
          method: "POST",
          body: { follow_up_window_days: 7, follow_up_message_limit: 10 },
          ctx: headersRef.current({ breakGlassId: null }),
          onTokenRefreshed: applyAuthRef.current,
        },
      );
      setEncounter(res.data);
      setConfirmFinalizeOpen(false);
      showToast(L(locale, "Visit finalized and follow-up window opened", "تم اعتماد الزيارة وفتح نافذة المتابعة"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally { setBusy(false); }
  };

  return (
    <M3AppShell title={L(locale, "Visit Note Sign-Off", "توقيع ملاحظة الزيارة")} activePath="/doctor">
      <div className="grid min-w-0 max-w-full gap-4">
        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading visit note…", "جارٍ تحميل ملاحظة الزيارة…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadContext()} />
        ) : (
          <div className="grid gap-4 @min-[820px]:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
            <div className="grid gap-4">
              <M3Card
                variant="outlined"
                title={
                  encounter
                    ? `${L(locale, "Visit Note", "ملاحظة الزيارة")} · ${encounter.encounter_number}`
                    : `${L(locale, "Visit Note", "ملاحظة الزيارة")} · #${noteId.slice(0, 8)}`
                }
                aside={
                  <M3StatusBadge status={isSigned ? "Signed" : encounter?.status ?? "Draft"} locale={locale} />
                }
              >
                <div className="grid gap-3">
                  <M3TextField
                    label={L(locale, "Patient Symptoms & History", "الشكوى والتاريخ المرضي")}
                    value={subjective}
                    onChange={(e) => setSubjective(e.target.value)}
                    disabled={isSigned}
                  />
                  <M3TextField
                    label={L(locale, "Exam & Vitals", "الفحص والعلامات الحيوية")}
                    value={objective}
                    onChange={(e) => setObjective(e.target.value)}
                    disabled={isSigned}
                  />
                  <M3TextField
                    label={L(locale, "Clinical Assessment", "التقييم السريري")}
                    value={assessment}
                    onChange={(e) => setAssessment(e.target.value)}
                    disabled={isSigned}
                  />
                  <M3TextField
                    label={L(locale, "Treatment & Follow-Up Plan", "خطة العلاج والمتابعة")}
                    value={plan}
                    onChange={(e) => setPlan(e.target.value)}
                    disabled={isSigned}
                  />

                  <div className="flex flex-wrap gap-2 pt-2">
                    {!isSigned && (
                      <M3Button
                        variant="outlined"
                        disabled={busy || (Boolean(encounter) && encounter?.status !== "Open" && !resolvedNoteId)}
                        onClick={() => void saveDraft()}
                      >
                        {L(locale, "Save Draft", "حفظ المسودة")}
                      </M3Button>
                    )}
                    <M3Button
                      variant="filled"
                      icon="verified"
                      disabled={busy || isSigned || !resolvedNoteId}
                      onClick={() => setConfirmSignOpen(true)}
                    >
                      {isSigned
                        ? L(locale, "Signed & Locked", "تم التوقيع والإغلاق")
                        : L(locale, "Sign & Lock Note", "توقيع وإغلاق الملاحظة")}
                    </M3Button>
                    {encounter && encounter.status === "Open" && (
                      <M3Button
                        variant="tonal"
                        icon="check_circle"
                        disabled={busy}
                        onClick={() => setConfirmFinalizeOpen(true)}
                      >
                        {L(locale, "Finalize Visit", "إغلاق الزيارة")}
                      </M3Button>
                    )}
                    <Link href="/doctor/prescriptions">
                      <M3Button variant="outlined" icon="medication">
                        {L(locale, "Write Prescription", "كتابة وصفة")}
                      </M3Button>
                    </Link>
                  </div>
                </div>
              </M3Card>

              {encounter && (
                <M3Card variant="outlined" title={L(locale, "Visit Diagnoses (ICD-10)", "تشخيصات الزيارة")}>
                  <div className="grid gap-3">
                    {encounter.diagnoses.map((d) => (
                      <M3Row
                        key={d.id}
                        icon="monitor_heart"
                        title={`${d.icd10_code} — ${d.icd10_description}`}
                        detail={d.diagnosis_type}
                        status={<M3StatusBadge status={d.clinical_status} locale={locale} />}
                      />
                    ))}
                    <div className="grid gap-2.5 @min-[520px]:grid-cols-[140px_minmax(0,1fr)]">
                      <M3TextField
                        label={L(locale, "Code", "الرمز")}
                        value={icdCode}
                        onChange={(e) => setIcdCode(e.target.value)}
                        placeholder="E78.5"
                      />
                      <M3TextField
                        label={L(locale, "Diagnosis Description", "وصف التشخيص")}
                        value={icdDesc}
                        onChange={(e) => setIcdDesc(e.target.value)}
                        placeholder={L(locale, "Hyperlipidemia, unspecified", "ارتفاع دهون الدم")}
                      />
                    </div>
                    <div>
                      <M3Button
                        variant="tonal"
                        icon="add"
                        disabled={busy || encounter.status === "Cancelled" || !icdCode.trim() || !icdDesc.trim()}
                        onClick={() => void addDiagnosis()}
                      >
                        {L(locale, "Add Diagnosis", "إضافة تشخيص")}
                      </M3Button>
                    </div>
                  </div>
                </M3Card>
              )}

              {(isSigned || amendments.length > 0 || !encounter) && (
                <M3Card variant="outlined" title={L(locale, "Signed Addenda", "الملاحق الموقّعة")}>
                  <div className="grid gap-3">
                    {amendments.length === 0 ? (
                      <p className="text-body-sm text-on-surface-variant">
                        {L(locale, "No addenda recorded yet.", "لا توجد ملاحق مسجلة بعد.")}
                      </p>
                    ) : (
                      amendments.map((a) => (
                        <M3Row
                          key={a.id}
                          icon="edit"
                          title={`#${a.amendment_sequence} (${a.section_amended}) — ${a.amendment_text}`}
                          detail={`${a.reason} · ${formatClinicalDate(a.signed_at, locale)}`}
                        />
                      ))
                    )}
                    {resolvedNoteId && (isSigned || !encounter) && (
                      <div className="grid gap-2.5 border-t border-outline-variant pt-3">
                        <M3Select
                          label={L(locale, "Section", "القسم")}
                          value={amendSection}
                          onChange={(e) => setAmendSection(e.target.value as AmendmentSection)}
                        >
                          <option value="General">{L(locale, "General", "عام")}</option>
                          <option value="Subjective">{L(locale, "Symptoms & History", "الشكوى والتاريخ")}</option>
                          <option value="Objective">{L(locale, "Exam & Vitals", "الفحص والعلامات")}</option>
                          <option value="Assessment">{L(locale, "Assessment", "التقييم")}</option>
                          <option value="Plan">{L(locale, "Treatment Plan", "خطة العلاج")}</option>
                        </M3Select>
                        <M3TextField
                          label={L(locale, "Reason for Addendum (min. 5 chars)", "سبب الملحق")}
                          value={amendReason}
                          onChange={(e) => setAmendReason(e.target.value)}
                        />
                        <M3TextField
                          label={L(locale, "Addendum Details (min. 5 chars)", "تفاصيل الملحق")}
                          value={amendText}
                          onChange={(e) => setAmendText(e.target.value)}
                        />
                        <div>
                          <M3Button
                            variant="tonal"
                            icon="add"
                            disabled={busy || amendReason.trim().length < 5 || amendText.trim().length < 5}
                            onClick={() => void appendAddendum()}
                          >
                            {L(locale, "Append Signed Addendum", "إضافة ملحق موقّع")}
                          </M3Button>
                        </div>
                      </div>
                    )}
                  </div>
                </M3Card>
              )}
            </div>

            <div className="grid content-start gap-4">
              <M3Card variant="outlined" title={L(locale, "Compliance Record", "سجل الامتثال")}>
                <div className="grid gap-2.5">
                  <M3SafetyBanner
                    variant={isSigned ? "success" : "info"}
                    title={isSigned ? L(locale, "Digitally Signed & Locked", "موقّعة ومغلقة رقميًا") : L(locale, "Draft Mode", "وضع المسودة")}
                    description={
                      isSigned && activeNote?.signed_at
                        ? `${L(locale, "Signed on", "تم التوقيع في")} ${formatClinicalDate(activeNote.signed_at, locale)}`
                        : L(
                            locale,
                            "Once signed, visit notes are permanently locked in the clinical audit record; later updates require a dated addendum.",
                            "بعد التوقيع تُغلق ملاحظة الزيارة بشكل دائم؛ وتتطلب أي إضافة لاحقة ملحقًا مؤرخًا.",
                          )
                    }
                  />
                  {activeNote?.content_sha256 && (
                    <p className="break-all font-mono text-label-sm text-on-surface-variant">
                      SHA-256: {activeNote.content_sha256.slice(0, 24)}…
                    </p>
                  )}
                </div>
              </M3Card>
            </div>
          </div>
        )}
      </div>

      <M3Dialog
        open={confirmSignOpen}
        onClose={() => setConfirmSignOpen(false)}
        icon="verified"
        title={L(locale, "Sign & Lock Visit Note?", "توقيع وإغلاق ملاحظة الزيارة؟")}
        confirmLabel={L(locale, "Sign & Lock", "توقيع وإغلاق")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() => void signNote()}
      >
        <p>
          {L(
            locale,
            "Signed clinical notes cannot be modified directly. Any later updates will be recorded as a dated addendum.",
            "لا يمكن تعديل الملاحظات الطبية بعد توقيعها. تُسجّل أي تحديثات لاحقة كملحق مؤرخ.",
          )}
        </p>
      </M3Dialog>

      <M3Dialog
        open={confirmFinalizeOpen}
        onClose={() => setConfirmFinalizeOpen(false)}
        icon="check_circle"
        title={L(locale, "Finalize Visit?", "إغلاق واعتماد الزيارة؟")}
        confirmLabel={L(locale, "Finalize Visit", "إغلاق الزيارة")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() => void finalizeEncounter()}
      >
        <p>
          {L(
            locale,
            "Finalizing marks the appointment Completed and opens a 7-day post-visit follow-up window (up to 10 messages).",
            "يؤدي الإغلاق إلى تحويل الموعد لمكتمل وفتح نافذة متابعة لمدة ٧ أيام (حتى ١٠ رسائل).",
          )}
        </p>
      </M3Dialog>
    </M3AppShell>
  );
}
