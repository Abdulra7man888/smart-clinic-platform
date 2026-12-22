"use client";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  ApiClientError,
  apiRequest,
  type ApiHeadersContext,
  type AuthTokenResponseDto,
} from "@/lib/api-client";
import { humanizeApiError } from "@/lib/error-messages";
import { useClinicRealtime, type WsEventEnvelopeDto } from "@/lib/ws-client";
import type { M3ChatMessage } from "@/components/m3";
import type { FollowUpMessageDto, FollowUpMessagesResponseDto } from "./asyncTypes";

export interface UseFollowUpThreadOptions {
  encounterId: string | null;
  accessToken: string | null;
  currentUserId: string | null;
  viewerRole: "Patient" | "Doctor";
  locale: "en" | "ar";
  enabled?: boolean;
  getHeadersCtx: () => ApiHeadersContext;
  onTokenRefreshed?: (resp: AuthTokenResponseDto) => void;
  onReadMarked?: (encounterId: string) => void;
}

function formatMessageTime(iso: string): string {
  try {
    return new Date(iso).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  } catch {
    return "";
  }
}

export function useFollowUpThread({
  encounterId,
  accessToken,
  currentUserId,
  viewerRole,
  locale,
  enabled = true,
  getHeadersCtx,
  onTokenRefreshed,
  onReadMarked,
}: UseFollowUpThreadOptions) {
  const [messages, setMessages] = useState<M3ChatMessage[]>([]);
  const [remainingPatientMessages, setRemainingPatientMessages] = useState<number>(10);
  const [expiresAt, setExpiresAt] = useState<string | null>(null);
  const [lastReadReceiptAt, setLastReadReceiptAt] = useState<string | null>(null);
  const [loading, setLoading] = useState<boolean>(false);
  const [sending, setSending] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);

  const seenIdsRef = useRef<Set<string>>(new Set());
  const getHeadersCtxRef = useRef(getHeadersCtx);
  getHeadersCtxRef.current = getHeadersCtx;
  const onTokenRefreshedRef = useRef(onTokenRefreshed);
  onTokenRefreshedRef.current = onTokenRefreshed;
  const onReadMarkedRef = useRef(onReadMarked);
  onReadMarkedRef.current = onReadMarked;

  const toUiMessage = useCallback(
    (dto: FollowUpMessageDto): M3ChatMessage => {
      const outgoing = Boolean(
        (currentUserId && dto.sender_user_id === currentUserId) ||
          dto.sender_role === viewerRole,
      );
      const sender = outgoing
        ? locale === "ar"
          ? "أنت"
          : "You"
        : dto.sender_role === "Doctor"
          ? locale === "ar"
            ? "الطبيب"
            : "Doctor"
          : locale === "ar"
            ? "المريض"
            : "Patient";
      return {
        id: dto.id,
        sender,
        body: dto.body,
        time: formatMessageTime(dto.sent_at),
        outgoing,
      };
    },
    [currentUserId, locale, viewerRole],
  );

  const markRead = useCallback(async () => {
    if (!enabled || !accessToken || !encounterId) return;
    try {
      await apiRequest(`/encounters/${encounterId}/follow-up-messages/read`, {
        method: "POST",
        ctx: getHeadersCtxRef.current(),
        onTokenRefreshed: onTokenRefreshedRef.current,
      });
      onReadMarkedRef.current?.(encounterId);
    } catch {
      // Non-blocking read receipt best-effort
    }
  }, [accessToken, enabled, encounterId]);

  const reload = useCallback(async () => {
    if (!enabled || !accessToken || !encounterId) {
      setMessages([]);
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const res = await apiRequest<FollowUpMessagesResponseDto>(
        `/encounters/${encounterId}/follow-up-messages?limit=50`,
        {
          ctx: getHeadersCtxRef.current(),
          onTokenRefreshed: onTokenRefreshedRef.current,
        },
      );
      const chronological = [...res.data.data].reverse();
      seenIdsRef.current = new Set(chronological.map((m) => m.id));
      setMessages(chronological.map(toUiMessage));
      setRemainingPatientMessages(res.data.remaining_patient_messages);
      setExpiresAt(res.data.expires_at);
      void markRead();
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, enabled, encounterId, locale, markRead, toUiMessage]);

  useEffect(() => {
    void reload();
  }, [reload]);

  const channels = useMemo(
    () => (enabled && encounterId ? [`follow_up.${encounterId}`] : []),
    [enabled, encounterId],
  );

  const handleWsEvent = useCallback(
    (ev: WsEventEnvelopeDto) => {
      const p = ev.payload;
      if (ev.event_type === "follow_up.message") {
        const id = String(p.id ?? "");
        if (!id) return;
        if (typeof p.remaining_patient_messages === "number") {
          setRemainingPatientMessages(p.remaining_patient_messages);
        }
        if (typeof p.expires_at === "string" || p.expires_at === null) {
          setExpiresAt(p.expires_at as string | null);
        }
        if (seenIdsRef.current.has(id)) return;
        seenIdsRef.current.add(id);
        const dto: FollowUpMessageDto = {
          id,
          encounter_id: String(p.encounter_id ?? encounterId ?? ""),
          sender_user_id: String(p.sender_user_id ?? ""),
          sender_role: (p.sender_role as FollowUpMessageDto["sender_role"]) ?? "Patient",
          body: String(p.body ?? ""),
          attachment_download_url: (p.attachment_download_url as string | null) ?? null,
          read_at: null,
          sent_at: String(p.sent_at ?? new Date().toISOString()),
        };
        setMessages((prev) => [...prev, toUiMessage(dto)]);
        if (dto.sender_role !== viewerRole) {
          void markRead();
        }
        return;
      }

      if (ev.event_type === "follow_up.read_receipt") {
        const readAt = typeof p.read_at === "string" ? p.read_at : new Date().toISOString();
        setLastReadReceiptAt(readAt);
      }
    },
    [encounterId, markRead, toUiMessage, viewerRole],
  );

  const { status: wsStatus } = useClinicRealtime({
    accessToken,
    channels,
    enabled: Boolean(enabled && accessToken && encounterId),
    onEvent: handleWsEvent,
  });

  const sendMessage = useCallback(
    async (body: string) => {
      if (!encounterId) return null;
      setSending(true);
      try {
        const res = await apiRequest<FollowUpMessageDto>(
          `/encounters/${encounterId}/follow-up-messages`,
          {
            method: "POST",
            body: { body },
            ctx: getHeadersCtxRef.current(),
            onTokenRefreshed: onTokenRefreshedRef.current,
          },
        );
        if (!seenIdsRef.current.has(res.data.id)) {
          seenIdsRef.current.add(res.data.id);
          setMessages((prev) => [...prev, toUiMessage(res.data)]);
        }
        if (viewerRole === "Patient") {
          setRemainingPatientMessages((prev) => Math.max(0, prev - 1));
        }
        setError(null);
        return res.data;
      } catch (err) {
        if (err instanceof ApiClientError && err.problem.status === 422) {
          void reload();
        }
        throw err;
      } finally {
        setSending(false);
      }
    },
    [encounterId, reload, toUiMessage, viewerRole],
  );

  const isExpired = Boolean(expiresAt && new Date(expiresAt).getTime() <= Date.now());
  const isLimitReached = viewerRole === "Patient" && remainingPatientMessages <= 0;

  return {
    messages,
    remainingPatientMessages,
    expiresAt,
    lastReadReceiptAt,
    isExpired,
    isLimitReached,
    loading,
    sending,
    error,
    wsStatus,
    reload,
    sendMessage,
    markRead,
  };
}
