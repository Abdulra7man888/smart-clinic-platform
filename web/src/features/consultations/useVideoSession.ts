"use client";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { apiRequest, type ApiHeadersContext, type AuthTokenResponseDto } from "@/lib/api-client";
import { humanizeApiError } from "@/lib/error-messages";
import { useClinicRealtime, type WsEventEnvelopeDto } from "@/lib/ws-client";
import type { M3ChatMessage } from "@/components/m3";
import type {
  AbortResolutionPolicy,
  ChatMessageDto,
  ConnectionMode,
  InviteParticipantResponseDto,
  LiveKitJoinCredentialsDto,
  ParticipantRole,
  RecordingConsentType,
  VideoSessionDto,
} from "./types";

export interface LiveParticipantSummary {
  participant_id: string;
  participant_role: ParticipantRole;
  display_name: string;
  connection_mode: ConnectionMode;
  status: "Invited" | "Joined" | "Left" | "ModeSwitched";
}

export interface RecordingConsentPrompt {
  consent_type: RecordingConsentType;
  requested_by_role: string;
}

export interface UseVideoSessionOptions {
  sessionId: string;
  accessToken: string | null;
  currentUserId?: string | null;
  currentParticipantId?: string | null;
  locale: "en" | "ar";
  enabled?: boolean;
  skipInitialTokenMint?: boolean;
  initialCredentials?: LiveKitJoinCredentialsDto | null;
  getHeadersCtx: () => ApiHeadersContext;
  onTokenRefreshed?: (resp: AuthTokenResponseDto) => void;
  onSessionTerminated?: (status: "Ended" | "AbortedTechFail", reason?: string | null) => void;
}

function formatChatTime(iso: string): string {
  try {
    return new Date(iso).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  } catch {
    return "";
  }
}

