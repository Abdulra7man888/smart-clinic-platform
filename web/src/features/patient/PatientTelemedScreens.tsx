"use client";

import React, { useState } from "react";
import { useRouter } from "next/navigation";
import {
  M3Badge,
  M3Button,
  M3Card,
  M3ChatThread,
  M3Icon,
  M3Row,
  M3SafetyBanner,
  M3StatusBadge,
  M3Switch,
  M3TextField,
  type M3ChatMessage,
} from "@/components/m3";
import { useI18n } from "@/lib/i18n";
import { L, PatientShell } from "./patient-shared";

export function PatientWaitingRoomScreen({ appointmentId }: { appointmentId: string }) {
  const { locale } = useI18n();
  const router = useRouter();
  const [cameraOk, setCameraOk] = useState(true);
  const [micOk, setMicOk] = useState(true);
  const [audioOnly, setAudioOnly] = useState(false);

  return (
    <PatientShell
      activePath="/patient/appointments"
      title={L(locale, "Virtual Waiting Room", "غرفة الانتظار الافتراضية")}
    >
      <div className="grid gap-5 @min-[760px]:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
        <M3Card
          variant="outlined"
          title={L(locale, "Ready for Your Video Visit", "جاهز للاستشارة المرئية")}
          aside={<M3StatusBadge status="Waiting" locale={locale} />}
        >
          <div className="grid gap-3">
            <M3Row
              icon="stethoscope"
              title={L(locale, "Dr. Omar Hassan · Cardiology", "د. عمر حسن · أمراض القلب")}
              detail={L(locale, "Estimated wait: ~4 minutes · Position #1 in queue", "الانتظار المتوقع: ~٤ دقائق · رقم ١ في القائمة")}
            />
            <div className="grid gap-1 rounded-m3-lg border border-outline-variant bg-surface-container-low px-4 py-2">
              <M3Switch
                label={L(locale, "Camera ready (HD)", "الكاميرا جاهزة")}
                checked={cameraOk && !audioOnly}
                onChange={setCameraOk}
              />
              <M3Switch
                label={L(locale, "Microphone ready", "الميكروفون جاهز")}
                checked={micOk}
                onChange={setMicOk}
              />
              <M3Switch
                label={L(locale, "Low-bandwidth Audio-Only mode", "وضع الصوت فقط للاتصال البطيء")}
                checked={audioOnly}
                onChange={setAudioOnly}
              />
            </div>
            <div className="flex flex-wrap gap-2 pt-1">
              <M3Button
                variant="filled"
                icon="videocam"
                onClick={() => router.push(`/patient/video/${appointmentId}`)}
              >
                {L(locale, "Enter Live Consultation", "دخول الاستشارة المباشرة")}
              </M3Button>
              <M3Button
                variant="outlined"
                onClick={() => router.push(`/patient/appointments/${appointmentId}/triage`)}
              >
                {L(locale, "Update Pre-Visit Symptoms", "تحديث أعراض الفرز")}
              </M3Button>
            </div>
          </div>
        </M3Card>

        <aside className="grid content-start gap-4">
          <M3SafetyBanner
            variant="info"
            title={L(locale, "Private & Encrypted", "اتصال خاص ومشفّر")}
            description={L(
              locale,
              "Your consultation is encrypted end-to-end. You can switch to audio-only anytime.",
              "استشارتك مشفّرة بالكامل ويمكنك التبديل للصوت فقط في أي وقت.",
            )}
          />
          <M3Card variant="outlined" title={L(locale, "Visit Checklist", "قائمة الاستعداد")}>
            <ul className="grid gap-2 text-body-sm text-on-surface-variant">
              <li>• {L(locale, "Keep your current medications nearby", "أحضر قائمة أدويتك الحالية")}</li>
              <li>• {L(locale, "Choose a quiet, well-lit space", "اختر مكانًا هادئًا ومضاءً جيدًا")}</li>
              <li>• {L(locale, "Pre-visit triage synced with doctor", "تمت مزامنة نموذج الفرز مع الطبيب")}</li>
            </ul>
          </M3Card>
        </aside>
      </div>
    </PatientShell>
  );
}

