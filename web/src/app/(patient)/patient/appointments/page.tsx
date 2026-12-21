"use client";

import React, { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge, TextField } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import {
  appointmentStatusTone,
  formatLocalDateTime,
  newIdempotencyKey,
  SlotPicker,
  waitlistStatusTone,
  type AppointmentCancellationResultDto,
  type AppointmentCheckoutResponseDto,
  type AppointmentDto,
  type AppointmentStatus,
  type AvailableSlotDto,
  type CursorPageMetaDto,
  type WaitingRoomEntryDto,
  type WaitlistEntryDto,
} from "@/features/scheduling";

export default function PatientAppointmentsPage() {
  const { user, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t } = useI18n();
  const [appointments, setAppointments] = useState<AppointmentDto[]>([]);
  const [waitlist, setWaitlist] = useState<WaitlistEntryDto[]>([]);
  const [statusFilter, setStatusFilter] = useState<AppointmentStatus | "">("");
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [rescheduleTarget, setRescheduleTarget] = useState<AppointmentDto | null>(null);
  const [rescheduleSlot, setRescheduleSlot] = useState<AvailableSlotDto | null>(null);
  const [cancelTarget, setCancelTarget] = useState<AppointmentDto | null>(null);
  const [cancelReason, setCancelReason] = useState("");

  const loadAll = useCallback(async () => {
    if (!user) return;
    setLoading(true);
    setError(null);
    try {
      const ctx = headersCtx();
      const params = new URLSearchParams({ limit: "30" });
      if (statusFilter) params.set("status", statusFilter);
      const [aRes, wRes] = await Promise.all([
        apiRequest<{ data: AppointmentDto[]; meta: CursorPageMetaDto }>(
          `/appointments?${params.toString()}`,
          { ctx, onTokenRefreshed: applyAuthResponse },
        ),
        apiRequest<{ data: WaitlistEntryDto[]; meta: CursorPageMetaDto }>("/waitlist?limit=20", {
          ctx,
          onTokenRefreshed: applyAuthResponse,
        }),
      ]);
      setAppointments(aRes.data.data);
      setWaitlist(wRes.data.data);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load appointments");
    } finally {
      setLoading(false);
    }
  }, [applyAuthResponse, headersCtx, statusFilter, user]);

  useEffect(() => {
    if (!isHydrating && user) void loadAll();
  }, [isHydrating, loadAll, user]);

  const openCancelPreview = async (appt: AppointmentDto) => {
    setBusy(true);
    setError(null);
    try {
      const res = await apiRequest<AppointmentDto>(`/appointments/${appt.id}`, {
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      setCancelTarget(res.data);
      setCancelReason("");
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load cancellation policy");
    } finally {
      setBusy(false);
    }
  };

  const confirmCancel = async () => {
    if (!cancelTarget) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const res = await apiRequest<AppointmentCancellationResultDto>(
        `/appointments/${cancelTarget.id}/cancel`,
        {
          method: "POST",
          body: { cancellation_reason: cancelReason.trim() },
          ctx: headersCtx({ idempotencyKey: newIdempotencyKey("cnl") }),
          onTokenRefreshed: applyAuthResponse,
        },
      );
      setCancelTarget(null);
      setNotice(
        `Appointment ${res.data.appointment.appointment_number} cancelled (late fee: ${res.data.late_fee_amount.toFixed(2)}, refund: ${res.data.refund_amount.toFixed(2)}).`,
      );
      await loadAll();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Cancellation failed");
    } finally {
      setBusy(false);
    }
  };

  const confirmReschedule = async () => {
    if (!rescheduleTarget || !rescheduleSlot) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const res = await apiRequest<AppointmentDto>(`/appointments/${rescheduleTarget.id}/reschedule`, {
        method: "POST",
        body: { new_scheduled_start_at: rescheduleSlot.start_at },
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      setRescheduleTarget(null);
      setRescheduleSlot(null);
      setNotice(`Appointment rescheduled to ${formatLocalDateTime(res.data.scheduled_start_at)}.`);
      await loadAll();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Reschedule failed");
    } finally {
      setBusy(false);
    }
  };

  const handleCheckIn = async (appt: AppointmentDto) => {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const res = await apiRequest<WaitingRoomEntryDto>(`/appointments/${appt.id}/check-in`, {
        method: "POST",
        body: { device_check_passed: true, device_check_details: { source: "patient_portal" } },
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      setNotice(`Checked in! Waiting room queue position #${res.data.queue_position ?? 1}.`);
      await loadAll();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Check-in failed");
    } finally {
      setBusy(false);
    }
  };

  const handleAcceptWaitlist = async (entry: WaitlistEntryDto) => {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const res = await apiRequest<AppointmentCheckoutResponseDto>(`/waitlist/${entry.id}/book`, {
        method: "POST",
        ctx: headersCtx({ idempotencyKey: newIdempotencyKey("wlbook") }),
        onTokenRefreshed: applyAuthResponse,
      });
      setNotice(`Waitlist offer reserved as ${res.data.appointment.appointment_number}! Complete payment to finalize.`);
      await loadAll();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Could not book waitlist offer");
    } finally {
      setBusy(false);
    }
  };

  return (
    <AppShell title={t("scr.014.title")} screenId="SCR-014">
      <WorkspaceGuard>
        <div style={{ display: "grid", gap: "1.25rem" }}>
          {error && <Banner tone="critical">{error}</Banner>}
          {notice && <Banner tone="success">{notice}</Banner>}

          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: "0.75rem", flexWrap: "wrap" }}>
            <select
              className="m3-input"
              style={{ maxWidth: 240 }}
              value={statusFilter}
              onChange={(e) => setStatusFilter(e.target.value as AppointmentStatus | "")}
            >
              <option value="">All Statuses</option>
              <option value="PendingPayment">Pending Payment</option>
              <option value="Scheduled">Scheduled</option>
              <option value="CheckedIn">Checked In</option>
              <option value="InProgress">In Progress</option>
              <option value="Completed">Completed</option>
              <option value="Cancelled">Cancelled</option>
              <option value="NoShow">No-Show</option>
            </select>
            <Link href="/patient/doctors">
              <Button>+ Book New Appointment</Button>
            </Link>
          </div>

          {loading && <StateView state="loading" title="Loading your appointments..." />}

          {!loading && appointments.length === 0 && (
            <StateView
              state="empty"
              title="No appointments found"
              description="Book a video, audio, or in-person consultation with a verified clinician."
              action={
                <Link href="/patient/doctors">
                  <Button>Find a Doctor</Button>
                </Link>
              }
            />
          )}

          {!loading && appointments.length > 0 && (
            <Card title={`Appointments (${appointments.length})`}>
              <div style={{ display: "grid", gap: "0.75rem" }}>
                {appointments.map((a) => (
                  <div
                    key={a.id}
                    style={{
                      display: "flex",
                      justifyContent: "space-between",
                      alignItems: "center",
                      flexWrap: "wrap",
                      gap: "0.75rem",
                      padding: "0.75rem 0",
                      borderBottom: "1px solid var(--m3-outline-variant)",
                    }}
                  >
                    <div>
                      <strong>{a.appointment_number}</strong> · {formatLocalDateTime(a.scheduled_start_at)}
                      <div style={{ fontSize: "0.85rem", color: "var(--m3-on-surface-variant)" }}>
                        {a.visit_type} · Channel: {a.booking_channel}
                      </div>
                    </div>
                    <div style={{ display: "flex", gap: "0.5rem", alignItems: "center", flexWrap: "wrap" }}>
                      <StatusBadge label={a.status} tone={appointmentStatusTone(a.status)} />
                      {(a.status === "Scheduled" || a.status === "CheckedIn") && (
                        <Link href={`/patient/appointments/${a.id}/triage`}>
                          <Button variant="tonal">{t("scr.014.preVisitTriage")}</Button>
                        </Link>
                      )}
                      {a.status === "Scheduled" && (
                        <Button variant="filled" disabled={busy} onClick={() => void handleCheckIn(a)}>
                          Check In
                        </Button>
                      )}
                      {(a.status === "Scheduled" || a.status === "PendingPayment") && (
                        <>
                          <Button
                            variant="tonal"
                            disabled={busy}
                            onClick={() => {
                              setRescheduleTarget(a);
                              setRescheduleSlot(null);
                            }}
                          >
                            Reschedule
                          </Button>
                          <Button variant="outlined" disabled={busy} onClick={() => void openCancelPreview(a)}>
                            Cancel
                          </Button>
                        </>
                      )}
                    </div>
                  </div>
                ))}
              </div>
            </Card>
          )}

          {rescheduleTarget && (
            <Card
              title={`Reschedule ${rescheduleTarget.appointment_number}`}
              subtitle="Choose a fresh verified slot below. Your previous slot will be released automatically."
            >
              <div style={{ display: "grid", gap: "0.85rem" }}>
                <SlotPicker
                  doctorId={rescheduleTarget.doctor_id}
                  branchId={rescheduleTarget.branch_id}
                  visitType={rescheduleTarget.visit_type}
                  selectedStartAt={rescheduleSlot?.start_at ?? null}
                  onSelect={setRescheduleSlot}
                />
                <div style={{ display: "flex", gap: "0.5rem" }}>
                  <Button disabled={busy || !rescheduleSlot} onClick={() => void confirmReschedule()}>
                    Confirm Reschedule
                  </Button>
                  <Button variant="outlined" onClick={() => setRescheduleTarget(null)}>
                    Close
                  </Button>
                </div>
              </div>
            </Card>
          )}

          {cancelTarget && (
            <Card title={`Cancel ${cancelTarget.appointment_number}`}>
              <div style={{ display: "grid", gap: "0.75rem" }}>
                {cancelTarget.cancellation_policy_preview && (
                  <Banner tone={cancelTarget.cancellation_policy_preview.is_free_cancellation ? "info" : "warning"}>
                    {cancelTarget.cancellation_policy_preview.is_free_cancellation
                      ? `Free cancellation window active until ${formatLocalDateTime(cancelTarget.cancellation_policy_preview.free_cancel_deadline_at)}.`
                      : `Late cancellation (${cancelTarget.cancellation_policy_preview.late_cancel_fee_percent}% fee): estimated fee ${cancelTarget.cancellation_policy_preview.estimated_late_fee.toFixed(2)} ${cancelTarget.cancellation_policy_preview.currency}, refund ${cancelTarget.cancellation_policy_preview.estimated_refund.toFixed(2)} ${cancelTarget.cancellation_policy_preview.currency}.`}
                  </Banner>
                )}
                <TextField
                  label="Cancellation Reason (min 3 chars)"
                  value={cancelReason}
                  onChange={(e) => setCancelReason(e.target.value)}
                  required
                />
                <div style={{ display: "flex", gap: "0.5rem" }}>
                  <Button variant="critical" disabled={busy || cancelReason.trim().length < 3} onClick={() => void confirmCancel()}>
                    Confirm Cancellation
                  </Button>
                  <Button variant="outlined" onClick={() => setCancelTarget(null)}>
                    Keep Appointment
                  </Button>
                </div>
              </div>
            </Card>
          )}

          {waitlist.length > 0 && (
            <Card title={`My Waitlist Entries (${waitlist.length})`}>
              <div style={{ display: "grid", gap: "0.65rem" }}>
                {waitlist.map((w) => (
                  <div
                    key={w.id}
                    style={{
                      display: "flex",
                      justifyContent: "space-between",
                      alignItems: "center",
                      flexWrap: "wrap",
                      gap: "0.5rem",
                      padding: "0.55rem 0",
                      borderBottom: "1px solid var(--m3-outline-variant)",
                    }}
                  >
                    <div>
                      <strong>{w.preferred_visit_type}</strong> · {w.preferred_date_from} → {w.preferred_date_to} ({w.preferred_time_window})
                      {w.offered_slot_start_at && (
                        <div style={{ fontSize: "0.85rem", color: "var(--clinical-success)" }}>
                          Offered Slot: {formatLocalDateTime(w.offered_slot_start_at)}
                        </div>
                      )}
                    </div>
                    <div style={{ display: "flex", gap: "0.5rem", alignItems: "center" }}>
                      <StatusBadge label={w.status} tone={waitlistStatusTone(w.status)} />
                      {w.status === "Notified" && (
                        <Button disabled={busy} onClick={() => void handleAcceptWaitlist(w)}>
                          Accept &amp; Book Offer
                        </Button>
                      )}
                    </div>
                  </div>
                ))}
              </div>
            </Card>
          )}
        </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
