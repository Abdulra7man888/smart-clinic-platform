"use client";

import React, { useCallback, useEffect, useMemo, useState } from "react";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { useClinicRealtime } from "@/lib/ws-client";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import type { BranchDto } from "@/features/identity-tenancy/types";
import {
  appointmentStatusTone,
  formatLocalDateTime,
  roomStatusTone,
  type RoomBoardResponseDto,
  type RoomStatus,
} from "@/features/scheduling";

const ROOM_STATUSES: RoomStatus[] = ["Available", "Occupied", "Cleaning", "Maintenance"];

export default function ReceptionRoomBoardPage() {
  const { accessToken, user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t } = useI18n();
  const [branches, setBranches] = useState<BranchDto[]>([]);
  const [branchId, setBranchId] = useState("");
  const [board, setBoard] = useState<RoomBoardResponseDto | null>(null);
  const [assignChoice, setAssignChoice] = useState<Record<string, string>>({});
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const loadBranches = useCallback(async () => {
    if (!user || !activeClinicId) return;
    try {
      const res = await apiRequest<{ data: BranchDto[] }>(
        `/discovery/branches?clinic_id=${activeClinicId}`,
        { ctx: headersCtx(), onTokenRefreshed: applyAuthResponse },
      );
      setBranches(res.data.data);
      if (res.data.data.length > 0) {
        setBranchId((p) => p || res.data.data[0].id);
      } else {
        setLoading(false);
      }
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load clinic branches");
      setLoading(false);
    }
  }, [activeClinicId, applyAuthResponse, headersCtx, user]);

  const loadBoard = useCallback(async () => {
    if (!user || !activeClinicId || !branchId) return;
    setLoading(true);
    setError(null);
    try {
      const res = await apiRequest<RoomBoardResponseDto>(`/rooms/board?branch_id=${branchId}`, {
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      setBoard(res.data);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load room board");
    } finally {
      setLoading(false);
    }
  }, [activeClinicId, applyAuthResponse, branchId, headersCtx, user]);

  useEffect(() => {
    if (!isHydrating && user && activeClinicId) void loadBranches();
  }, [activeClinicId, isHydrating, loadBranches, user]);

  useEffect(() => {
    if (!isHydrating && user && activeClinicId && branchId) void loadBoard();
  }, [activeClinicId, branchId, isHydrating, loadBoard, user]);

  const roomBoardChannels = useMemo(
    () => (branchId ? [`branch.${branchId}.room_board`] : []),
    [branchId],
  );

  const { status: wsStatus } = useClinicRealtime({
    accessToken,
    channels: roomBoardChannels,
    enabled: Boolean(user && activeClinicId && branchId),
    onEvent: () => {
      void loadBoard();
    },
  });

  const runAction = async (fn: () => Promise<void>, msg: string) => {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await fn();
      setNotice(msg);
      await loadBoard();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Room action failed");
    } finally {
      setBusy(false);
    }
  };

  const availableRooms = board?.rooms.filter((c) => c.room.operational_status === "Available") ?? [];

  return (
    <AppShell title={t("scr.046.title")} screenId="SCR-046">
      <WorkspaceGuard requireClinic>
        <div className="grid min-w-0 grid-cols-1 gap-5">
          {error && <Banner tone="critical">{error}</Banner>}
          {notice && <Banner tone="success">{notice}</Banner>}

          <div className="flex min-w-0 flex-wrap items-center gap-3">
            <select
              className="m3-input w-full @min-[560px]:w-auto @min-[560px]:min-w-[220px]"
              value={branchId}
              onChange={(e) => setBranchId(e.target.value)}
            >
              {branches.map((b) => (
                <option key={b.id} value={b.id}>
                  {b.name}
                </option>
              ))}
            </select>
            <Button variant="outlined" onClick={() => void loadBoard()} disabled={loading}>
              Refresh Board
            </Button>
            <StatusBadge
              label={wsStatus === "connected" ? "Live WS" : "Syncing"}
              tone={wsStatus === "connected" ? "success" : "neutral"}
            />
          </div>

          {loading && <StateView state="loading" title="Loading live room board..." />}

          {!loading && branches.length === 0 && (
            <StateView
              state="empty"
              title="No active branches configured"
              description="Create a physical or hybrid branch and add rooms in Organization Setup."
            />
          )}

          {!loading && board && (
            <>
              <div className="grid min-w-0 grid-cols-1 gap-4 @min-[640px]:grid-cols-2 @min-[960px]:grid-cols-3">
                {board.rooms.map(({ room, current_appointment }) => (
                  <Card
                    key={room.id}
                    title={`Room ${room.room_number} — ${room.name}`}
                    subtitle={`${room.room_type}${room.floor ? ` · Floor ${room.floor}` : ""}`}
                  >
                    <div style={{ display: "grid", gap: "0.65rem" }}>
                      <div>
                        <StatusBadge label={room.operational_status} tone={roomStatusTone(room.operational_status)} />
                      </div>

                      {current_appointment ? (
                        <div
                          style={{
                            padding: "0.6rem 0.75rem",
                            borderRadius: "var(--m3-radius-md)",
                            background: "var(--m3-surface-container-high)",
                            display: "grid",
                            gap: "0.4rem",
                          }}
                        >
                          <strong>{current_appointment.appointment_number}</strong>
                          <span style={{ fontSize: "0.82rem", color: "var(--m3-on-surface-variant)" }}>
                            {formatLocalDateTime(current_appointment.scheduled_start_at)}
                          </span>
                          <Button
                            variant="tonal"
                            disabled={busy}
                            onClick={() =>
                              void runAction(async () => {
                                await apiRequest(`/appointments/${current_appointment.id}/checkout-room`, {
                                  method: "POST",
                                  ctx: headersCtx(),
                                  onTokenRefreshed: applyAuthResponse,
                                });
                              }, `Room ${room.room_number} checked out and marked Cleaning.`)
                            }
                          >
                            Admin Room Check-Out
                          </Button>
                        </div>
                      ) : (
                        <span style={{ fontSize: "0.85rem", color: "var(--m3-on-surface-variant)" }}>
                          No active patient assigned
                        </span>
                      )}

                      <div style={{ display: "flex", gap: "0.35rem", flexWrap: "wrap" }}>
                        {ROOM_STATUSES.map((st) => (
                          <Button
                            key={st}
                            variant={room.operational_status === st ? "filled" : "outlined"}
                            disabled={busy || room.operational_status === st}
                            onClick={() =>
                              void runAction(async () => {
                                await apiRequest(`/rooms/${room.id}/status`, {
                                  method: "PATCH",
                                  body: { operational_status: st },
                                  ctx: headersCtx(),
                                  onTokenRefreshed: applyAuthResponse,
                                });
                              }, `Room ${room.room_number} set to ${st}.`)
                            }
                          >
                            {st}
                          </Button>
                        ))}
                      </div>
                    </div>
                  </Card>
                ))}
              </div>

              <Card
                title={`Checked-In Patients Awaiting / In Room (${board.checked_in_appointments.length})`}
                subtitle="Assign an available physical room (GiST-guarded against room overlaps)."
              >
                {board.checked_in_appointments.length === 0 ? (
                  <p style={{ margin: 0, color: "var(--m3-on-surface-variant)" }}>
                    No checked-in appointments right now.
                  </p>
                ) : (
                  <div style={{ display: "grid", gap: "0.65rem" }}>
                    {board.checked_in_appointments.map((a) => (
                      <div
                        key={a.id}
                        style={{
                          display: "flex",
                          justifyContent: "space-between",
                          alignItems: "center",
                          flexWrap: "wrap",
                          gap: "0.6rem",
                          padding: "0.6rem 0",
                          borderBottom: "1px solid var(--m3-outline-variant)",
                        }}
                      >
                        <div>
                          <strong>{a.appointment_number}</strong> · {a.visit_type} · {formatLocalDateTime(a.scheduled_start_at)}
                        </div>
                        <div className="flex min-w-0 flex-wrap items-center gap-2">
                          <StatusBadge label={a.status} tone={appointmentStatusTone(a.status)} />
                          {a.visit_type === "InPerson" && (
                            <>
                              <select
                                className="m3-input w-full @min-[520px]:w-auto"
                                value={assignChoice[a.id] ?? a.room_id ?? availableRooms[0]?.room.id ?? ""}
                                onChange={(e) =>
                                  setAssignChoice((prev) => ({ ...prev, [a.id]: e.target.value }))
                                }
                              >
                                {board.rooms.map(({ room }) => (
                                  <option key={room.id} value={room.id}>
                                    Room {room.room_number} ({room.operational_status})
                                  </option>
                                ))}
                              </select>
                              <Button
                                variant="filled"
                                disabled={busy || board.rooms.length === 0}
                                onClick={() => {
                                  const targetRoom =
                                    assignChoice[a.id] ?? a.room_id ?? board.rooms[0]?.room.id;
                                  if (!targetRoom) return;
                                  void runAction(async () => {
                                    await apiRequest(`/appointments/${a.id}/assign-room`, {
                                      method: "POST",
                                      body: { room_id: targetRoom },
                                      ctx: headersCtx(),
                                      onTokenRefreshed: applyAuthResponse,
                                    });
                                  }, `Assigned room to ${a.appointment_number}.`);
                                }}
                              >
                                Assign Room
                              </Button>
                            </>
                          )}
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </Card>
            </>
          )}
        </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