export function useVideoSession({
  sessionId,
  accessToken,
  currentUserId,
  currentParticipantId,
  locale,
  enabled = true,
  skipInitialTokenMint = false,
  initialCredentials = null,
  getHeadersCtx,
  onTokenRefreshed,
  onSessionTerminated,
}: UseVideoSessionOptions) {
  const [credentials, setCredentials] = useState<LiveKitJoinCredentialsDto | null>(
    initialCredentials,
  );
  const [sessionStatus, setSessionStatus] = useState<VideoSessionDto["status"]>("Initializing");
  const [audioOnly, setAudioOnly] = useState(false);
  const [recordingEnabled, setRecordingEnabled] = useState(false);
  const [aiScribeEnabled, setAiScribeEnabled] = useState(false);
  const [patientConsented, setPatientConsented] = useState(false);
  const [doctorConsented, setDoctorConsented] = useState(false);
  const [pendingConsentPrompt, setPendingConsentPrompt] =
    useState<RecordingConsentPrompt | null>(null);
  const [participants, setParticipants] = useState<LiveParticipantSummary[]>([]);
  const [messages, setMessages] = useState<M3ChatMessage[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const seenMsgIdsRef = useRef<Set<string>>(new Set());
  const myParticipantId = credentials?.participant_id ?? currentParticipantId ?? null;
  const myParticipantIdRef = useRef(myParticipantId);
  myParticipantIdRef.current = myParticipantId;
  const getHeadersCtxRef = useRef(getHeadersCtx);
  getHeadersCtxRef.current = getHeadersCtx;
  const onTokenRefreshedRef = useRef(onTokenRefreshed);
  onTokenRefreshedRef.current = onTokenRefreshed;
  const terminatedRef = useRef(onSessionTerminated);
  terminatedRef.current = onSessionTerminated;

  const toUiMessage = useCallback(
    (dto: ChatMessageDto, overrideSender?: string): M3ChatMessage => {
      const pid = myParticipantIdRef.current;
      const outgoing = Boolean(
        (currentUserId && dto.sender_user_id === currentUserId) ||
          (pid && dto.sender_participant_id === pid),
      );
      const fallbackSender = outgoing
        ? locale === "ar"
          ? "أنت"
          : "You"
        : locale === "ar"
          ? "مشارك في الجلسة"
          : "Participant";
      const bodyText =
        dto.body ??
        (dto.attachment_filename ? `📎 ${dto.attachment_filename}` : "");
      return {
        id: dto.id,
        sender: overrideSender ?? fallbackSender,
        body: bodyText,
        time: formatChatTime(dto.sent_at),
        outgoing,
      };
    },
    [currentUserId, locale],
  );

  const refreshLiveKitToken = useCallback(async () => {
    if (!enabled || !accessToken) return null;
    try {
      const res = await apiRequest<LiveKitJoinCredentialsDto>(
        `/video-sessions/${sessionId}/token`,
        {
          method: "POST",
          ctx: getHeadersCtxRef.current(),
          onTokenRefreshed: onTokenRefreshedRef.current,
        },
      );
      myParticipantIdRef.current = res.data.participant_id;
      setCredentials(res.data);
      setSessionStatus((prev) => (prev === "Initializing" ? "Active" : prev));
      setError(null);
      return res.data;
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
      return null;
    }
  }, [accessToken, enabled, locale, sessionId]);

  const loadChatHistory = useCallback(async () => {
    if (!enabled || !accessToken) return;
    try {
      const res = await apiRequest<{ data: ChatMessageDto[] }>(
        `/video-sessions/${sessionId}/chat?limit=50`,
        {
          ctx: getHeadersCtxRef.current(),
          onTokenRefreshed: onTokenRefreshedRef.current,
        },
      );
      // Backend returns newest-first for UUIDv7 keyset pagination; display chronologically.
      const chronological = [...res.data.data].reverse();
      seenMsgIdsRef.current = new Set(chronological.map((m) => m.id));
      setMessages(chronological.map((m) => toUiMessage(m)));
    } catch {
      // Initial chat load errors surface via primary session error banner if token mint also fails.
    }
  }, [accessToken, enabled, sessionId, toUiMessage]);

  useEffect(() => {
    if (!enabled || !accessToken) {
      setLoading(false);
      return;
    }
    let active = true;
    const init = async () => {
      setLoading(true);
      if (!skipInitialTokenMint) {
        await refreshLiveKitToken();
      } else if (initialCredentials) {
        myParticipantIdRef.current = initialCredentials.participant_id;
        setCredentials(initialCredentials);
        setSessionStatus("Active");
      }
      if (!active) return;
      await loadChatHistory();
      if (active) setLoading(false);
    };
    void init();
    return () => {
      active = false;
    };
  }, [accessToken, enabled, initialCredentials, loadChatHistory, refreshLiveKitToken, skipInitialTokenMint]);

  // Automatic <15m LiveKit token refresh 60 seconds prior to expiry (stopped on terminal states)
  useEffect(() => {
    if (
      !enabled ||
      !credentials?.token_expires_at ||
      sessionStatus === "Ended" ||
      sessionStatus === "AbortedTechFail"
    ) {
      return;
    }
    const expiresMs = new Date(credentials.token_expires_at).getTime();
    const delayMs = Math.max(15_000, expiresMs - Date.now() - 60_000);
    const timer = setTimeout(() => {
      void refreshLiveKitToken();
    }, delayMs);
    return () => clearTimeout(timer);
  }, [credentials?.token_expires_at, enabled, refreshLiveKitToken, sessionStatus]);

  const channels = useMemo(
    () => (enabled && sessionId ? [`video_session.${sessionId}`] : []),
    [enabled, sessionId],
  );

  const handleWsEvent = useCallback(
    (ev: WsEventEnvelopeDto) => {
      const p = ev.payload;
      if (ev.event_type === "video_session.state_changed") {
        const nextStatus = String(p.status ?? "") as VideoSessionDto["status"];
        if (nextStatus) {
          setSessionStatus(nextStatus);
          setAudioOnly(nextStatus === "AudioOnlyFallback");
          if (nextStatus === "Ended" || nextStatus === "AbortedTechFail") {
            terminatedRef.current?.(nextStatus, (p.reason as string | null) ?? null);
          }
        }
        return;
      }

      if (ev.event_type === "video_session.participant_updated") {
        const pid = String(p.participant_id ?? "");
        if (!pid) return;
        const summary: LiveParticipantSummary = {
          participant_id: pid,
          participant_role: (p.participant_role as ParticipantRole) ?? "Caregiver",
          display_name: String(p.display_name ?? ""),
          connection_mode: (p.connection_mode as ConnectionMode) ?? "Video",
          status: (p.event_kind as LiveParticipantSummary["status"]) ?? "Joined",
        };
        setParticipants((prev) => {
          const next = prev.filter((item) => item.participant_id !== pid);
          return summary.status === "Left" ? next : [...next, summary];
        });
        return;
      }

      if (ev.event_type === "video_session.recording_consent_requested") {
        setPendingConsentPrompt({
          consent_type: (p.consent_type as RecordingConsentType) ?? "SessionRecording",
          requested_by_role: String(p.requested_by_role ?? "Doctor"),
        });
        return;
      }

      if (ev.event_type === "video_session.recording_state_changed") {
        setRecordingEnabled(Boolean(p.recording_enabled));
        setAiScribeEnabled(Boolean(p.ai_scribe_enabled));
        setPatientConsented(Boolean(p.patient_consented));
        setDoctorConsented(Boolean(p.doctor_consented));
        setPendingConsentPrompt(null);
        return;
      }

      if (ev.event_type === "video_session.chat_message") {
        const id = String(p.id ?? "");
        if (!id || seenMsgIdsRef.current.has(id)) return;
        seenMsgIdsRef.current.add(id);
        const senderPid = (p.sender_participant_id as string | null) ?? null;
        const outgoing = Boolean(myParticipantId && senderPid === myParticipantId);
        const senderName = outgoing
          ? locale === "ar"
            ? "أنت"
            : "You"
          : String(p.sender_display_name ?? (locale === "ar" ? "مشارك" : "Participant"));
        setMessages((prev) => [
          ...prev,
          {
            id,
            sender: senderName,
            body: String(p.body ?? p.attachment_filename ?? ""),
            time: formatChatTime(String(p.sent_at ?? new Date().toISOString())),
            outgoing,
          },
        ]);
      }
    },
    [locale, myParticipantId],
  );

  const { status: wsStatus } = useClinicRealtime({
    accessToken,
    channels,
    enabled: Boolean(enabled && accessToken),
    onEvent: handleWsEvent,
  });

  const switchMode = useCallback(
    async (connection_mode: ConnectionMode, reason?: string) => {
      const res = await apiRequest<VideoSessionDto>(`/video-sessions/${sessionId}/mode`, {
        method: "POST",
        body: { connection_mode, reason },
        ctx: getHeadersCtx(),
        onTokenRefreshed,
      });
      setSessionStatus(res.data.status);
      setAudioOnly(connection_mode === "AudioOnly");
      return res.data;
    },
    [getHeadersCtx, onTokenRefreshed, sessionId],
  );

  const submitRecordingConsent = useCallback(
    async (consent_type: RecordingConsentType, accepted: boolean) => {
      const res = await apiRequest<VideoSessionDto>(
        `/video-sessions/${sessionId}/recording-consent`,
        {
          method: "POST",
          body: { consent_type, accepted },
          ctx: getHeadersCtx(),
          onTokenRefreshed,
        },
      );
      setRecordingEnabled(res.data.recording_enabled);
      setAiScribeEnabled(res.data.ai_scribe_enabled);
      setPatientConsented(Boolean(res.data.patient_recording_consent_id));
      setDoctorConsented(Boolean(res.data.doctor_recording_consent_id));
      setPendingConsentPrompt(null);
      return res.data;
    },
    [getHeadersCtx, onTokenRefreshed, sessionId],
  );

  const sendChatMessage = useCallback(
    async (body: string) => {
      const res = await apiRequest<ChatMessageDto>(`/video-sessions/${sessionId}/chat`, {
        method: "POST",
        body: { message_type: "Text", body },
        ctx: getHeadersCtx(),
        onTokenRefreshed,
      });
      if (!seenMsgIdsRef.current.has(res.data.id)) {
        seenMsgIdsRef.current.add(res.data.id);
        setMessages((prev) => [...prev, toUiMessage(res.data)]);
      }
      return res.data;
    },
    [getHeadersCtx, onTokenRefreshed, sessionId, toUiMessage],
  );

  const inviteParticipant = useCallback(
    async (payload: {
      participant_role: "Specialist" | "Interpreter" | "Caregiver";
      display_name: string;
      invitee_email?: string | null;
      expires_in_minutes?: number;
    }) => {
      const res = await apiRequest<InviteParticipantResponseDto>(
        `/video-sessions/${sessionId}/participants/invite`,
        {
          method: "POST",
          body: payload,
          ctx: getHeadersCtx(),
          onTokenRefreshed,
        },
      );
      return res.data;
    },
    [getHeadersCtx, onTokenRefreshed, sessionId],
  );

  const endSession = useCallback(async () => {
    const res = await apiRequest<VideoSessionDto>(`/video-sessions/${sessionId}/end`, {
      method: "POST",
      ctx: getHeadersCtx(),
      onTokenRefreshed,
    });
    setSessionStatus(res.data.status);
    return res.data;
  }, [getHeadersCtx, onTokenRefreshed, sessionId]);

  const abortIdempotencyKeyRef = useRef<string | null>(null);
  const abortSession = useCallback(
    async (abort_reason: string, resolution_policy: AbortResolutionPolicy) => {
      const base = getHeadersCtxRef.current();
      if (!abortIdempotencyKeyRef.current) {
        abortIdempotencyKeyRef.current = `abort-${sessionId}-${Date.now()}`;
      }
      const res = await apiRequest<VideoSessionDto>(`/video-sessions/${sessionId}/abort`, {
        method: "POST",
        body: { abort_reason, resolution_policy },
        ctx: {
          ...base,
          idempotencyKey: abortIdempotencyKeyRef.current,
        },
        onTokenRefreshed: onTokenRefreshedRef.current,
      });
      setSessionStatus(res.data.status);
      return res.data;
    },
    [sessionId],
  );

  return {
    credentials,
    sessionStatus,
    audioOnly,
    recordingEnabled,
    aiScribeEnabled,
    patientConsented,
    doctorConsented,
    pendingConsentPrompt,
    participants,
    messages,
    loading,
    error,
    wsStatus,
    refreshLiveKitToken,
    switchMode,
    submitRecordingConsent,
    sendChatMessage,
    inviteParticipant,
    endSession,
    abortSession,
  };
}
