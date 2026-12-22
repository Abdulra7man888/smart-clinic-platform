"use client";

import React, { useCallback, useEffect, useMemo, useState } from "react";
import { useRouter } from "next/navigation";
import {
  M3Badge,
  M3Button,
  M3Card,
  M3Dialog,
  M3Row,
  M3SafetyBanner,
  M3StatusBadge,
  M3Switch,
} from "@/components/m3";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import { useClinicRealtime, type WsEventEnvelopeDto } from "@/lib/ws-client";
import type { AppointmentDto } from "@/features/scheduling";
import {
  waitingRoomStatusLabel,
  type WaitingRoomEntryDto,
  type WaitingRoomStatus,
} from "@/features/consultations/types";
import { L, PatientShell } from "./patient-shared";

export function PatientWaitingRoomScreen({ appointmentId }: { appointmentId: string }) {
  const { locale } = useI18n();
  const { accessToken, user, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { showToast } = useToast();
  const router = useRouter();

  const [appointment, setAppointment] = useState<AppointmentDto | null>(null);
  const [entry, setEntry] = useState<WaitingRoomEntryDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [admittedRoom, setAdmittedRoom] = useState<string | null>(null);
  const [admittedVideoSessionId, setAdmittedVideoSessionId] = useState<string | null>(null);
  const [leaveOpen, setLeaveOpen] = useState(false);

  const [cameraOk, setCameraOk] = useState(true);
  const [micOk, setMicOk] = useState(true);
  const [audioOnly, setAudioOnly] = useState(false);

  const loadState = useCallback(async () => {
    if (!user || !appointmentId) return;
    setLoading(true);
    setError(null);
    try {
      const ctx = headersCtx();
      const apptRes = await apiRequest<AppointmentDto>(`/appointments/${appointmentId}`, {
        ctx,
        onTokenRefreshed: applyAuthResponse,
      });
      setAppointment(apptRes.data);

      try {
        const wrRes = await apiRequest<WaitingRoomEntryDto>(
          `/appointments/${appointmentId}/waiting-room`,
          { ctx, onTokenRefreshed: applyAuthResponse },
        );
        setEntry(wrRes.data);
        setCameraOk(
          Boolean(wrRes.data.device_check_details?.camera_ok ?? wrRes.data.device_check_passed),
        );
        setMicOk(
          Boolean(wrRes.data.device_check_details?.mic_ok ?? wrRes.data.device_check_passed),
        );
        setAudioOnly(Boolean(wrRes.data.device_check_details?.audio_only_fallback ?? false));
      } catch (wrErr) {
        if (wrErr instanceof ApiClientError && wrErr.problem.status === 404) {
          setEntry(null);
        } else {
          throw wrErr;
        }
      }
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [appointmentId, applyAuthResponse, headersCtx, locale, user]);

  useEffect(() => {
    if (!isHydrating && user) void loadState();
  }, [isHydrating, loadState, user]);

  const channels = useMemo(
    () => (appointmentId ? [`waiting_room.${appointmentId}`] : []),
    [appointmentId],
  );

  const handleRealtimeEvent = useCallback(
    (ev: WsEventEnvelopeDto) => {
      const payload = ev.payload;
      if (ev.event_type === "waiting_room.queue_updated") {
        setEntry((prev) =>
          prev
            ? {
                ...prev,
                status: (payload.status as WaitingRoomStatus) ?? prev.status,
                queue_position:
                  payload.queue_position !== undefined
                    ? (payload.queue_position as number | null)
                    : prev.queue_position,
                estimated_wait_minutes:
                  payload.estimated_wait_minutes !== undefined
                    ? (payload.estimated_wait_minutes as number | null)
                    : prev.estimated_wait_minutes,
              }
            : prev,
        );
      } else if (ev.event_type === "waiting_room.triage_readiness_updated") {
        setEntry((prev) =>
          prev
            ? {
                ...prev,
                status: (payload.status as WaitingRoomStatus) ?? prev.status,
                triage_ready_at:
                  (payload.triage_ready_at as string | null) ?? prev.triage_ready_at,
              }
            : prev,
        );
        if (payload.status === "ReadyForDoctor") {
          showToast(
            L(
              locale,
              "Nurse marked you ready — your doctor will admit you shortly.",
              "أكدت الممرضة جاهزيتك — سيدخلك الطبيب قريبًا.",
            ),
          );
        }
      } else if (ev.event_type === "waiting_room.patient_admitted") {
        const videoSessionId = payload.video_session_id as string | null;
        const visitType = String(payload.visit_type ?? "");
        const roomNumber = payload.room_number as string | null;
        setAdmittedVideoSessionId(videoSessionId);
        setEntry((prev) =>
          prev
            ? { ...prev, status: "Admitted", admitted_at: String(payload.admitted_at ?? "") }
            : prev,
        );
        if (visitType === "InPerson") {
          setAdmittedRoom(roomNumber ?? L(locale, "Exam Room", "غرفة الفحص"));
          showToast(
            L(
              locale,
              `You have been admitted — please proceed to ${roomNumber ? `Room ${roomNumber}` : "your exam room"}.`,
              `تم إدخالك — يرجى التوجه إلى ${roomNumber ? `الغرفة ${roomNumber}` : "غرفة الفحص"}.`,
            ),
          );
        } else {
          showToast(
            L(
              locale,
              "Your doctor admitted you — joining live consultation…",
              "أدخلك الطبيب — جارٍ الانضمام للاستشارة المباشرة…",
            ),
          );
          router.push(`/patient/video/${videoSessionId ?? appointmentId}`);
        }
      } else if (ev.event_type === "waiting_room.entry_closed") {
        const finalStatus = String(payload.final_status ?? "LeftQueue") as WaitingRoomStatus;
        setEntry((prev) => (prev ? { ...prev, status: finalStatus } : prev));
      }
    },
    [appointmentId, locale, router, showToast],
  );

  const { status: wsStatus } = useClinicRealtime({
    accessToken,
    channels,
    enabled: Boolean(user && appointmentId),
    onEvent: handleRealtimeEvent,
  });

  const handleCheckIn = async () => {
    setBusy(true);
    setError(null);
    try {
      const devicePassed = audioOnly ? micOk : cameraOk && micOk;
      const res = await apiRequest<WaitingRoomEntryDto>(`/appointments/${appointmentId}/check-in`, {
        method: "POST",
        body: {
          device_check_passed: devicePassed,
          device_check_details: {
            camera_ok: cameraOk && !audioOnly,
            mic_ok: micOk,
            audio_only_fallback: audioOnly,
          },
        },
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      setEntry(res.data);
      showToast(L(locale, "Checked in to the waiting room", "تم تسجيل دخولك لغرفة الانتظار"));
    } catch (err) {
      const msg = humanizeApiError(err, locale).detail;
      setError(msg);
      showToast(msg);
    } finally {
      setBusy(false);
    }
  };

  const handleLeaveQueue = async () => {
    setBusy(true);
    try {
      const res = await apiRequest<WaitingRoomEntryDto>(
        `/appointments/${appointmentId}/waiting-room/leave`,
        {
          method: "POST",
          ctx: headersCtx(),
          onTokenRefreshed: applyAuthResponse,
        },
      );
      setEntry(res.data);
      setLeaveOpen(false);
      showToast(L(locale, "You have left the waiting room queue", "تمت مغادرة قائمة الانتظار"));
      router.push("/patient/appointments");
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const currentStatus =
    entry?.status ?? (appointment?.status === "Scheduled" ? "Scheduled" : "Waiting");
  const isActiveInQueue =
    entry !== null &&
    ["Waiting", "TriageInProgress", "DeviceIssue", "ReadyForDoctor"].includes(entry.status);
  const waitText =
    entry?.estimated_wait_minutes != null
      ? L(
          locale,
          `Estimated wait: ~${entry.estimated_wait_minutes} min${entry.queue_position ? ` · Position #${entry.queue_position} in queue` : ""}`,
          `الانتظار المتوقع: ~${entry.estimated_wait_minutes} دقيقة${entry.queue_position ? ` · رقم ${entry.queue_position} في القائمة` : ""}`,
        )
      : L(
          locale,
          "Check in below to join your doctor's queue",
          "سجّل الدخول أدناه للانضمام لقائمة الطبيب",
        );

  return (
    <PatientShell
      activePath="/patient/appointments"
      title={L(locale, "Virtual Waiting Room", "غرفة الانتظار الافتراضية")}
    >
      <div className="grid gap-5 @min-[760px]:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
        <M3Card
          variant="outlined"
          title={
            appointment
              ? `${appointment.appointment_number} · ${appointment.visit_type}`
              : L(locale, "Ready for Your Video Visit", "جاهز للاستشارة المرئية")
          }
          aside={
            <div className="flex flex-wrap items-center gap-2">
              <M3Badge tone={wsStatus === "connected" ? "success" : "neutral"}>
                {wsStatus === "connected"
                  ? L(locale, "Live", "مباشر")
                  : L(locale, "Syncing", "مزامنة")}
              </M3Badge>
              <M3StatusBadge
                status={entry ? waitingRoomStatusLabel(entry.status, locale) : currentStatus}
                locale={locale}
              />
            </div>
          }
        >
          <div className="grid gap-3">
            {error && (
              <M3SafetyBanner
                variant="critical"
                title={L(locale, "Unable to sync waiting room", "تعذر مزامنة غرفة الانتظار")}
                description={error}
              />
            )}
            {admittedRoom && (
              <M3SafetyBanner
                variant="info"
                title={L(
                  locale,
                  `Admitted to Room ${admittedRoom}`,
                  `تم الإدخال إلى الغرفة ${admittedRoom}`,
                )}
                description={L(
                  locale,
                  "Your doctor is ready to see you now.",
                  "طبيبك جاهز لاستقبالك الآن.",
                )}
              />
            )}
            <M3Row
              icon="stethoscope"
              title={
                loading
                  ? L(locale, "Loading visit details…", "جارٍ تحميل تفاصيل الموعد…")
                  : entry?.status === "ReadyForDoctor"
                    ? L(
                        locale,
                        "Nurse Verified · Ready for Doctor",
                        "تم التحقق من التمريض · جاهز للطبيب",
                      )
                    : L(locale, "Waiting Room Queue Status", "حالة قائمة الانتظار")
              }
              detail={waitText}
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
              {!entry ? (
                <M3Button
                  variant="filled"
                  icon="videocam"
                  disabled={busy || loading}
                  onClick={() => void handleCheckIn()}
                >
                  {L(locale, "Check In to Waiting Room", "تسجيل الدخول لغرفة الانتظار")}
                </M3Button>
              ) : entry.status === "Admitted" ? (
                <M3Button
                  variant="filled"
                  icon="videocam"
                  onClick={() => router.push(`/patient/video/${admittedVideoSessionId ?? appointmentId}`)}
                >
                  {L(locale, "Enter Live Consultation", "دخول الاستشارة المباشرة")}
                </M3Button>
              ) : (
                <M3Button
                  variant="tonal"
                  icon="videocam"
                  disabled={busy}
                  onClick={() => void handleCheckIn()}
                >
                  {L(locale, "Update Device Check", "تحديث فحص الجهاز")}
                </M3Button>
              )}
              <M3Button
                variant="outlined"
                onClick={() => router.push(`/patient/appointments/${appointmentId}/triage`)}
              >
                {L(locale, "Update Pre-Visit Symptoms", "تحديث أعراض الفرز")}
              </M3Button>
              {isActiveInQueue && (
                <M3Button variant="destructive" disabled={busy} onClick={() => setLeaveOpen(true)}>
                  {L(locale, "Leave Queue", "مغادرة القائمة")}
                </M3Button>
              )}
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
              <li>
                • {L(locale, "Keep your current medications nearby", "أحضر قائمة أدويتك الحالية")}
              </li>
              <li>
                • {L(locale, "Choose a quiet, well-lit space", "اختر مكانًا هادئًا ومضاءً جيدًا")}
              </li>
              <li>
                •{" "}
                {L(
                  locale,
                  "Pre-visit triage synced with doctor",
                  "تمت مزامنة نموذج الفرز مع الطبيب",
                )}
              </li>
            </ul>
          </M3Card>
        </aside>
      </div>

      <M3Dialog
        open={leaveOpen}
        onClose={() => setLeaveOpen(false)}
        icon="warning"
        destructive
        title={L(locale, "Leave Waiting Room?", "مغادرة غرفة الانتظار؟")}
        confirmLabel={L(locale, "Leave Queue", "تأكيد المغادرة")}
        cancelLabel={L(locale, "Stay in Queue", "البقاء في القائمة")}
        onConfirm={() => void handleLeaveQueue()}
      >
        <p>
          {L(
            locale,
            "Leaving the waiting room will cancel your checked-in visit slot and notify the clinic.",
            "ستؤدي مغادرة غرفة الانتظار إلى إلغاء الموعد المسجّل وإبلاغ العيادة.",
          )}
        </p>
      </M3Dialog>
    </PatientShell>
  );
}
