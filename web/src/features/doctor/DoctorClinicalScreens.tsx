"use client";

import React, { useCallback, useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  M3ActionMenu,
  M3Badge,
  M3Button,
  M3Card,
  M3Dialog,
  M3Row,
  M3SafetyBanner,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import { useClinicRealtime } from "@/lib/ws-client";
import {
  formatPatientDisplayName,
  formatWaitingDuration,
  waitingRoomStatusLabel,
  type AdmissionResponseDto,
  type WaitingRoomQueueItemDto,
} from "@/features/consultations/types";

export { DoctorLabsScreen, DoctorPrescriptionsScreen } from "./DoctorOrdersScreens";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

export function DoctorWaitingRoomScreen() {
  const { locale } = useI18n();
  const { accessToken, user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } =
    useAuth();
  const { showToast } = useToast();
  const router = useRouter();

  const [items, setItems] = useState<WaitingRoomQueueItemDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [noShowTarget, setNoShowTarget] = useState<WaitingRoomQueueItemDto | null>(null);

  const loadQueue = useCallback(async () => {
    if (!user || !activeClinicId) return;
    setLoading(true);
    setError(null);
    try {
      const res = await apiRequest<{ data: WaitingRoomQueueItemDto[] }>(
        "/waiting-room?view=doctor_queue",
        { ctx: headersCtx(), onTokenRefreshed: applyAuthResponse },
      );
      setItems(res.data.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [activeClinicId, applyAuthResponse, headersCtx, locale, user]);

  useEffect(() => {
    if (!isHydrating && user && activeClinicId) void loadQueue();
  }, [activeClinicId, isHydrating, loadQueue, user]);

  const channels = useMemo(
    () => (user?.doctor_id ? [`doctor.${user.doctor_id}.queue`] : []),
    [user?.doctor_id],
  );

  const { status: wsStatus } = useClinicRealtime({
    accessToken,
    channels,
    enabled: Boolean(user?.doctor_id && activeClinicId),
    onEvent: () => {
      void loadQueue();
    },
  });

  const handleAdmit = async (item: WaitingRoomQueueItemDto) => {
    setBusyId(item.appointment.id);
    try {
      const res = await apiRequest<AdmissionResponseDto>(
        `/appointments/${item.appointment.id}/admit`,
        {
          method: "POST",
          ctx: headersCtx(),
          onTokenRefreshed: applyAuthResponse,
        },
      );
      const name = formatPatientDisplayName(item.patient, locale);
      showToast(L(locale, `Admitted ${name}`, `تم إدخال ${name}`));
      if (res.data.video_session) {
        router.push(`/doctor/video/${res.data.video_session.id}`);
      } else {
        router.push(`/doctor/patients/${item.patient.id}/chart`);
      }
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusyId(null);
    }
  };

  const confirmNoShow = async () => {
    if (!noShowTarget) return;
    const target = noShowTarget;
    setBusyId(target.appointment.id);
    try {
      await apiRequest(`/appointments/${target.appointment.id}/no-show`, {
        method: "POST",
        body: { notes: "Marked no-show from doctor waiting room" },
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      const name = formatPatientDisplayName(target.patient, locale);
      setNoShowTarget(null);
      showToast(L(locale, `Marked ${name} as No-Show`, `تم تسجيل عدم حضور ${name}`));
      await loadQueue();
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusyId(null);
    }
  };

  const urgentItems = items.filter((it) => it.triage?.urgent_flag);

  return (
    <M3AppShell title={L(locale, "Virtual Waiting Room", "غرفة الانتظار")} activePath="/doctor/waiting-room">
      <div className="grid gap-4 @min-[820px]:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
        <M3Card
          variant="outlined"
          title={L(locale, "Patients Ready to Admit", "المرضى الجاهزون للدخول")}
          aside={
            <div className="flex flex-wrap items-center gap-2">
              <M3Badge tone={wsStatus === "connected" ? "success" : "neutral"}>
                {wsStatus === "connected" ? L(locale, "Live", "مباشر") : L(locale, "Syncing", "مزامنة")}
              </M3Badge>
              <M3Badge tone="success">
                {items.length} {L(locale, "waiting", "بالانتظار")}
              </M3Badge>
            </div>
          }
        >
          <div className="grid gap-3">
            {error && (
              <M3SafetyBanner
                variant="critical"
                title={L(locale, "Could not load waiting room", "تعذر تحميل غرفة الانتظار")}
                description={error}
              />
            )}
            {loading && items.length === 0 ? (
              <p className="text-body-sm text-on-surface-variant">
                {L(locale, "Loading checked-in patients…", "جارٍ تحميل المرضى المسجلين…")}
              </p>
            ) : items.length === 0 ? (
              <p className="text-body-sm text-on-surface-variant">
                {L(
                  locale,
                  "No patients are currently waiting in your queue. New check-ins appear automatically.",
                  "لا يوجد مرضى في قائمة الانتظار حاليًا. ستظهر حالات تسجيل الدخول تلقائيًا.",
                )}
              </p>
            ) : (
              items.map((item) => {
                const name = formatPatientDisplayName(item.patient, locale);
                const wait = formatWaitingDuration(item.entry.joined_at, locale);
                const vitalsBrief =
                  item.triage?.bp_systolic != null && item.triage?.bp_diastolic != null
                    ? `BP ${item.triage.bp_systolic}/${item.triage.bp_diastolic}${item.triage.heart_rate_bpm ? ` · HR ${item.triage.heart_rate_bpm}` : ""}`
                    : item.triage?.chief_complaint ?? item.appointment.visit_type;
                const isBusy = busyId === item.appointment.id;

                return (
                  <M3Row
                    key={item.entry.id}
                    icon={item.appointment.visit_type === "InPerson" ? "stethoscope" : "videocam"}
                    title={`${name}${item.triage?.urgent_flag ? " · URGENT" : ""}`}
                    detail={`${item.appointment.appointment_number} · ${vitalsBrief} · ${L(locale, `Waiting ${wait}`, `انتظار ${wait}`)}`}
                    status={
                      <M3StatusBadge
                        status={waitingRoomStatusLabel(item.entry.status, locale)}
                        locale={locale}
                      />
                    }
                    menu={
                      <M3ActionMenu
                        ariaLabel={L(locale, `Actions for ${name}`, `إجراءات ${name}`)}
                        items={[
                          {
                            id: "chart",
                            label: L(locale, "Open Patient Chart", "فتح ملف المريض"),
                            icon: "folder",
                            onClick: () => router.push(`/doctor/patients/${item.patient.id}/chart`),
                          },
                          {
                            id: "noshow",
                            label: L(locale, "Mark No-Show", "تسجيل عدم الحضور"),
                            icon: "warning",
                            danger: true,
                            onClick: () => setNoShowTarget(item),
                          },
                        ]}
                      />
                    }
                    actions={
                      <M3Button
                        variant="filled"
                        icon={item.appointment.visit_type === "InPerson" ? "stethoscope" : "videocam"}
                        disabled={isBusy}
                        onClick={() => void handleAdmit(item)}
                      >
                        {isBusy
                          ? L(locale, "Admitting…", "جارٍ الإدخال…")
                          : L(locale, "Admit", "إدخال")}
                      </M3Button>
                    }
                  />
                );
              })
            )}
          </div>
        </M3Card>

        <M3Card variant="outlined" title={L(locale, "Pre-Call Safety", "سلامة الاستشارة")}>
          <div className="grid gap-3">
            {urgentItems.length > 0 ? (
              urgentItems.slice(0, 2).map((u) => (
                <M3SafetyBanner
                  key={u.entry.id}
                  variant="critical"
                  title={`${L(locale, "Urgent Triage", "فرز عاجل")}: ${formatPatientDisplayName(u.patient, locale)}`}
                  description={
                    u.triage?.urgent_notes ??
                    u.triage?.chief_complaint ??
                    L(locale, "Flagged during pre-visit triage review.", "تم التمييز كحالة عاجلة أثناء الفرز.")
                  }
                />
              ))
            ) : (
              <M3SafetyBanner
                variant="info"
                title={L(locale, "Queue Priority Active", "ترتيب الأولوية السريرية نشط")}
                description={L(
                  locale,
                  "Urgent triage flags and Nurse-verified patients automatically surface to the top of your queue.",
                  "تظهر الحالات العاجلة والمرضى الجاهزون من التمريض تلقائيًا في أعلى القائمة.",
                )}
              />
            )}
            <Link href="/doctor/prescriptions">
              <M3Button variant="tonal" fullWidth icon="medication">
                {L(locale, "Write Prescription", "كتابة وصفة طبية")}
              </M3Button>
            </Link>
          </div>
        </M3Card>
      </div>

      <M3Dialog
        open={noShowTarget !== null}
        onClose={() => setNoShowTarget(null)}
        icon="warning"
        destructive
        title={L(locale, "Mark Patient as No-Show?", "تسجيل عدم حضور المريض؟")}
        confirmLabel={L(locale, "Mark No-Show", "تأكيد عدم الحضور")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() => void confirmNoShow()}
      >
        <p>
          {L(
            locale,
            `Mark ${noShowTarget ? formatPatientDisplayName(noShowTarget.patient, locale) : ""} as No-Show for today's consultation?`,
            `هل تريد تسجيل عدم حضور ${noShowTarget ? formatPatientDisplayName(noShowTarget.patient, locale) : ""} لموعد اليوم؟`,
          )}
        </p>
      </M3Dialog>
    </M3AppShell>
  );
}

export function DoctorLiveVideoScreen({ sessionId }: { sessionId: string }) {
  const { locale } = useI18n();
  const router = useRouter();
  const [muted, setMuted] = useState(false);
  const [camera, setCamera] = useState(true);
  const [recording, setRecording] = useState(false);
  const [assessment, setAssessment] = useState("Essential hypertension, well controlled on current regimen.");

  return (
    <M3AppShell title={L(locale, "Live Consultation", "الاستشارة المباشرة")} activePath="/doctor/waiting-room">
      <div className="grid gap-4 @min-[920px]:grid-cols-[minmax(0,1.7fr)_minmax(0,1fr)]">
        <section className="grid gap-4 rounded-m3-lg bg-inverse-surface p-6 text-inverse-on-surface">
          <div className="flex items-center justify-between gap-2">
            <M3Badge tone={recording ? "error" : "primary"}>
              {recording ? L(locale, "Recording Consent Active", "التسجيل مفعّل") : L(locale, "Encrypted HD Stage", "بث مشفّر HD")}
            </M3Badge>
            <span className="text-label-md opacity-80">Session #{sessionId}</span>
          </div>
          <div className="grid min-h-64 place-items-center gap-3 py-6 text-center">
            <span className="grid size-20 place-items-center rounded-m3-full bg-primary-container text-title-lg text-on-primary-container">
              SA
            </span>
            <h2 className="text-title-lg">Sara Al-Mansour</h2>
            <p className="text-body-sm opacity-80">Blood Pressure 120/78 · HR 72 · SpO2 99%</p>
          </div>
          <div className="flex flex-wrap justify-center gap-2">
            <M3Button variant="tonal" icon={muted ? "mic_off" : "mic"} onClick={() => setMuted((v) => !v)}>
              {muted ? L(locale, "Unmute", "إلغاء الكتم") : L(locale, "Mute", "كتم")}
            </M3Button>
            <M3Button variant="tonal" icon={camera ? "videocam" : "videocam_off"} onClick={() => setCamera((v) => !v)}>
              {camera ? L(locale, "Camera", "الكاميرا") : L(locale, "Camera Off", "متوقفة")}
            </M3Button>
            <M3Button variant="tonal" icon="record" onClick={() => setRecording((v) => !v)}>
              {recording ? L(locale, "Stop Recording", "إيقاف التسجيل") : L(locale, "Record", "تسجيل")}
            </M3Button>
            <M3Button variant="destructive" icon="call_end" onClick={() => router.push(`/doctor/notes/${sessionId}`)}>
              {L(locale, "End & Sign Note", "إنهاء وتوقيع")}
            </M3Button>
          </div>
        </section>

        <div className="grid content-start gap-4">
          <M3SafetyBanner
            variant="critical"
            title={L(locale, "Allergy: Penicillin", "حساسية: البنسلين")}
            description={L(locale, "Severe · Active", "شديدة · نشطة")}
          />
          <M3Card variant="outlined" title={L(locale, "Live Visit Notes", "ملاحظات الزيارة المباشرة")}>
            <div className="grid gap-3">
              <M3TextField
                label={L(locale, "Clinical Assessment", "التقييم السريري")}
                value={assessment}
                onChange={(e) => setAssessment(e.target.value)}
              />
              <div className="flex flex-wrap gap-2">
                <Link href={`/doctor/notes/${sessionId}`}>
                  <M3Button variant="filled">{L(locale, "Open Full Note", "فتح الملاحظة الكاملة")}</M3Button>
                </Link>
                <Link href="/doctor/prescriptions">
                  <M3Button variant="tonal" icon="medication">{L(locale, "Write Prescription", "كتابة وصفة")}</M3Button>
                </Link>
              </div>
            </div>
          </M3Card>
        </div>
      </div>
    </M3AppShell>
  );
}

export function DoctorNoteSignOffScreen({ noteId }: { noteId: string }) {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const [subjective, setSubjective] = useState("Follow-up for cholesterol management; tolerating Atorvastatin 20 mg well.");
  const [objective, setObjective] = useState("Blood Pressure 120/78 mmHg, Heart Rate 72 bpm, regular rhythm.");
  const [icd10, setIcd10] = useState("E78.5 — Hyperlipidemia, unspecified");
  const [signed, setSigned] = useState(false);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [addendumDraft, setAddendumDraft] = useState("");
  const [addenda, setAddenda] = useState<Array<{ id: string; text: string; time: string }>>([]);

  return (
    <M3AppShell title={L(locale, "Visit Note Sign-Off", "توقيع ملاحظة الزيارة")} activePath="/doctor">
      <div className="grid gap-4 @min-[820px]:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
        <div className="grid gap-4">
          <M3Card
            variant="outlined"
            title={L(locale, `Visit Note · #${noteId}`, `ملاحظة الزيارة · #${noteId}`)}
            aside={<M3StatusBadge status={signed ? "Completed" : "In Progress"} locale={locale} />}
          >
            <div className="grid gap-3">
              <M3TextField label={L(locale, "Patient Symptoms & History", "الشكوى والتاريخ المرضي")} value={subjective} onChange={(e) => setSubjective(e.target.value)} disabled={signed} />
              <M3TextField label={L(locale, "Exam & Vitals", "الفحص والعلامات الحيوية")} value={objective} onChange={(e) => setObjective(e.target.value)} disabled={signed} />
              <M3TextField label={L(locale, "Diagnosis Code (ICD-10)", "رمز التشخيص (ICD-10)")} value={icd10} onChange={(e) => setIcd10(e.target.value)} disabled={signed} />
              <div className="flex flex-wrap gap-2 pt-2">
                {!signed && (
                  <M3Button
                    variant="outlined"
                    onClick={() => showToast(L(locale, "Visit note draft saved", "تم حفظ مسودة الملاحظة"))}
                  >
                    {L(locale, "Save Draft", "حفظ المسودة")}
                  </M3Button>
                )}
                <M3Button variant="filled" icon="verified" disabled={signed} onClick={() => setConfirmOpen(true)}>
                  {signed ? L(locale, "Signed & Locked", "تم التوقيع والإغلاق") : L(locale, "Sign & Lock Note", "توقيع وإغلاق الملاحظة")}
                </M3Button>
                <Link href="/doctor/prescriptions">
                  <M3Button variant="tonal" icon="medication">{L(locale, "Write Prescription", "كتابة وصفة")}</M3Button>
                </Link>
              </div>
            </div>
          </M3Card>

          {signed && (
            <M3Card variant="outlined" title={L(locale, "Signed Addenda", "الملاحق الموقّعة")}>
              <div className="grid gap-3">
                {addenda.map((a) => (
                  <M3Row key={a.id} icon="edit" title={a.text} detail={a.time} />
                ))}
                <M3TextField
                  label={L(locale, "Add Timestamped Addendum", "إضافة ملحق مؤرخ")}
                  value={addendumDraft}
                  onChange={(e) => setAddendumDraft(e.target.value)}
                  placeholder={L(locale, "Clarification or late lab follow-up…", "توضيح إضافي أو متابعة نتائج…")}
                />
                <M3Button
                  variant="tonal"
                  icon="add"
                  disabled={!addendumDraft.trim()}
                  onClick={() => {
                    setAddenda((prev) => [
                      ...prev,
                      { id: `ad-${Date.now()}`, text: addendumDraft.trim(), time: new Date().toLocaleTimeString() },
                    ]);
                    setAddendumDraft("");
                    showToast(L(locale, "Addendum appended to signed note", "تمت إضافة الملحق للملاحظة الموقّعة"));
                  }}
                >
                  {L(locale, "Append Addendum", "إضافة ملحق")}
                </M3Button>
              </div>
            </M3Card>
          )}
        </div>

        <M3Card variant="outlined" title={L(locale, "Compliance Note", "ملاحظة الامتثال")}>
          <p className="text-body-sm text-on-surface-variant">
            {L(
              locale,
              "Once signed, visit notes are permanently locked in the clinical audit record; later edits require a dated addendum.",
              "بعد التوقيع تُغلق ملاحظة الزيارة بشكل دائم في سجل التدقيق؛ وتتطلب أي إضافة لاحقة ملحقًا مؤرخًا.",
            )}
          </p>
        </M3Card>
      </div>

      <M3Dialog
        open={confirmOpen}
        onClose={() => setConfirmOpen(false)}
        icon="verified"
        title={L(locale, "Sign & Lock Visit Note?", "توقيع وإغلاق ملاحظة الزيارة؟")}
        confirmLabel={L(locale, "Sign & Lock", "توقيع وإغلاق")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() => {
          setSigned(true);
          setConfirmOpen(false);
          showToast(L(locale, "Visit note signed and locked", "تم توقيع وإغلاق ملاحظة الزيارة"));
        }}
      >
        <p>
          {L(
            locale,
            "Signed clinical notes cannot be modified directly. Any later updates will be recorded as a dated addendum.",
            "لا يمكن تعديل الملاحظات الطبية بعد توقيعها. تُسجّل أي تحديثات لاحقة كملحق مؤرخ.",
          )}
        </p>
      </M3Dialog>
    </M3AppShell>
  );
}
