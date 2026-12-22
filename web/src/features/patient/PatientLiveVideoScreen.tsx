"use client";

import React, { useState } from "react";
import { useRouter } from "next/navigation";
import {
  M3Badge,
  M3Button,
  M3Card,
  M3ChatThread,
  M3Dialog,
  M3SafetyBanner,
} from "@/components/m3";
import { useAuth } from "@/lib/auth-context";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import {
  participantRoleLabel,
  videoSessionStatusLabel,
} from "@/features/consultations/types";
import { useVideoSession } from "@/features/consultations/useVideoSession";
import { L, PatientShell } from "./patient-shared";

/**
 * SCR-017 — Patient Live Video/Audio Visit (`/patient/video/[sessionId]`).
 * Wired to live LiveKit token minting (`POST /video-sessions/{id}/token`), Audio-Only fallback
 * (`POST /video-sessions/{id}/mode`), two-party Recording/AI Scribe consent
 * (`POST /video-sessions/{id}/recording-consent`), encrypted in-call chat (`GET/POST /chat`),
 * and `/ws/v1` `video_session.{sessionId}`.
 */
export function PatientLiveVideoScreen({ sessionId }: { sessionId: string }) {
  const { locale } = useI18n();
  const { accessToken, user, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { showToast } = useToast();
  const router = useRouter();

  const [muted, setMuted] = useState(false);
  const [camera, setCamera] = useState(true);
  const [chatOpen, setChatOpen] = useState(true);
  const [busyMode, setBusyMode] = useState(false);
  const [busyConsent, setBusyConsent] = useState(false);
  const [leaveConfirmOpen, setLeaveConfirmOpen] = useState(false);

  const session = useVideoSession({
    sessionId,
    accessToken,
    currentUserId: user?.id ?? null,
    locale,
    enabled: !isHydrating && Boolean(accessToken),
    getHeadersCtx: headersCtx,
    onTokenRefreshed: applyAuthResponse,
    onSessionTerminated: (status, reason) => {
      showToast(
        status === "AbortedTechFail"
          ? L(
              locale,
              `Call ended due to connection issue${reason ? `: ${reason}` : ""}`,
              `انتهت المكالمة بسبب مشكلة تقنية${reason ? `: ${reason}` : ""}`,
            )
          : L(locale, "Your consultation has ended.", "انتهت الاستشارة الطبية."),
      );
    },
  });

  const handleToggleAudioOnly = async () => {
    setBusyMode(true);
    const nextMode = session.audioOnly ? "Video" : "AudioOnly";
    try {
      await session.switchMode(nextMode, "Patient toggled audio-only mode");
      if (nextMode === "AudioOnly") setCamera(false);
      showToast(
        nextMode === "AudioOnly"
          ? L(locale, "Switched to Audio-Only fallback", "تم التبديل إلى وضع الصوت فقط")
          : L(locale, "Switched back to Video mode", "تمت العودة إلى وضع الفيديو"),
      );
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusyMode(false);
    }
  };

  const handleConsentDecision = async (
    consentType: "SessionRecording" | "AIScribe",
    accepted: boolean,
  ) => {
    setBusyConsent(true);
    try {
      await session.submitRecordingConsent(consentType, accepted);
      showToast(
        accepted
          ? L(locale, "Consent recorded.", "تم تسجيل موافقتك.")
          : L(locale, "Recording consent declined.", "تم رفض التسجيل."),
      );
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusyConsent(false);
    }
  };

  return (
    <PatientShell
      activePath="/patient/appointments"
      title={L(locale, "Live Video Visit", "الاستشارة المرئية المباشرة")}
    >
      <div className="grid min-w-0 gap-4 @min-[900px]:grid-cols-[minmax(0,2.2fr)_minmax(0,1fr)]">
        <section className="grid min-w-0 gap-4 rounded-m3-lg bg-inverse-surface p-6 text-inverse-on-surface">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2">
              <M3Badge tone={session.recordingEnabled ? "error" : "primary"}>
                {session.recordingEnabled
                  ? L(locale, "Recording Active", "التسجيل نشط")
                  : videoSessionStatusLabel(session.sessionStatus, locale)}
              </M3Badge>
              <M3Badge tone={session.wsStatus === "connected" ? "success" : "neutral"}>
                {session.wsStatus === "connected"
                  ? L(locale, "Connected", "متصل")
                  : L(locale, "Syncing", "مزامنة")}
              </M3Badge>
            </div>
            <span className="truncate text-label-md opacity-80">
              {session.credentials?.livekit_room_name ?? `#${sessionId.slice(0, 8)}`}
            </span>
          </div>

          {session.error && (
            <M3SafetyBanner
              variant="critical"
              title={L(locale, "Connection Notice", "تنبيه الاتصال")}
              description={session.error}
            />
          )}

          {session.pendingConsentPrompt && (
            <div className="grid gap-2">
              <M3SafetyBanner
                variant="warning"
                title={
                  session.pendingConsentPrompt.consent_type === "AIScribe"
                    ? L(locale, "Clinician Requested Visit Note Assistant", "طلب الطبيب تفعيل مساعد تدوين الملاحظات")
                    : L(locale, "Clinician Requested Session Recording", "طلب الطبيب تسجيل الجلسة")
                }
                description={L(
                  locale,
                  "Recording only starts when both you and your doctor explicitly agree.",
                  "لا يبدأ التسجيل إلا بعد موافقتك الصريحة وموافقة الطبيب معًا.",
                )}
              />
              <div className="flex flex-wrap gap-2">
                <M3Button
                  variant="filled"
                  disabled={busyConsent}
                  onClick={() =>
                    void handleConsentDecision(session.pendingConsentPrompt!.consent_type, true)
                  }
                >
                  {L(locale, "Accept", "موافقة")}
                </M3Button>
                <M3Button
                  variant="outlined"
                  disabled={busyConsent}
                  onClick={() =>
                    void handleConsentDecision(session.pendingConsentPrompt!.consent_type, false)
                  }
                >
                  {L(locale, "Decline", "رفض")}
                </M3Button>
              </div>
            </div>
          )}

          <div className="grid min-h-64 place-items-center gap-3 py-6 text-center">
            <span className="grid size-20 place-items-center rounded-m3-full bg-primary-container text-title-lg text-on-primary-container">
              {session.audioOnly ? "AU" : "HD"}
            </span>
            <h2 className="text-title-lg">
              {session.loading
                ? L(locale, "Securing Encrypted Video Room…", "جارٍ تأمين غرفة الاستشارة المشفّرة…")
                : L(locale, "Encrypted Telemedicine Stage", "غرفة الاستشارة المرئية المشفّرة")}
            </h2>
            <p className="max-w-md text-body-sm opacity-80">
              {session.credentials
                ? L(
                    locale,
                    `DTLS-SRTP media token active · Refreshes automatically before expiry.`,
                    `رمز البث الآمن نشط · يتم تجديده تلقائيًا قبل انتهاء صلاحيته.`,
                  )
                : L(
                    locale,
                    "Waiting for secure LiveKit session credentials.",
                    "بانتظار بيانات البث الآمن للجلسة.",
                  )}
            </p>
            {session.participants.length > 0 && (
              <div className="flex flex-wrap justify-center gap-1.5">
                {session.participants.map((p) => (
                  <M3Badge key={p.participant_id} tone="neutral">
                    {p.display_name} · {participantRoleLabel(p.participant_role, locale)}
                  </M3Badge>
                ))}
              </div>
            )}
          </div>

          <div className="flex flex-wrap justify-center gap-2">
            <M3Button
              variant="tonal"
              icon={muted ? "mic_off" : "mic"}
              onClick={() => setMuted((v) => !v)}
            >
              {muted ? L(locale, "Unmute", "إلغاء الكتم") : L(locale, "Mute", "كتم")}
            </M3Button>
            <M3Button
              variant="tonal"
              disabled={session.audioOnly}
              icon={camera && !session.audioOnly ? "videocam" : "videocam_off"}
              onClick={() => setCamera((v) => !v)}
            >
              {camera && !session.audioOnly
                ? L(locale, "Camera", "الكاميرا")
                : L(locale, "Camera Off", "الكاميرا متوقفة")}
            </M3Button>
            <M3Button
              variant="tonal"
              icon="hearing"
              disabled={busyMode}
              onClick={() => void handleToggleAudioOnly()}
            >
              {session.audioOnly
                ? L(locale, "Enable Video", "تفعيل الفيديو")
                : L(locale, "Audio-Only", "صوت فقط")}
            </M3Button>
            <M3Button
              variant="tonal"
              icon="record"
              disabled={busyConsent}
              onClick={() =>
                void handleConsentDecision("SessionRecording", !session.patientConsented)
              }
            >
              {session.patientConsented
                ? L(locale, "Revoke Recording Consent", "إلغاء موافقة التسجيل")
                : L(locale, "Consent to Recording", "الموافقة على التسجيل")}
            </M3Button>
            <M3Button variant="tonal" icon="chat" onClick={() => setChatOpen((v) => !v)}>
              {L(locale, "Chat", "المحادثة")}
            </M3Button>
            <M3Button
              variant="destructive"
              icon="call_end"
              onClick={() => setLeaveConfirmOpen(true)}
            >
              {L(locale, "Leave Call", "مغادرة الاتصال")}
            </M3Button>
          </div>
        </section>

        <M3Card
          variant="outlined"
          className="min-w-0"
          title={L(locale, "In-Call Chat", "المحادثة أثناء الاتصال")}
          aside={<M3Badge tone={chatOpen ? "primary" : "neutral"}>{session.messages.length}</M3Badge>}
        >
          {chatOpen ? (
            <M3ChatThread
              messages={session.messages}
              onSend={(text) => {
                void session.sendChatMessage(text).catch((err) => {
                  showToast(humanizeApiError(err, locale).detail);
                });
              }}
              placeholder={L(locale, "Message your doctor…", "اكتب رسالة للطبيب…")}
              sendLabel={L(locale, "Send", "إرسال")}
            />
          ) : (
            <p className="text-body-sm text-on-surface-variant">
              {L(locale, "Chat panel minimized. Click Chat to reopen.", "تم تصغير المحادثة. اضغط على المحادثة لإعادة الفتح.")}
            </p>
          )}
        </M3Card>
      </div>

      <M3Dialog
        open={leaveConfirmOpen}
        onClose={() => setLeaveConfirmOpen(false)}
        icon="call_end"
        destructive
        title={L(locale, "Leave Live Consultation?", "مغادرة الاستشارة المباشرة؟")}
        confirmLabel={L(locale, "Leave & View Summary", "المغادرة وعرض الملخص")}
        cancelLabel={L(locale, "Stay in Call", "البقاء في المكالمة")}
        onConfirm={() => {
          setLeaveConfirmOpen(false);
          router.push(`/patient/follow-up/${sessionId}`);
        }}
      >
        <p>
          {L(
            locale,
            "You can continue to your post-visit summary and follow-up review once you leave.",
            "يمكنك الانتقال إلى ملخص ما بعد الزيارة والتقييم بعد مغادرة المكالمة.",
          )}
        </p>
      </M3Dialog>
    </PatientShell>
  );
}
