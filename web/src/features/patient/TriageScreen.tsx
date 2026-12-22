"use client";
/** SCR-015 Pre-Visit Triage & Device Check (Figma 67:2837 / 66:2870). */
import { useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import {
  M3Button, M3Card, M3Chip, M3Icon, M3SafetyBanner, M3TextField,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { errorMessage } from "@/features/auth/auth-api";
import type { AppointmentDto } from "@/features/scheduling/types";
import { formatLocalDateTime } from "@/features/scheduling/types";
import {
  EMPTY_VITALS_DRAFT, evaluateVitalsRedFlags, vitalsDraftToPayload,
  type TriageIntakeDto, type TriageQuestionnaireDto, type TriageSeverity,
  type VitalsDraft,
} from "@/features/ehr-clinical/types";
import { VitalsFields } from "@/features/ehr-clinical/VitalsFields";
import { AttachmentUploader } from "@/features/ehr-clinical/AttachmentUploader";
import { L, LoadingOrError, pickStr, useLoad } from "./patient-shared";

export const SEVERITIES: TriageSeverity[] = ["Mild", "Moderate", "Severe", "Critical"];
export function TriageScreen({ appointmentId }: { appointmentId: string }) {
  const auth = useAuth(); const { locale } = useI18n(); const router = useRouter();
  const { data, error, loading, reload } = useLoad(async () => {
    const { data: appt } = await apiRequest<AppointmentDto>(
      `/appointments/${appointmentId}`, { ctx: auth.headersCtx() });
    const dept = appt.department_id;
    const [q, existing] = await Promise.all([
      apiRequest<{ data: TriageQuestionnaireDto[] }>(
        `/triage/questionnaires${dept ? `?department_id=${dept}` : ""}`,
        { ctx: auth.headersCtx() }).catch(() => ({ data: { data: [] } })),
      apiRequest<TriageIntakeDto>(`/appointments/${appointmentId}/triage`,
        { ctx: auth.headersCtx() }).catch(() => ({ data: null as TriageIntakeDto | null })),
    ]);
    return { appt, questionnaires: q.data.data ?? [], existing: existing.data };
  }, [appointmentId]);
  const [complaint, setComplaint] = useState("");
  const [severity, setSeverity] = useState<TriageSeverity>("Moderate");
  const [answers, setAnswers] = useState<Record<string, string>>({});
  const [vitals, setVitals] = useState<VitalsDraft>(EMPTY_VITALS_DRAFT);
  const [devices, setDevices] = useState<{ camera: boolean; mic: boolean } | null>(null);
  const [busy, setBusy] = useState(false); const [submitError, setSubmitError] = useState<string | null>(null);
  const [done, setDone] = useState(false);
  useEffect(() => {
    if (data?.existing?.chief_complaint) setComplaint(data.existing.chief_complaint);
    if (data?.existing?.symptom_severity)
      setSeverity(data.existing.symptom_severity as TriageSeverity);
  }, [data]);
  async function checkDevices() {
    try {
      const list = await navigator.mediaDevices.enumerateDevices();
      setDevices({ camera: list.some((d) => d.kind === "videoinput"),
        mic: list.some((d) => d.kind === "audioinput") });
    } catch { setDevices({ camera: false, mic: false }); }
  }
  useEffect(() => { void checkDevices(); }, []);
  const devicePassed = !!devices?.camera && !!devices?.mic;
  const flags = evaluateVitalsRedFlags(vitals, severity);
  async function submit() {
    setBusy(true); setSubmitError(null);
    try {
      await apiRequest(`/appointments/${appointmentId}/triage`, {
        method: "POST", ctx: auth.headersCtx(),
        body: { chief_complaint: complaint, symptom_severity: severity,
          questionnaire_responses: answers, ...vitalsDraftToPayload(vitals),
          device_check_passed: devicePassed,
          device_check_details: devices ?? {} },
      });
      setDone(true);
    } catch (e) { setSubmitError(errorMessage(e, locale)); }
    finally { setBusy(false); }
  }
  const questions = data?.questionnaires.flatMap((q) => q.questions_schema ?? []) ?? [];
  return (
    <div className="grid gap-4 @min-[900px]:grid-cols-[1fr_360px]">
      <div className="flex flex-col gap-4">
        <LoadingOrError loading={loading && !data} error={error} onRetry={() => void reload()} />
        <M3Card variant="elevated" className="flex flex-col gap-4 p-5">
          <h1 className="text-title-lg text-on-surface">
            {L(locale, "Pre-Visit Triage", "فرز ما قبل الزيارة")}</h1>
          <div className="flex flex-wrap gap-2">
            <M3Chip variant={devices?.camera ? "success" : "warning"} icon="videocam">
              {L(locale, "Camera", "الكاميرا")}: {devices?.camera
                ? L(locale, "Ready", "جاهزة") : L(locale, "Not detected", "غير مكتشفة")}</M3Chip>
            <M3Chip variant={devices?.mic ? "success" : "warning"} icon="mic">
              {L(locale, "Microphone", "الميكروفون")}: {devices?.mic
                ? L(locale, "Ready", "جاهز") : L(locale, "Not detected", "غير مكتشف")}</M3Chip>
            <M3Button variant="text" onClick={() => void checkDevices()}>
              {L(locale, "Re-check devices", "إعادة فحص الأجهزة")}</M3Button>
          </div>
          {!devicePassed && devices && (
            <M3SafetyBanner variant="warning"
              title={L(locale, "Device check incomplete", "فحص الأجهزة غير مكتمل")}
              description={L(locale,
                "You can still submit triage; audio-only visits remain available.",
                "يمكنك إرسال الفرز؛ الزيارات الصوتية متاحة.")} />)}
          <M3TextField label={L(locale, "Chief complaint", "الشكوى الرئيسية")}
            value={complaint} onChange={(e) => setComplaint(e.target.value)}
            placeholder={L(locale, "e.g. Fever and cough for 2 days", "مثال: حمى وسعال منذ يومين")} />
          <div>
            <p className="mb-2 text-label-lg text-on-surface">
              {L(locale, "Symptom severity", "شدة الأعراض")}</p>
            <div className="flex flex-wrap gap-2">
              {SEVERITIES.map((s) => (
                <M3Chip key={s} variant="filter" selected={severity === s}
                  onClick={() => setSeverity(s)}>
                  {L(locale, s, { Mild: "خفيفة", Moderate: "متوسطة",
                    Severe: "شديدة", Critical: "حرجة" }[s])}</M3Chip>
              ))}
            </div>
          </div>
          {questions.map((q) => (
            <M3TextField key={q.id}
              label={(locale === "ar" ? q.label_ar : undefined) ?? q.label ?? q.id}
              value={answers[q.id] ?? ""}
              onChange={(e) => setAnswers((a) => ({ ...a, [q.id]: e.target.value }))} />
          ))}
          <div>
            <h2 className="mb-3 text-title-md text-on-surface">
              {L(locale, "Self-reported vitals (optional)", "العلامات الحيوية (اختياري)")}</h2>
            <VitalsFields value={vitals} severity={severity} onChange={setVitals} />
          </div>
          <AttachmentUploader
            appointmentId={appointmentId}
            patientId={data?.appt?.patient_id}
            clinicId={data?.appt?.clinic_id}
          />
          {flags.length > 0 && (
            <M3SafetyBanner variant="critical"
              title={L(locale, "Red-flag symptoms detected", "تم اكتشاف علامات تحذيرية")}
              description={L(locale,
                "If this is an emergency, call 997 now. Your care team will review these values first.",
                "إذا كانت حالة طارئة اتصل بـ ٩٩٧ الآن. سيراجع فريقك هذه القيم أولًا.")} />)}
          {submitError && <p role="alert" className="text-body-md text-error">{submitError}</p>}
          {done ? (
            <M3Button icon="meeting_room" onClick={() => router.push("/patient/appointments")}>
              {L(locale, "Enter Waiting Room", "دخول غرفة الانتظار")}</M3Button>
          ) : (
            <M3Button loading={busy} disabled={!complaint.trim()}
              onClick={() => void submit()}>
              {L(locale, "Submit Triage", "إرسال الفرز")}</M3Button>
          )}
        </M3Card>
      </div>
      <M3Card variant="filled" className="h-fit p-5">
        <h2 className="text-title-md text-on-surface">
          {L(locale, "Appointment", "الموعد")}</h2>
        {data?.appt ? (
          <dl className="mt-3 flex flex-col gap-2 text-body-md">
            <div className="flex justify-between gap-3">
              <dt className="text-on-surface-variant">{L(locale, "Doctor", "الطبيب")}</dt>
              <dd>{pickStr(data.appt, ["doctor_name", "doctor_full_name"]) ?? "—"}</dd></div>
            <div className="flex justify-between gap-3">
              <dt className="text-on-surface-variant">{L(locale, "When", "الموعد")}</dt>
              <dd>{formatLocalDateTime(data.appt.scheduled_start_at)}</dd></div>
            <div className="flex justify-between gap-3">
              <dt className="text-on-surface-variant">{L(locale, "Type", "النوع")}</dt>
              <dd>{String(data.appt.visit_type ?? "—")}</dd></div>
          </dl>
        ) : <p className="mt-2 flex items-center gap-2 text-body-md text-on-surface-variant">
          <M3Icon name="calendar" size={18} />{L(locale, "Loading appointment…", "جارٍ تحميل الموعد…")}</p>}
        <p className="mt-4 text-body-sm text-on-surface-variant">
          {L(locale, "Allergies confirmed with your care team before the visit.",
            "يتم تأكيد الحساسية مع فريق الرعاية قبل الزيارة.")}</p>
      </M3Card>
    </div>
  );
}
export default TriageScreen;
