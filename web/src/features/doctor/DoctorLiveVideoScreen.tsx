"use client";

import React, { useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  M3ActionMenu,
  M3Badge,
  M3Button,
  M3Card,
  M3ChatThread,
  M3Dialog,
  M3SafetyBanner,
  M3Select,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { useAuth } from "@/lib/auth-context";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import {
  participantRoleLabel,
  videoSessionStatusLabel,
  type AbortResolutionPolicy,
} from "@/features/consultations/types";
import { useVideoSession } from "@/features/consultations/useVideoSession";
import { AiScribePanel } from "./AiScribePanel";

const L = (locale: "en" | "ar", en: string, ar: string) => (locale === "ar" ? ar : en);

/**
 * SCR-031 — Doctor Live Video Split-Workspace (`/doctor/video/[sessionId]`).
 * Wired to live LiveKit token minting (`POST /video-sessions/{id}/token`), Audio-Only fallback,
 * two-party Recording / AI Scribe consent, multi-party Guest Invite generation
 * (`POST /video-sessions/{id}/participants/invite`), encrypted in-call chat, clean End Call
 * (`POST /video-sessions/{id}/end`), and idempotent Tech-Failure Abort (`POST /video-sessions/{id}/abort`).
 */
export function DoctorLiveVideoScreen({ sessionId }: { sessionId: string }) {
  const { locale } = useI18n();
  const { accessToken, user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } =
    useAuth();
  const { showToast } = useToast();
  const router = useRouter();

  const [muted, setMuted] = useState(false);
  const [camera, setCamera] = useState(true);
  const [assessment, setAssessment] = useState("");
  const [busyAction, setBusyAction] = useState(false);

  // Multi-party guest invite dialog state
  const [inviteOpen, setInviteOpen] = useState(false);
  const [inviteRole, setInviteRole] = useState<"Specialist" | "Interpreter" | "Caregiver">(
    "Interpreter",
  );
  const [inviteName, setInviteName] = useState("");
  const [inviteEmail, setInviteEmail] = useState("");
  const [generatedInviteUrl, setGeneratedInviteUrl] = useState<string | null>(null);

  // End & Abort confirmation dialogs
  const [endConfirmOpen, setEndConfirmOpen] = useState(false);
  const [abortDialogOpen, setAbortDialogOpen] = useState(false);
  const [abortReason, setAbortReason] = useState("");
  const [abortPolicy, setAbortPolicy] = useState<AbortResolutionPolicy>("AutoRefund");

  const session = useVideoSession({
    sessionId,
    accessToken,
    currentUserId: user?.id ?? null,
    locale,
    enabled: !isHydrating && Boolean(accessToken && activeClinicId),
    getHeadersCtx: headersCtx,
    onTokenRefreshed: applyAuthResponse,
  });

  const handleToggleAudioOnly = async () => {
    setBusyAction(true);
    const nextMode = session.audioOnly ? "Video" : "AudioOnly";
    try {
      await session.switchMode(nextMode, "Doctor switched session mode");
      if (nextMode === "AudioOnly") setCamera(false);
      showToast(
        nextMode === "AudioOnly"
          ? L(locale, "Switched call to Audio-Only fallback", "تم تحويل المكالمة إلى الصوت فقط")
          : L(locale, "Switched call back to Video", "تمت العودة إلى البث المرئي"),
      );
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusyAction(false);
    }
  };

  const handleToggleRecordingConsent = async () => {
    setBusyAction(true);
    const nextAccept = !session.doctorConsented;
    try {
      const updated = await session.submitRecordingConsent("SessionRecording", nextAccept);
      showToast(
        updated.recording_enabled
          ? L(locale, "Two-party recording consent active", "تم تفعيل التسجيل بموافقة الطرفين")
          : nextAccept
            ? L(locale, "Doctor consent saved; awaiting patient approval", "تم حفظ موافقة الطبيب وبانتظار موافقة المريض")
            : L(locale, "Recording paused / consent withdrawn", "تم إيقاف التسجيل وسحب الموافقة"),
      );
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusyAction(false);
    }
  };

  const handleCreateInvite = async () => {
    if (!inviteName.trim()) return;
    setBusyAction(true);
    try {
      const resp = await session.inviteParticipant({
        participant_role: inviteRole,
        display_name: inviteName.trim(),
        invitee_email: inviteEmail.trim() || null,
        expires_in_minutes: 30,
      });
      setGeneratedInviteUrl(resp.invite_url);
      showToast(L(locale, "Scoped guest invite link created", "تم إنشاء رابط دعوة مؤقت للضيف"));
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusyAction(false);
    }
  };

  const handleEndSession = async () => {
    setBusyAction(true);
    try {
      await session.endSession();
      setEndConfirmOpen(false);
      showToast(L(locale, "Video session ended cleanly", "تم إنهاء الجلسة المرئية بنجاح"));
      router.push(`/doctor/notes/${sessionId}`);
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusyAction(false);
    }
  };

  const handleAbortSession = async () => {
    if (abortReason.trim().length < 5) return;
    setBusyAction(true);
    try {
      await session.abortSession(abortReason.trim(), abortPolicy);
      setAbortDialogOpen(false);
      showToast(
        L(
          locale,
          "Session aborted due to connection failure; resolution queued",
          "تم إنهاء الجلسة بسبب عطل تقني وتطبيق سياسة المعالجة",
        ),
      );
      router.push("/doctor/waiting-room");
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusyAction(false);
    }
  };

  return (
    <M3AppShell
      title={L(locale, "Live Consultation", "الاستشارة المباشرة")}
      activePath="/doctor/waiting-room"
    >
      <div className="grid min-w-0 gap-4 @min-[920px]:grid-cols-[minmax(0,1.7fr)_minmax(0,1fr)]">
        <section className="grid min-w-0 gap-4 rounded-m3-lg bg-inverse-surface p-6 text-inverse-on-surface">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2">
              <M3Badge tone={session.recordingEnabled ? "error" : "primary"}>
                {session.recordingEnabled
                  ? L(locale, "Recording Consent Active", "التسجيل مفعّل بموافقة الطرفين")
                  : videoSessionStatusLabel(session.sessionStatus, locale)}
              </M3Badge>
              <M3Badge tone={session.wsStatus === "connected" ? "success" : "neutral"}>
                {session.wsStatus === "connected"
                  ? L(locale, "Live", "مباشر")
                  : L(locale, "Syncing", "مزامنة")}
              </M3Badge>
            </div>
            <div className="flex items-center gap-2">
              <span className="truncate text-label-md opacity-80">
                {session.credentials?.livekit_room_name ?? `Session #${sessionId.slice(0, 8)}`}
              </span>
              <M3ActionMenu
                ariaLabel={L(locale, "Session actions", "خيارات الجلسة")}
                items={[
                  {
                    id: "invite",
                    label: L(locale, "Invite Guest / Interpreter", "دعوة ضيف أو مترجم"),
                    icon: "person",
                    onClick: () => {
                      setGeneratedInviteUrl(null);
                      setInviteOpen(true);
                    },
                  },
                  {
                    id: "audio",
                    label: session.audioOnly
                      ? L(locale, "Switch to Video", "التبديل إلى الفيديو")
                      : L(locale, "Audio-Only Fallback", "التبديل إلى الصوت فقط"),
                    icon: "hearing",
                    onClick: () => void handleToggleAudioOnly(),
                  },
                  {
                    id: "abort",
                    label: L(locale, "Abort (Technical Failure)", "إنهاء بسبب عطل تقني"),
                    icon: "warning",
                    danger: true,
                    onClick: () => setAbortDialogOpen(true),
                  },
                ]}
              />
            </div>
          </div>

          {session.error && (
            <M3SafetyBanner
              variant="critical"
              title={L(locale, "Media Session Alert", "تنبيه جلسة البث")}
              description={session.error}
            />
          )}

          <div className="grid min-h-64 place-items-center gap-3 py-6 text-center">
            <span className="grid size-20 place-items-center rounded-m3-full bg-primary-container text-title-lg text-on-primary-container">
              {session.audioOnly ? "AU" : "HD"}
            </span>
            <h2 className="text-title-lg">
              {session.loading
                ? L(locale, "Joining Encrypted LiveKit Room…", "جارٍ الاتصال بغرفة البث المشفّرة…")
                : L(locale, "Encrypted Clinician Stage", "منصة الاستشارة السريرية المشفّرة")}
            </h2>
            <p className="text-body-sm opacity-80">
              {session.doctorConsented && !session.recordingEnabled
                ? L(
                    locale,
                    "Doctor recording consent active — waiting for patient consent.",
                    "موافقة الطبيب مسجلة — بانتظار موافقة المريض.",
                  )
                : L(
                    locale,
                    "DTLS-SRTP media channel secured · Short-lived <=15m token active.",
                    "قناة البث مشفّرة بالكامل · رمز الجلسة المؤقت نشط.",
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
                : L(locale, "Camera Off", "متوقفة")}
            </M3Button>
            <M3Button
              variant="tonal"
              icon="record"
              disabled={busyAction}
              onClick={() => void handleToggleRecordingConsent()}
            >
              {session.doctorConsented
                ? L(locale, "Stop Recording", "إيقاف التسجيل")
                : L(locale, "Record", "تسجيل")}
            </M3Button>
            <M3Button
              variant="tonal"
              icon="person"
              onClick={() => {
                setGeneratedInviteUrl(null);
                setInviteOpen(true);
              }}
            >
              {L(locale, "Invite Guest", "دعوة ضيف")}
            </M3Button>
            <M3Button
              variant="destructive"
              icon="call_end"
              disabled={busyAction}
              onClick={() => setEndConfirmOpen(true)}
            >
              {L(locale, "End & Sign Note", "إنهاء وتوقيع")}
            </M3Button>
          </div>
        </section>

        <div className="grid min-w-0 content-start gap-4">
          <M3Card
            variant="outlined"
            className="min-w-0"
            title={L(locale, "In-Call Chat", "المحادثة أثناء الاتصال")}
            aside={<M3Badge tone="primary">{session.messages.length}</M3Badge>}
          >
            <M3ChatThread
              messages={session.messages}
              onSend={(text) => {
                void session.sendChatMessage(text).catch((err) => {
                  showToast(humanizeApiError(err, locale).detail);
                });
              }}
              placeholder={L(locale, "Send encrypted message…", "أرسل رسالة مشفّرة…")}
              sendLabel={L(locale, "Send", "إرسال")}
            />
          </M3Card>

          <M3Card
            variant="outlined"
            className="min-w-0"
            title={L(locale, "Live Visit Notes", "ملاحظات الزيارة المباشرة")}
          >
            <div className="grid gap-3">
              <M3TextField
                label={L(locale, "Clinical Assessment", "التقييم السريري")}
                value={assessment}
                onChange={(e) => setAssessment(e.target.value)}
                placeholder={L(
                  locale,
                  "Capture working clinical impressions during the call…",
                  "سجّل الانطباع السريري أثناء الاستشارة…",
                )}
              />
              <div className="flex flex-wrap gap-2">
                <Link href={`/doctor/notes/${sessionId}`}>
                  <M3Button variant="filled">
                    {L(locale, "Open Full Note", "فتح الملاحظة الكاملة")}
                  </M3Button>
                </Link>
                <Link href="/doctor/prescriptions">
                  <M3Button variant="tonal" icon="medication">
                    {L(locale, "Write Prescription", "كتابة وصفة")}
                  </M3Button>
                </Link>
              </div>
            </div>
          </M3Card>

          <AiScribePanel
            sessionId={sessionId}
            onApplyDraft={(draftText) =>
              setAssessment((prev) => (prev.trim() ? `${prev}\n${draftText}` : draftText))
            }
          />
        </div>
      </div>

      {/* Multi-Party Guest Invite Dialog */}
      <M3Dialog
        open={inviteOpen}
        onClose={() => setInviteOpen(false)}
        icon="person"
        title={L(locale, "Invite Multi-Party Guest", "دعوة مشارك ضيف للجلسة")}
        confirmLabel={
          generatedInviteUrl
            ? L(locale, "Copy Invite Link", "نسخ رابط الدعوة")
            : L(locale, "Generate Link", "إنشاء رابط الدعوة")
        }
        cancelLabel={L(locale, "Close", "إغلاق")}
        onConfirm={() => {
          if (generatedInviteUrl) {
            void navigator.clipboard?.writeText(generatedInviteUrl);
            showToast(L(locale, "Invite link copied", "تم نسخ رابط الدعوة"));
            setInviteOpen(false);
          } else {
            void handleCreateInvite();
          }
        }}
      >
        <div className="grid gap-3">
          {generatedInviteUrl ? (
            <M3SafetyBanner
              variant="info"
              title={L(locale, "Scoped 30-Minute Invite Ready", "رابط الدعوة المؤقت جاهز (٣٠ دقيقة)")}
              description={generatedInviteUrl}
            />
          ) : (
            <>
              <M3Select
                label={L(locale, "Guest Role", "صفة الضيف")}
                value={inviteRole}
                onChange={(e) =>
                  setInviteRole(e.target.value as "Specialist" | "Interpreter" | "Caregiver")
                }
              >
                <option value="Interpreter">
                  {L(locale, "Medical Interpreter", "مترجم طبي")}
                </option>
                <option value="Caregiver">
                  {L(locale, "Family Caregiver", "مرافق عائلي")}
                </option>
                <option value="Specialist">
                  {L(locale, "Consulting Specialist", "طبيب استشاري مشارك")}
                </option>
              </M3Select>
              <M3TextField
                label={L(locale, "Guest Display Name", "اسم الضيف")}
                value={inviteName}
                onChange={(e) => setInviteName(e.target.value)}
                placeholder={L(locale, "e.g. Nadia (Interpreter)", "مثال: نادية (مترجمة طبية)")}
              />
              <M3TextField
                label={L(locale, "Guest Email (Optional)", "البريد الإلكتروني للضيف (اختياري)")}
                value={inviteEmail}
                onChange={(e) => setInviteEmail(e.target.value)}
                placeholder="guest@example.com"
              />
            </>
          )}
        </div>
      </M3Dialog>

      {/* End Call Confirmation */}
      <M3Dialog
        open={endConfirmOpen}
        onClose={() => setEndConfirmOpen(false)}
        icon="call_end"
        destructive
        title={L(locale, "End Live Video Session?", "إنهاء الاستشارة المرئية؟")}
        confirmLabel={L(locale, "End & Open Visit Note", "إنهاء وفتح الملاحظة")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() => void handleEndSession()}
      >
        <p>
          {L(
            locale,
            "Ending the call disconnects all active participants and revokes session media tokens.",
            "سيؤدي إنهاء المكالمة إلى فصل جميع المشاركين وإلغاء رموز البث النشطة.",
          )}
        </p>
      </M3Dialog>

      {/* Technical Failure Abort Confirmation */}
      <M3Dialog
        open={abortDialogOpen}
        onClose={() => setAbortDialogOpen(false)}
        icon="warning"
        destructive
        title={L(locale, "Abort Call (Technical Failure)?", "إنهاء المكالمة بسبب عطل تقني؟")}
        confirmLabel={L(locale, "Confirm Abort", "تأكيد الإنهاء")}
        cancelLabel={L(locale, "Cancel", "إلغاء")}
        onConfirm={() => void handleAbortSession()}
      >
        <div className="grid gap-3">
          <M3TextField
            label={L(locale, "Technical Failure Reason", "سبب العطل التقني")}
            value={abortReason}
            onChange={(e) => setAbortReason(e.target.value)}
            placeholder={L(
              locale,
              "e.g. Unrecoverable patient audio/network drop",
              "مثال: انقطاع متكرر في الشبكة وتعذر إعادة الاتصال",
            )}
          />
          <M3Select
            label={L(locale, "Patient Resolution Policy", "سياسة معالجة المريض")}
            value={abortPolicy}
            onChange={(e) => setAbortPolicy(e.target.value as AbortResolutionPolicy)}
          >
            <option value="AutoRefund">
              {L(locale, "Automatic Full Refund", "استرداد تلقائي كامل")}
            </option>
            <option value="PriorityReschedule">
              {L(locale, "Priority Free Reschedule", "إعادة جدولة مجانية بأولوية")}
            </option>
          </M3Select>
        </div>
      </M3Dialog>
    </M3AppShell>
  );
}
