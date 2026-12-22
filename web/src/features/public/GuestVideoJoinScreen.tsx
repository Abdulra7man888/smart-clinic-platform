"use client";

import React, { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import {
  M3Badge,
  M3BrandMark,
  M3Button,
  M3Card,
  M3Checkbox,
  M3ChatThread,
  M3SafetyBanner,
  M3Switch,
  M3TextField,
} from "@/components/m3";
import { apiRequest, type ApiHeadersContext } from "@/lib/api-client";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import {
  participantRoleLabel,
  videoSessionStatusLabel,
  type GuestInviteInfoDto,
  type LiveKitJoinCredentialsDto,
} from "@/features/consultations/types";
import { useVideoSession } from "@/features/consultations/useVideoSession";

/**
 * SCR-006 — Scoped Multi-Party Guest Video Join (`/guest-join/[token]`).
 * Inspects non-PHI invite metadata (`GET /public/guest-invites/{token}`), captures explicit
 * privacy notice consent, joins (`POST /public/guest-invites/{token}/join`), and connects to
 * live `/ws/v1` `video_session.{sessionId}` with audio-only fallback & encrypted in-call chat.
 */
export function GuestVideoJoinScreen({ token }: { token: string }) {
  const { locale, toggleLocale } = useI18n();
  const { showToast } = useToast();
  const ar = locale === "ar";

  const [inviteInfo, setInviteInfo] = useState<GuestInviteInfoDto | null>(null);
  const [inspectLoading, setInspectLoading] = useState(true);
  const [inspectError, setInspectError] = useState<string | null>(null);
  const [guestName, setGuestName] = useState("");
  const [privacyAccepted, setPrivacyAccepted] = useState(false);
  const [cameraOn, setCameraOn] = useState(true);
  const [micOn, setMicOn] = useState(true);
  const [joining, setJoining] = useState(false);
  const [joinCreds, setJoinCreds] = useState<LiveKitJoinCredentialsDto | null>(null);

  useEffect(() => {
    let active = true;
    const loadInvite = async () => {
      setInspectLoading(true);
      setInspectError(null);
      try {
        const res = await apiRequest<GuestInviteInfoDto>(
          `/public/guest-invites/${encodeURIComponent(token)}`,
          { ctx: { accessToken: null, locale } },
        );
        if (active) setInviteInfo(res.data);
      } catch (err) {
        if (active) setInspectError(humanizeApiError(err, locale).detail);
      } finally {
        if (active) setInspectLoading(false);
      }
    };
    void loadInvite();
    return () => {
      active = false;
    };
  }, [locale, token]);

  const guestHeadersCtx = useCallback(
    (): ApiHeadersContext => ({
      accessToken: joinCreds?.guest_ws_token ?? null,
      locale,
    }),
    [joinCreds?.guest_ws_token, locale],
  );

  const session = useVideoSession({
    sessionId: joinCreds?.video_session_id ?? "",
    accessToken: joinCreds?.guest_ws_token ?? null,
    currentParticipantId: joinCreds?.participant_id ?? null,
    locale,
    enabled: Boolean(joinCreds?.guest_ws_token && joinCreds?.video_session_id),
    skipInitialTokenMint: true,
    initialCredentials: joinCreds,
    getHeadersCtx: guestHeadersCtx,
    onSessionTerminated: () => {
      showToast(ar ? "انتهت الجلسة الطبية." : "The consultation session has ended.");
      setJoinCreds(null);
    },
  });

  const handleJoin = async () => {
    if (!guestName.trim() || !privacyAccepted) return;
    setJoining(true);
    try {
      const res = await apiRequest<LiveKitJoinCredentialsDto>(
        `/public/guest-invites/${encodeURIComponent(token)}/join`,
        {
          method: "POST",
          body: {
            display_name: guestName.trim(),
            privacy_consent_accepted: true,
            connection_mode: cameraOn ? "Video" : "AudioOnly",
          },
          ctx: { accessToken: null, locale },
        },
      );
      setJoinCreds(res.data);
      showToast(ar ? "تم الانضمام إلى غرفة الاستشارة." : "Joined consultation room.");
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setJoining(false);
    }
  };

  const toggleAudioOnly = async () => {
    const nextMode = session.audioOnly ? "Video" : "AudioOnly";
    try {
      await session.switchMode(nextMode);
      setCameraOn(nextMode === "Video");
      showToast(
        nextMode === "AudioOnly"
          ? ar
            ? "تم التبديل إلى وضع الصوت فقط"
            : "Switched to Audio-Only mode"
          : ar
            ? "تم إعادة تشغيل الفيديو"
            : "Switched back to Video mode",
      );
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    }
  };

  return (
    <main className="min-h-dvh bg-surface px-4 py-8 text-on-surface">
      <div className="mx-auto grid max-w-[960px] gap-4">
        <div className="flex items-center justify-between gap-3">
          <M3BrandMark
            title={inviteInfo?.clinic_name ?? (ar ? "عيادات الشفاء" : "Al-Shifa Telemedicine")}
            subtitle={ar ? "انضمام ضيف للاستشارة المرئية" : "Guest Video Consultation Join"}
          />
          <M3Button variant="neutral" icon="language" onClick={toggleLocale}>
            {ar ? "English" : "العربية"}
          </M3Button>
        </div>

        {joinCreds ? (
          <div className="grid min-w-0 gap-4 @min-[860px]:grid-cols-[minmax(0,1.8fr)_minmax(0,1fr)]">
            <M3Card
              variant="outlined"
              className="grid min-w-0 gap-4 bg-inverse-surface p-6 text-inverse-on-surface"
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <M3Badge tone="primary">
                  {videoSessionStatusLabel(session.sessionStatus, locale)}
                </M3Badge>
                <M3Badge tone={session.wsStatus === "connected" ? "success" : "neutral"}>
                  {session.wsStatus === "connected"
                    ? ar
                      ? "مباشر · مشفّر"
                      : "Live · Encrypted"
                    : ar
                      ? "جارٍ المزامنة"
                      : "Syncing"}
                </M3Badge>
              </div>
              <div className="grid min-h-60 place-items-center gap-3 text-center">
                <span className="grid size-20 place-items-center rounded-m3-full bg-primary-container text-title-lg text-on-primary-container">
                  {(guestName.trim() || "G").slice(0, 2).toUpperCase()}
                </span>
                <h2 className="text-title-lg">
                  {guestName.trim() || (ar ? "مشارك ضيف" : "Invited Guest")}
                </h2>
                <p className="text-body-sm opacity-80">
                  {inviteInfo
                    ? `${participantRoleLabel(inviteInfo.participant_role, locale)} · ${inviteInfo.doctor_display_name}`
                    : joinCreds.livekit_room_name}
                </p>
                {session.recordingEnabled && (
                  <M3Badge tone="error">
                    {ar ? "تسجيل الجلسة مفعّل بموافقة الطرفين" : "Recording Active (Two-Party Consent)"}
                  </M3Badge>
                )}
              </div>
              <div className="flex flex-wrap justify-center gap-2">
                <M3Button
                  variant="tonal"
                  icon={micOn ? "mic" : "mic_off"}
                  onClick={() => setMicOn((v) => !v)}
                >
                  {micOn ? (ar ? "كتم" : "Mute") : ar ? "إلغاء الكتم" : "Unmute"}
                </M3Button>
                <M3Button
                  variant="tonal"
                  disabled={session.audioOnly}
                  icon={cameraOn && !session.audioOnly ? "videocam" : "videocam_off"}
                  onClick={() => setCameraOn((v) => !v)}
                >
                  {cameraOn && !session.audioOnly
                    ? ar
                      ? "إيقاف الكاميرا"
                      : "Camera Off"
                    : ar
                      ? "تشغيل الكاميرا"
                      : "Camera On"}
                </M3Button>
                <M3Button variant="tonal" icon="hearing" onClick={() => void toggleAudioOnly()}>
                  {session.audioOnly
                    ? ar
                      ? "تفعيل الفيديو"
                      : "Enable Video"
                    : ar
                      ? "صوت فقط"
                      : "Audio-Only"}
                </M3Button>
                <M3Button
                  variant="destructive"
                  icon="call_end"
                  onClick={() => setJoinCreds(null)}
                >
                  {ar ? "مغادرة" : "Leave"}
                </M3Button>
              </div>
            </M3Card>

            <M3Card
              variant="outlined"
              className="min-w-0"
              title={ar ? "المحادثة أثناء الاتصال" : "In-Call Chat"}
              aside={<M3Badge tone="neutral">{session.messages.length}</M3Badge>}
            >
              <M3ChatThread
                messages={session.messages}
                onSend={(text) => {
                  void session.sendChatMessage(text).catch((err) => {
                    showToast(humanizeApiError(err, locale).detail);
                  });
                }}
                placeholder={ar ? "اكتب رسالة للمشاركين…" : "Send a message to the room…"}
                sendLabel={ar ? "إرسال" : "Send"}
              />
            </M3Card>
          </div>
        ) : (
          <M3Card variant="outlined" className="mx-auto grid w-full max-w-[720px] gap-4 p-5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h1 className="text-title-lg text-on-surface">
                {ar ? "الانضمام كضيف للاستشارة" : "Join Consultation as Invited Guest"}
              </h1>
              <M3Badge tone="primary">
                {inviteInfo
                  ? participantRoleLabel(inviteInfo.participant_role, locale)
                  : "SCR-006"}
              </M3Badge>
            </div>

            {inspectLoading ? (
              <p className="text-body-md text-on-surface-variant">
                {ar ? "جارٍ التحقق من رابط الدعوة…" : "Verifying temporary invite link…"}
              </p>
            ) : inspectError ? (
              <M3SafetyBanner
                variant="critical"
                title={ar ? "رابط الدعوة غير صالح أو منتهي الصلاحية" : "Invite Unavailable or Expired"}
                description={inspectError}
              />
            ) : (
              <>
                {inviteInfo && (
                  <M3SafetyBanner
                    variant="info"
                    title={
                      ar
                        ? `دعوة من ${inviteInfo.doctor_display_name} · ${inviteInfo.clinic_name}`
                        : `Invited by ${inviteInfo.doctor_display_name} · ${inviteInfo.clinic_name}`
                    }
                    description={
                      ar && inviteInfo.privacy_notice_markdown_ar
                        ? inviteInfo.privacy_notice_markdown_ar
                        : inviteInfo.privacy_notice_markdown
                    }
                  />
                )}

                <M3TextField
                  label={ar ? "اسمك الظاهر في الجلسة" : "Your Display Name"}
                  leadingIcon="person"
                  placeholder={
                    ar ? "مثال: مترجم طبي / مرافق عائلي" : "e.g. Family Caregiver or Interpreter"
                  }
                  value={guestName}
                  onChange={(e) => setGuestName(e.target.value)}
                />

                <div className="grid gap-1 rounded-m3-lg border border-outline-variant bg-surface-container-low px-4 py-2">
                  <M3Switch
                    label={ar ? "الكاميرا مفعّلة" : "Join with camera on"}
                    checked={cameraOn}
                    onChange={setCameraOn}
                  />
                  <M3Switch
                    label={ar ? "الميكروفون مفعّل" : "Join with microphone on"}
                    checked={micOn}
                    onChange={setMicOn}
                  />
                  <M3Checkbox
                    label={
                      ar
                        ? "أوافق على إشعار الخصوصية والسرية لهذه الجلسة فقط"
                        : "I accept the single-session privacy & confidentiality notice"
                    }
                    checked={privacyAccepted}
                    onChange={setPrivacyAccepted}
                  />
                </div>
              </>
            )}

            <div className="flex flex-wrap items-center justify-between gap-2">
              <Link href="/login">
                <M3Button variant="text" icon="arrow_back">
                  {ar ? "تسجيل الدخول بدلاً من ذلك" : "Sign in instead"}
                </M3Button>
              </Link>
              {!inspectError && !inspectLoading && (
                <M3Button
                  variant="filled"
                  icon="videocam"
                  disabled={!guestName.trim() || !privacyAccepted || joining}
                  onClick={() => void handleJoin()}
                >
                  {joining
                    ? ar
                      ? "جارٍ الانضمام…"
                      : "Joining…"
                    : ar
                      ? "انضمام الآن"
                      : "Join Video Room"}
                </M3Button>
              )}
            </div>
          </M3Card>
        )}
      </div>
    </main>
  );
}
