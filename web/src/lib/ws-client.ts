"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import { PUBLIC_API_BASE_URL } from "./api-client";

export type RealtimeConnectionStatus = "connecting" | "connected" | "reconnecting" | "offline";

export interface WsEventEnvelopeDto<TPayload = Record<string, unknown>> {
  event_id: string;
  event_type: string;
  timestamp: string;
  channel: string;
  correlation_id?: string | null;
  payload: TPayload;
}

/**
 * Derives the `/ws/v1` WebSocket endpoint URL without ever placing tokens in the query string.
 */
export function resolveWebSocketUrl(apiBaseUrl: string = PUBLIC_API_BASE_URL): string {
  const explicit = process.env.NEXT_PUBLIC_WS_URL;
  if (explicit && explicit.trim()) {
    return explicit.trim();
  }
  try {
    const parsed = new URL(apiBaseUrl);
    const proto = parsed.protocol === "https:" ? "wss:" : "ws:";
    return `${proto}//${parsed.host}/ws/v1`;
  } catch {
    return "ws://localhost:8080/ws/v1";
  }
}

/**
 * Builds the `Sec-WebSocket-Protocol` subprotocol array (`agy.v1`, `bearer.<jwt>`).
 */
export function buildWsProtocols(accessToken: string | null): string[] {
  if (!accessToken) return ["agy.v1"];
  return ["agy.v1", `bearer.${accessToken}`];
}

export interface UseClinicRealtimeOptions {
  accessToken: string | null;
  channels: string[];
  enabled?: boolean;
  onEvent?: (event: WsEventEnvelopeDto) => void;
}

/**
 * Multiplexed `/ws/v1` WebSocket hook with:
 * - Zero token in query string (`Sec-WebSocket-Protocol: agy.v1, bearer.<jwt>`)
 * - Mid-call `auth.refresh` on token rotation (never drops active subscriptions)
 * - 25-second `heartbeat.ping` keep-alive
 * - Automatic exponential-backoff reconnect + 5-min Redis Streams `last_event_id` replay
 */