export function PatientLiveVideoScreen({ sessionId }: { sessionId: string }) {
  const { locale } = useI18n();
  const router = useRouter();
  const [muted, setMuted] = useState(false);
  const [camera, setCamera] = useState(true);
  const [audioOnly, setAudioOnly] = useState(false);
  const [chatOpen, setChatOpen] = useState(false);
  const [messages, setMessages] = useState<M3ChatMessage[]>([
    {
      id: "c1",
      sender: L(locale, "Dr. Omar Hassan", "د. عمر حسن"),
      body: L(locale, "Hello! I can hear you clearly.", "مرحبًا! أسمعك بوضوح."),
      time: "08:20",
      outgoing: false,
    },
  ]);

  return (
    <PatientShell
      activePath="/patient/appointments"
      title={L(locale, "Live Video Visit", "الاستشارة المرئية المباشرة")}
    >
      <div className="grid gap-4 @min-[900px]:grid-cols-[minmax(0,2.2fr)_minmax(0,1fr)]">
        <section className="grid gap-4 rounded-m3-lg bg-inverse-surface p-6 text-inverse-on-surface">
          <div className="flex items-center justify-between gap-2">
            <M3Badge tone="primary">
              {audioOnly
                ? L(locale, "Live · Audio-Only", "مباشر · صوت فقط")
                : L(locale, "Live · Encrypted HD", "مباشر · مشفّر HD")}
            </M3Badge>
            <span className="text-label-md opacity-80">08:24 · #{sessionId}</span>
          </div>

          <div className="grid min-h-64 place-items-center gap-3 py-6 text-center">
            <span className="grid size-20 place-items-center rounded-m3-full bg-primary-container text-title-lg text-on-primary-container">
              OH
            </span>
            <h2 className="text-title-lg">{L(locale, "Dr. Omar Hassan", "د. عمر حسن")}</h2>
            <p className="max-w-md text-body-sm opacity-80">
              {L(
                locale,
                "Cardiology Consultant · Media controls ready for WebRTC token binding.",
                "استشاري أمراض القلب · عناصر التحكم جاهزة لربط البث الحي.",
              )}
            </p>
          </div>

          <div className="flex flex-wrap justify-center gap-2">
            <M3Button variant="tonal" icon={muted ? "mic_off" : "mic"} onClick={() => setMuted((v) => !v)}>
              {muted ? L(locale, "Unmute", "إلغاء الكتم") : L(locale, "Mute", "كتم")}
            </M3Button>
            <M3Button
              variant="tonal"
              disabled={audioOnly}
              icon={camera && !audioOnly ? "videocam" : "videocam_off"}
              onClick={() => setCamera((v) => !v)}
            >
              {camera && !audioOnly ? L(locale, "Camera", "الكاميرا") : L(locale, "Camera Off", "الكاميرا متوقفة")}
            </M3Button>
            <M3Button variant="tonal" icon="hearing" onClick={() => setAudioOnly((v) => !v)}>
              {L(locale, "Audio-Only", "صوت فقط")}
            </M3Button>
            <M3Button variant="tonal" icon="chat" onClick={() => setChatOpen((v) => !v)}>
              {L(locale, "Chat", "المحادثة")}
            </M3Button>
            <M3Button
              variant="destructive"
              icon="call_end"
              onClick={() => router.push(`/patient/follow-up/${sessionId}`)}
            >
              {L(locale, "End Call", "إنهاء الاتصال")}
            </M3Button>
          </div>
        </section>

        <M3Card
          variant="outlined"
          title={L(locale, "In-Call Chat", "المحادثة أثناء الاتصال")}
          aside={<M3Badge tone={chatOpen ? "primary" : "neutral"}>{messages.length}</M3Badge>}
        >
          <M3ChatThread
            messages={messages}
            onSend={(text) =>
              setMessages((prev) => [
                ...prev,
                { id: `c-${Date.now()}`, sender: L(locale, "You", "أنت"), body: text, time: L(locale, "Now", "الآن"), outgoing: true },
              ])
            }
            placeholder={L(locale, "Message your doctor…", "اكتب رسالة للطبيب…")}
            sendLabel={L(locale, "Send", "إرسال")}
          />
        </M3Card>
      </div>
    </PatientShell>
  );
}

