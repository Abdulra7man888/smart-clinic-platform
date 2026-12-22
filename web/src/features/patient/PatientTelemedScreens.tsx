"use client";

import React, { useState } from "react";
import { useRouter } from "next/navigation";
import {
  M3Button,
  M3Card,
  M3ChatThread,
  M3Icon,
  M3Row,
  M3SafetyBanner,
  M3StatusBadge,
  M3TextField,
  type M3ChatMessage,
} from "@/components/m3";
import { useI18n } from "@/lib/i18n";
import { L, PatientShell } from "./patient-shared";

export { PatientWaitingRoomScreen } from "./PatientWaitingRoomScreen";
export { PatientLiveVideoScreen } from "./PatientLiveVideoScreen";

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