export function useClinicRealtime({
  accessToken,
  channels,
  enabled = true,
  onEvent,
}: UseClinicRealtimeOptions): { status: RealtimeConnectionStatus; lastEventId: string | null } {
  const [status, setStatus] = useState<RealtimeConnectionStatus>("offline");
  const [lastEventId, setLastEventId] = useState<string | null>(null);

  const onEventRef = useRef(onEvent);
  onEventRef.current = onEvent;

  const accessTokenRef = useRef(accessToken);
  accessTokenRef.current = accessToken;

  const socketRef = useRef<WebSocket | null>(null);
  const authenticatedRef = useRef(false);
  const subscribedChannelsRef = useRef<Set<string>>(new Set());
  const lastEventIdByChannelRef = useRef<Map<string, string>>(new Map());

  const channelKey = useMemo(
    () =>
      [...new Set(channels.map((c) => c.trim()).filter(Boolean))]
        .sort()
        .join("|"),
    [channels],
  );
  const activeChannels = useMemo(
    () => (channelKey ? channelKey.split("|") : []),
    [channelKey],
  );

  // Mid-call JWT rotation (`auth.refresh`) without dropping the socket or active subscriptions.
  useEffect(() => {
    const ws = socketRef.current;
    if (
      ws &&
      ws.readyState === WebSocket.OPEN &&
      authenticatedRef.current &&
      accessToken
    ) {
      ws.send(
        JSON.stringify({
          event_type: "auth.refresh",
          access_token: accessToken,
        }),
      );
    }
  }, [accessToken]);

  // Synchronize channel subscriptions on an already-authenticated socket.
  useEffect(() => {
    const ws = socketRef.current;
    if (!ws || ws.readyState !== WebSocket.OPEN || !authenticatedRef.current) {
      return;
    }
    const desired = new Set(activeChannels);
    for (const ch of subscribedChannelsRef.current) {
      if (!desired.has(ch)) {
        ws.send(JSON.stringify({ event_type: "channel.unsubscribe", channel: ch }));
        subscribedChannelsRef.current.delete(ch);
      }
    }
    for (const ch of desired) {
      if (!subscribedChannelsRef.current.has(ch)) {
        ws.send(
          JSON.stringify({
            event_type: "channel.subscribe",
            channel: ch,
            last_event_id: lastEventIdByChannelRef.current.get(ch) ?? null,
          }),
        );
        subscribedChannelsRef.current.add(ch);
      }
    }
  }, [activeChannels]);

  const hasAccessToken = Boolean(accessToken);

  useEffect(() => {
    if (!enabled || !hasAccessToken || activeChannels.length === 0) {
      setStatus("offline");
      return;
    }
    if (typeof WebSocket === "undefined") {
      setStatus("offline");
      return;
    }

    let cancelled = false;
    let attempt = 0;
    let reconnectTimer: ReturnType<typeof setTimeout> | null = null;
    let heartbeatTimer: ReturnType<typeof setInterval> | null = null;

    const clearTimers = () => {
      if (reconnectTimer) {
        clearTimeout(reconnectTimer);
        reconnectTimer = null;
      }
      if (heartbeatTimer) {
        clearInterval(heartbeatTimer);
        heartbeatTimer = null;
      }
    };

    const connect = () => {
      if (cancelled) return;
      const token = accessTokenRef.current;
      if (!token) {
        setStatus("offline");
        return;
      }

      setStatus(attempt === 0 ? "connecting" : "reconnecting");
      authenticatedRef.current = false;
      subscribedChannelsRef.current.clear();

      const ws = new WebSocket(resolveWebSocketUrl(), buildWsProtocols(token));
      socketRef.current = ws;

      ws.onmessage = (msg) => {
        if (typeof msg.data !== "string") return;
        let frame: Record<string, unknown>;
        try {
          frame = JSON.parse(msg.data) as Record<string, unknown>;
        } catch {
          return;
        }
        const eventType = String(frame.event_type ?? "");

        if (eventType === "auth.authenticated") {
          authenticatedRef.current = true;
          attempt = 0;
          setStatus("connected");

          for (const ch of activeChannels) {
            ws.send(
              JSON.stringify({
                event_type: "channel.subscribe",
                channel: ch,
                last_event_id: lastEventIdByChannelRef.current.get(ch) ?? null,
              }),
            );
            subscribedChannelsRef.current.add(ch);
          }

          const intervalSec =
            typeof frame.heartbeat_interval_seconds === "number"
              ? Math.max(10, frame.heartbeat_interval_seconds)
              : 25;
          heartbeatTimer = setInterval(() => {
            if (ws.readyState === WebSocket.OPEN) {
              ws.send(
                JSON.stringify({
                  event_type: "heartbeat.ping",
                  client_ts: new Date().toISOString(),
                }),
              );
            }
          }, intervalSec * 1000);
          return;
        }

        if (
          eventType === "auth.refreshed" ||
          eventType === "channel.subscribed" ||
          eventType === "heartbeat.pong" ||
          eventType === "ws.error"
        ) {
          return;
        }

        if (typeof frame.event_id === "string" && typeof frame.channel === "string") {
          lastEventIdByChannelRef.current.set(frame.channel, frame.event_id);
          setLastEventId(frame.event_id);
          onEventRef.current?.(frame as unknown as WsEventEnvelopeDto);
        }
      };

      ws.onclose = () => {
        clearTimers();
        authenticatedRef.current = false;
        subscribedChannelsRef.current.clear();
        if (socketRef.current === ws) {
          socketRef.current = null;
        }
        if (cancelled) {
          setStatus("offline");
          return;
        }
        attempt += 1;
        setStatus("reconnecting");
        const delayMs = Math.min(15_000, 1_000 * 2 ** Math.min(attempt - 1, 4));
        reconnectTimer = setTimeout(connect, delayMs);
      };

      ws.onerror = () => {
        // Browser fires `onclose` immediately after `onerror`, which handles exponential reconnect.
      };
    };

    connect();

    return () => {
      cancelled = true;
      clearTimers();
      authenticatedRef.current = false;
      subscribedChannelsRef.current.clear();
      if (socketRef.current) {
        socketRef.current.close();
        socketRef.current = null;
      }
    };
  }, [enabled, hasAccessToken, channelKey]);

  return { status, lastEventId };
}
