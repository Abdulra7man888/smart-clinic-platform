"use client";

import React, { useState } from "react";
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
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";

export { DoctorLabsScreen, DoctorPrescriptionsScreen } from "./DoctorOrdersScreens";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

interface WaitingPatient {
  id: string;
  name: string;
  wait: string;
  reason: string;
  status: string;
  triage: string;
}

export function DoctorWaitingRoomScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const router = useRouter();
  const [patients, setPatients] = useState<WaitingPatient[]>([
    { id: "vis-101", name: "Sara Al-Mansour", wait: "4m", reason: "Cardiology Follow-Up", status: "Waiting", triage: "Blood Pressure 120/78 · HR 72" },
    { id: "vis-102", name: "Faisal Al-Qahtani", wait: "9m", reason: "Hypertension Review", status: "Checked In", triage: "Blood Pressure 138/86 · HR 78" },
  ]);
  const [noShowTarget, setNoShowTarget] = useState<WaitingPatient | null>(null);

  const confirmNoShow = () => {
    if (!noShowTarget) return;
    const target = noShowTarget;
    setPatients((prev) =>
      prev.map((p) => (p.id === target.id ? { ...p, status: "No-Show" } : p)),
    );
    setNoShowTarget(null);
    showToast({
      message: L(locale, `Marked ${target.name} as No-Show`, `تم تسجيل عدم حضور ${target.name}`),
      actionLabel: L(locale, "Undo", "تراجع"),
      onAction: () =>
        setPatients((prev) =>
          prev.map((p) => (p.id === target.id ? { ...p, status: target.status } : p)),
        ),
    });
  };

  const activeCount = patients.filter((p) => p.status !== "No-Show").length;

  return (
    <M3AppShell title={L(locale, "Virtual Waiting Room", "غرفة الانتظار")} activePath="/doctor/waiting-room">
      <div className="grid gap-4 @min-[820px]:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
        <M3Card
          variant="outlined"
          title={L(locale, "Patients Ready to Admit", "المرضى الجاهزون للدخول")}
          aside={<M3Badge tone="success">{activeCount} {L(locale, "ready", "جاهز")}</M3Badge>}
        >
          <div className="grid gap-3">
            {patients.map((p) => (
              <M3Row
                key={p.id}
                icon="videocam"
                title={p.name}
                detail={`${p.reason} · ${p.triage} · ${L(locale, `Waiting ${p.wait}`, `انتظار ${p.wait}`)}`}
                status={<M3StatusBadge status={p.status} locale={locale} />}
                menu={
                  p.status !== "No-Show" ? (
                    <M3ActionMenu
                      ariaLabel={L(locale, `Actions for ${p.name}`, `إجراءات ${p.name}`)}
                      items={[
                        { id: "chart", label: L(locale, "Open Patient Chart", "فتح ملف المريض"), icon: "folder", onClick: () => router.push(`/doctor/patients/${p.id}/chart`) },
                        { id: "noshow", label: L(locale, "Mark No-Show", "تسجيل عدم الحضور"), icon: "warning", danger: true, onClick: () => setNoShowTarget(p) },
                      ]}
                    />
                  ) : undefined
                }
                actions={
                  p.status !== "No-Show" ? (
                    <M3Button variant="filled" icon="videocam" onClick={() => router.push(`/doctor/video/${p.id}`)}>
                      {L(locale, "Admit", "إدخال")}
                    </M3Button>
                  ) : (
                    <M3Button
                      variant="tonal"
                      onClick={() => {
                        setPatients((prev) =>
                          prev.map((x) => (x.id === p.id ? { ...x, status: "Waiting" } : x)),
                        );
                        showToast(L(locale, `Restored ${p.name} to waiting room`, `تمت إعادة ${p.name} لقائمة الانتظار`));
                      }}
                    >
                      {L(locale, "Restore", "استعادة")}
                    </M3Button>
                  )
                }
              />
            ))}
          </div>
        </M3Card>

        <M3Card variant="outlined" title={L(locale, "Pre-Call Safety", "سلامة الاستشارة")}>
          <div className="grid gap-3">
            <M3SafetyBanner
              variant="critical"
              title={L(locale, "Allergy: Penicillin (Sara Al-Mansour)", "حساسية البنسلين (سارة المنصور)")}
              description={L(locale, "Severe · Active — flagged automatically before prescribing.", "شديدة · نشطة — تظهر تلقائيًا قبل وصف الدواء.")}
            />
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
        onConfirm={confirmNoShow}
      >
        <p>
          {L(
            locale,
            `Mark ${noShowTarget?.name} as No-Show for today's consultation? You can undo this immediately if they join.`,
            `هل تريد تسجيل عدم حضور ${noShowTarget?.name}؟ يمكنك التراجع فورًا في حال انضمامه.`,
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
