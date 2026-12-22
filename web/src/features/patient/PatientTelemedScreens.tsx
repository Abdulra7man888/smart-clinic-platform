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
  M3StateView,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { useAuth } from "@/lib/auth-context";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import { formatRelativeDeadline } from "@/features/consultations/asyncTypes";
import { useFollowUpThread } from "@/features/consultations/useFollowUpThread";
import { L, PatientShell } from "./patient-shared";

export { PatientWaitingRoomScreen } from "./PatientWaitingRoomScreen";
export { PatientLiveVideoScreen } from "./PatientLiveVideoScreen";
export { PatientAsyncVisitsScreen } from "./PatientAsyncVisitsScreen";

/**
 * SCR-019 — Patient Post-Visit Follow-Up Thread, Summary & Review (`/patient/follow-up/[encounterId]`).
 * Wired to live `GET/POST /encounters/{id}/follow-up-messages`, `POST .../read`,
 * and real-time `/ws/v1` channel `follow_up.{encounterId}`.
 */
export function PatientFollowUpReviewScreen({ encounterId }: { encounterId: string }) {
  const { locale } = useI18n();
  const { accessToken, user, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { showToast } = useToast();
  const router = useRouter();

  const [rating, setRating] = useState(5);
  const [comment, setComment] = useState("");
  const [submitted, setSubmitted] = useState(false);

  const thread = useFollowUpThread({
    encounterId,
    accessToken,
    currentUserId: user?.id ?? null,
    viewerRole: "Patient",
    locale,
    enabled: !isHydrating && Boolean(accessToken),
    getHeadersCtx: headersCtx,
    onTokenRefreshed: applyAuthResponse,
  });

  const handleSend = async (body: string) => {
    try {
      await thread.sendMessage(body);
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    }
  };

  const composerDisabled = thread.isExpired || thread.isLimitReached || thread.sending;

  return (
    <PatientShell
      activePath="/patient/appointments"
      title={L(locale, "Post-Visit Follow-Up & Review", "متابعة ما بعد الزيارة والتقييم")}
    >
      <div className="grid min-w-0 gap-4 @min-[820px]:grid-cols-[minmax(0,1.65fr)_minmax(0,1fr)]">
        <div className="grid min-w-0 gap-4">
          <M3Card
            variant="outlined"
            title={L(locale, "Post-Visit Follow-Up Chat", "محادثة متابعة ما بعد الزيارة")}
            aside={
              <div className="flex flex-wrap items-center gap-1.5">
                <M3Badge tone={thread.remainingPatientMessages > 0 ? "primary" : "warning"}>
                  {L(
                    locale,
                    `${thread.remainingPatientMessages} messages left`,
                    `متبقي ${thread.remainingPatientMessages} رسائل`,
                  )}
                </M3Badge>
                <M3Badge tone={thread.wsStatus === "connected" ? "success" : "neutral"}>
                  {thread.wsStatus === "connected"
                    ? L(locale, "Live", "مباشر")
                    : L(locale, "Syncing", "مزامنة")}
                </M3Badge>
              </div>
            }
          >
            <p className="mb-3 text-body-sm text-on-surface-variant">
              {thread.expiresAt
                ? `${L(locale, "Window closes", "تنتهي نافذة المتابعة")} ${formatRelativeDeadline(thread.expiresAt, locale)}`
                : L(locale, "Encrypted follow-up thread", "محادثة متابعة مشفرة")}
            </p>
            {thread.error && (
              <div className="mb-3">
                <M3SafetyBanner
                  variant="warning"
                  title={L(locale, "Could not load follow-up messages", "تعذّر تحميل رسائل المتابعة")}
                  description={thread.error}
                />
              </div>
            )}

            {thread.isExpired && (
              <div className="mb-3">
                <M3SafetyBanner
                  variant="warning"
                  title={L(locale, "Follow-Up Window Expired", "انتهت فترة المتابعة")}
                  description={L(
                    locale,
                    "This visit's follow-up window has closed. Book a new appointment to continue care.",
                    "انتهت نافذة المتابعة لهذه الزيارة. يرجى حجز موعد جديد للمتابعة.",
                  )}
                />
              </div>
            )}

            {!thread.isExpired && thread.isLimitReached && (
              <div className="mb-3">
                <M3SafetyBanner
                  variant="info"
                  title={L(locale, "Message Limit Reached", "تم استهلاك حد الرسائل")}
                  description={L(
                    locale,
                    "You have used all follow-up messages included with this visit. Your doctor can still reply within the window.",
                    "استهلكت جميع رسائل المتابعة المتاحة لهذه الزيارة. لا يزال بإمكان الطبيب الرد خلال الفترة.",
                  )}
                />
              </div>
            )}

            {thread.loading ? (
              <M3StateView
                variant="loading"
                title={L(locale, "Loading follow-up thread…", "جارٍ تحميل محادثة المتابعة…")}
              />
            ) : (
              <M3ChatThread
                messages={thread.messages}
                onSend={(text) => void handleSend(text)}
                disabled={composerDisabled}
                placeholder={
                  thread.isExpired
                    ? L(locale, "Follow-up window closed", "انتهت فترة المتابعة")
                    : thread.isLimitReached
                      ? L(locale, "Message limit reached", "تم استهلاك حد الرسائل")
                      : L(locale, "Ask a follow-up question about your visit…", "اكتب سؤالك للطبيب حول زيارتك…")
                }
                sendLabel={L(locale, "Send follow-up message", "إرسال رسالة متابعة")}
              />
            )}
          </M3Card>

          <M3Card
            variant="outlined"
            title={L(locale, "Visit Summary & Next Steps", "ملخص الزيارة والخطوات التالية")}
            aside={<M3StatusBadge status="Completed" locale={locale} />}
          >
            <div className="grid gap-3">
              <M3Row
                icon="stethoscope"
                title={L(locale, "Completed Clinical Visit", "زيارة طبية مكتملة")}
                detail={`${L(locale, "Visit ID", "رقم الزيارة")}: ${encounterId}`}
              />
              <div className="flex flex-wrap gap-2">
                <M3Button
                  variant="tonal"
                  icon="medication"
                  onClick={() => router.push("/patient/records/prescriptions")}
                >
                  {L(locale, "View Prescription QR", "عرض الوصفة")}
                </M3Button>
                <M3Button
                  variant="outlined"
                  icon="folder"
                  onClick={() => router.push("/patient/records/care-plans")}
                >
                  {L(locale, "Open Care Plan", "خطة الرعاية")}
                </M3Button>
              </div>
            </div>
          </M3Card>
        </div>

        <M3Card variant="outlined" title={L(locale, "Rate Your Experience", "قيّم تجربتك")}>
          {submitted ? (
            <M3SafetyBanner
              variant="info"
              title={L(locale, "Thank you for your feedback!", "شكرًا لتقييمك!")}
              description={L(
                locale,
                `You rated this visit ${rating}/5.`,
                `تم حفظ تقييمك (${rating}/5).`,
              )}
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
                      star <= rating
                        ? "bg-primary-container text-primary"
                        : "bg-surface-container-high text-on-surface-variant"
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
