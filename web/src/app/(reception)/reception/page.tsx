"use client";

import React, { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import type { BranchDto } from "@/features/identity-tenancy/types";
import {
  addDaysIso,
  appointmentStatusTone,
  formatLocalDateTime,
  newIdempotencyKey,
  roomStatusTone,
  toIsoDate,
  type AppointmentDto,
  type MasterCalendarResponseDto,
} from "@/features/scheduling";

export default function ReceptionMasterCalendarPage() {
  const { user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t } = useI18n();
  const [branches, setBranches] = useState<BranchDto[]>([]);
  const [branchId, setBranchId] = useState("");
  const [baseDate, setBaseDate] = useState(() => toIsoDate(new Date()));
  const [viewMode, setViewMode] = useState<"day" | "week">("day");
  const [calendar, setCalendar] = useState<MasterCalendarResponseDto | null>(null);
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
        setBranchId((prev) => prev || res.data.data[0].id);
      } else {
        setLoading(false);
      }
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load clinic branches");
      setLoading(false);
    }
  }, [activeClinicId, applyAuthResponse, headersCtx, user]);

  const loadCalendar = useCallback(async () => {
    if (!user || !activeClinicId || !branchId) return;
    setLoading(true);
    setError(null);
    try {
      const endDate = addDaysIso(baseDate, viewMode === "week" ? 7 : 1);
      const params = new URLSearchParams({
        branch_id: branchId,
        start_at: `${baseDate}T00:00:00Z`,
        end_at: `${endDate}T23:59:59Z`,
      });
      const res = await apiRequest<MasterCalendarResponseDto>(
        `/scheduling/calendar?${params.toString()}`,
        { ctx: headersCtx(), onTokenRefreshed: applyAuthResponse },
      );
      setCalendar(res.data);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load master calendar");
    } finally {
      setLoading(false);
    }
  }, [activeClinicId, applyAuthResponse, baseDate, branchId, headersCtx, user, viewMode]);

  useEffect(() => {
    if (!isHydrating && user && activeClinicId) void loadBranches();
  }, [activeClinicId, isHydrating, loadBranches, user]);

  useEffect(() => {
    if (!isHydrating && user && activeClinicId && branchId) void loadCalendar();
  }, [activeClinicId, branchId, isHydrating, loadCalendar, user]);

  const runApptAction = async (fn: () => Promise<void>, msg: string) => {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await fn();
      setNotice(msg);
      await loadCalendar();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Action failed");
    } finally {
      setBusy(false);
    }
  };

  const roomLabel = (roomId: string | null) => {
    if (!roomId || !calendar) return "Unassigned";
    const r = calendar.rooms.find((x) => x.id === roomId);
    return r ? `Room ${r.room_number}` : roomId.slice(0, 8);
  };

  return (
    <AppShell title={t("scr.044.title")} screenId="SCR-044">
      <WorkspaceGuard requireClinic>
        <div className="grid min-w-0 grid-cols-1 gap-5">
          {error && <Banner tone="critical">{error}</Banner>}
          {notice && <Banner tone="success">{notice}</Banner>}

          <div className="flex min-w-0 flex-wrap items-center justify-between gap-3">
            <div className="flex min-w-0 flex-1 flex-wrap items-center gap-2">
              <select
                className="m3-input w-full @min-[560px]:w-auto @min-[560px]:min-w-[200px]"
                value={branchId}
                onChange={(e) => setBranchId(e.target.value)}
              >
                {branches.map((b) => (
                  <option key={b.id} value={b.id}>
                    {b.name}
                  </option>
                ))}
              </select>
              <input
                type="date"
                className="m3-input w-full @min-[560px]:w-auto"
                value={baseDate}
                onChange={(e) => setBaseDate(e.target.value)}
              />
              <div className="flex flex-wrap gap-2">
                <Button variant={viewMode === "day" ? "filled" : "outlined"} onClick={() => setViewMode("day")}>
                  Day
                </Button>
                <Button variant={viewMode === "week" ? "filled" : "outlined"} onClick={() => setViewMode("week")}>
                  Week
                </Button>
              </div>
            </div>
            <div className="flex flex-wrap gap-2">
              <Link href="/reception/book">
                <Button>+ Assisted / Walk-In Book</Button>
              </Link>
              <Link href="/reception/rooms">
                <Button variant="tonal">Room Board</Button>
              </Link>
              <Link href="/reception/waitlist">
                <Button variant="outlined">Waitlist Queue</Button>
              </Link>
            </div>
          </div>

          {loading && <StateView state="loading" title="Loading master calendar & physical rooms..." />}

          {!loading && branches.length === 0 && (
            <StateView
              state="empty"
              title="No active branches configured"
              description="Add a clinic branch in Organization Setup before managing the master calendar."
              action={
                <Link href="/admin/organization">
                  <Button variant="tonal">Open Organization Setup</Button>
                </Link>
              }
            />
          )}

          {!loading && calendar && (
            <>
              <Card title={`Active Appointments (${calendar.appointments.length})`}>
                {calendar.appointments.length === 0 ? (
                  <StateView state="empty" title="No appointments in selected window" />
                ) : (
                  <div style={{ display: "grid", gap: "0.65rem" }}>
                    {calendar.appointments.map((a: AppointmentDto) => (
                      <div
                        key={a.id}
                        style={{
                          display: "flex",
                          justifyContent: "space-between",
                          alignItems: "center",
                          flexWrap: "wrap",
                          gap: "0.75rem",
                          padding: "0.65rem 0",
                          borderBottom: "1px solid var(--m3-outline-variant)",
                        }}
                      >
                        <div>
                          <strong>{a.appointment_number}</strong> · {formatLocalDateTime(a.scheduled_start_at)}
                          <div style={{ fontSize: "0.82rem", color: "var(--m3-on-surface-variant)" }}>
                            {a.visit_type} · {a.booking_channel}
                            {a.visit_type === "InPerson" ? ` · ${roomLabel(a.room_id)}` : ""}
                          </div>
                        </div>
                        <div style={{ display: "flex", gap: "0.45rem", alignItems: "center", flexWrap: "wrap" }}>
                          <StatusBadge label={a.status} tone={appointmentStatusTone(a.status)} />
                          {a.status === "Scheduled" && (
                            <Button
                              variant="filled"
                              disabled={busy}
                              onClick={() =>
                                void runApptAction(async () => {
                                  await apiRequest(`/appointments/${a.id}/check-in`, {
                                    method: "POST",
                                    body: { device_check_passed: true },
                                    ctx: headersCtx(),
                                    onTokenRefreshed: applyAuthResponse,
                                  });
                                }, `${a.appointment_number} checked in.`)
                              }
                            >
                              Check In
                            </Button>
                          )}
                          {(a.status === "Scheduled" || a.status === "CheckedIn") && (
                            <Button
                              variant="outlined"
                              disabled={busy}
                              onClick={() =>
                                void runApptAction(async () => {
                                  await apiRequest(`/appointments/${a.id}/no-show`, {
                                    method: "POST",
                                    body: { notes: "Marked no-show from reception master calendar" },
                                    ctx: headersCtx(),
                                    onTokenRefreshed: applyAuthResponse,
                                  });
                                }, `${a.appointment_number} marked No-Show.`)
                              }
                            >
                              No-Show
                            </Button>
                          )}
                          {(a.status === "PendingPayment" || a.status === "Scheduled") && (
                            <Button
                              variant="critical"
                              disabled={busy}
                              onClick={() =>
                                void runApptAction(async () => {
                                  await apiRequest(`/appointments/${a.id}/cancel`, {
                                    method: "POST",
                                    body: { cancellation_reason: "Cancelled by reception desk" },
                                    ctx: headersCtx({ idempotencyKey: newIdempotencyKey("rcnl") }),
                                    onTokenRefreshed: applyAuthResponse,
                                  });
                                }, `${a.appointment_number} cancelled and slot released.`)
                              }
                            >
                              Cancel
                            </Button>
                          )}
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </Card>

              <Card title={`Branch Physical Rooms (${calendar.rooms.length})`}>
                <div style={{ display: "flex", gap: "0.65rem", flexWrap: "wrap" }}>
                  {calendar.rooms.map((r) => (
                    <div
                      key={r.id}
                      style={{
                        padding: "0.65rem 0.9rem",
                        border: "1px solid var(--m3-outline-variant)",
                        borderRadius: "var(--m3-radius-md)",
                        display: "flex",
                        gap: "0.5rem",
                        alignItems: "center",
                      }}
                    >
                      <strong>Room {r.room_number}</strong>
                      <StatusBadge label={r.operational_status} tone={roomStatusTone(r.operational_status)} />
                    </div>
                  ))}
                </div>
              </Card>
            </>
          )}
        </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