export function PatientAsyncVisitsScreen() {
  const { locale } = useI18n();
  const [thread, setThread] = useState<M3ChatMessage[]>([
    {
      id: "p1",
      sender: L(locale, "Dr. Omar Hassan", "د. عمر حسن"),
      body: L(locale, "Hello Sara, please share your morning blood pressure readings for the past 3 days.", "مرحبًا سارة، يرجى مشاركة قراءات ضغط الدم الصباحية لآخر ٣ أيام."),
      time: "09:15 AM",
      outgoing: false,
    },
    {
      id: "p2",
      sender: L(locale, "You", "أنت"),
      body: "118/76, 121/78, and 119/75 — feeling well overall.",
      time: "09:42 AM",
      outgoing: true,
    },
  ]);

  return (
    <PatientShell
      activePath="/patient/appointments"
      title={L(locale, "Message Visit", "استشارة كتابية")}
    >
      <div className="grid gap-4 @min-[820px]:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
        <M3Card
          variant="outlined"
          title={L(locale, "Follow-Up Thread · Cardiology", "محادثة المتابعة · أمراض القلب")}
          aside={<M3StatusBadge status="Active" locale={locale} />}
        >
          <M3ChatThread
            messages={thread}
            onSend={(text) =>
              setThread((prev) => [
                ...prev,
                { id: `p-${Date.now()}`, sender: L(locale, "You", "أنت"), body: text, time: L(locale, "Just now", "الآن"), outgoing: true },
              ])
            }
            placeholder={L(locale, "Describe symptom updates or questions…", "أضف تحديثًا للأعراض أو استفسارك…")}
            sendLabel={L(locale, "Send update", "إرسال")}
          />
        </M3Card>

        <M3Card variant="outlined" title={L(locale, "Response SLA", "وقت الاستجابة")}>
          <p className="text-body-md text-on-surface-variant">
            {L(
              locale,
              "Clinicians reply to async follow-up threads within 4 business hours. For urgent symptoms, book an immediate video visit or call emergency services.",
              "يرد الطبيب على الاستشارات الكتابية خلال ٤ ساعات عمل. للحالات الطارئة يرجى حجز استشارة فورية أو الاتصال بالطوارئ.",
            )}
          </p>
        </M3Card>
      </div>
    </PatientShell>
  );
}

export function PatientFollowUpReviewScreen({ encounterId }: { encounterId: string }) {
  const { locale } = useI18n();
  const router = useRouter();
  const [rating, setRating] = useState(5);
  const [comment, setComment] = useState("");
  const [submitted, setSubmitted] = useState(false);

  return (
    <PatientShell
      activePath="/patient/appointments"
      title={L(locale, "Post-Visit Summary & Review", "ملخص ما بعد الزيارة والتقييم")}
    >
      <div className="grid gap-4 @min-[760px]:grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)]">
        <M3Card
          variant="outlined"
          title={L(locale, "Visit Completed", "اكتملت الزيارة")}
          aside={<M3StatusBadge status="Completed" locale={locale} />}
        >
          <div className="grid gap-3">
            <M3Row
              icon="stethoscope"
              title={L(locale, "Dr. Omar Hassan · Cardiology", "د. عمر حسن · أمراض القلب")}
              detail={`Encounter #${encounterId} · ${L(locale, "Visit note & care plan signed", "تم توقيع الملاحظة وخطة الرعاية")}`}
            />
            <div className="flex flex-wrap gap-2">
              <M3Button variant="tonal" icon="medication" onClick={() => router.push("/patient/records/prescriptions")}>
                {L(locale, "View Prescription QR", "عرض الوصفة")}
              </M3Button>
              <M3Button variant="outlined" icon="folder" onClick={() => router.push("/patient/records/care-plans")}>
                {L(locale, "Open Care Plan", "خطة الرعاية")}
              </M3Button>
            </div>
          </div>
        </M3Card>

        <M3Card variant="outlined" title={L(locale, "Rate Your Experience", "قيّم تجربتك")}>
          {submitted ? (
            <M3SafetyBanner
              variant="info"
              title={L(locale, "Thank you for your feedback!", "شكرًا لتقييمك!")}
              description={L(locale, `You rated this visit ${rating}/5.`, `تم حفظ تقييمك (${rating}/5).`)}
            />
          ) : (
            <div className="grid gap-3">
              <div className="flex items-center gap-1">
                {[1, 2, 3, 4, 5].map((star) => (
                  <button
                    key={star}
                    type="button"
                    aria-label={`${star} stars`}
                    onClick={() => setRating(star)}
                    className={`grid size-10 place-items-center rounded-m3-full ${
                      star <= rating ? "bg-primary-container text-primary" : "bg-surface-container-high text-on-surface-variant"
                    }`}
                  >
                    <M3Icon name="star" size={20} filled={star <= rating} />
                  </button>
                ))}
              </div>
              <M3TextField
                label={L(locale, "Feedback (Optional)", "ملاحظاتك (اختياري)")}
                value={comment}
                onChange={(e) => setComment(e.target.value)}
                placeholder={L(locale, "How was the consultation?", "كيف كانت تجربتك؟")}
              />
              <M3Button variant="filled" onClick={() => setSubmitted(true)}>
                {L(locale, "Submit Review", "إرسال التقييم")}
              </M3Button>
            </div>
          )}
        </M3Card>
      </div>
    </PatientShell>
  );
}
