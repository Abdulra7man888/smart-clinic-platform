"use client";

import React, { useCallback, useEffect, useState } from "react";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge, TextField } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import {
  formatLocalDateTime,
  newIdempotencyKey,
  waitlistStatusTone,
  type AppointmentCheckoutResponseDto,
  type CursorPageMetaDto,
  type WaitlistEntryDto,
  type WaitlistStatus,
} from "@/features/scheduling";

export default function ReceptionWaitlistPage() {
  const { user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t } = useI18n();
  const [entries, setEntries] = useState<WaitlistEntryDto[]>([]);
  const [statusFilter, setStatusFilter] = useState<WaitlistStatus | "">("");
  const [offerStartByEntry, setOfferStartByEntry] = useState<Record<string, string>>({});
  const [offerTtlMins, setOfferTtlMins] = useState("30");
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const loadWaitlist = useCallback(async () => {
    if (!user || !activeClinicId) return;
    setLoading(true);
    setError(null);
    try {
      const params = new URLSearchParams({ limit: "30" });
      if (statusFilter) params.set("status", statusFilter);
      const res = await apiRequest<{ data: WaitlistEntryDto[]; meta: CursorPageMetaDto }>(
        `/waitlist?${params.toString()}`,
        { ctx: headersCtx(), onTokenRefreshed: applyAuthResponse },
      );
      setEntries(res.data.data);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load waitlist");
    } finally {
      setLoading(false);
    }
  }, [activeClinicId, applyAuthResponse, headersCtx, statusFilter, user]);

  useEffect(() => {
    if (!isHydrating && user && activeClinicId) void loadWaitlist();
  }, [activeClinicId, isHydrating, loadWaitlist, user]);

  const runAction = async (fn: () => Promise<void>, msg: string) => {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await fn();
      setNotice(msg);
      await loadWaitlist();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Waitlist action failed");
    } finally {
      setBusy(false);
    }
  };

  return (
    <AppShell title={t("scr.047.title")} screenId="SCR-047">
      <WorkspaceGuard requireClinic>
        <div className="grid min-w-0 grid-cols-1 gap-5">
          {error && <Banner tone="critical">{error}</Banner>}
          {notice && <Banner tone="success">{notice}</Banner>}

          <div className="flex min-w-0 flex-wrap items-end gap-3">
            <label className="flex min-w-0 flex-1 basis-full flex-col gap-1.5 text-body-sm @min-[520px]:basis-[220px] @min-[520px]:flex-none">
              <span className="text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">Queue Status</span>
              <select
                className="m3-input"
                value={statusFilter}
                onChange={(e) => setStatusFilter(e.target.value as WaitlistStatus | "")}
              >
                <option value="">All Statuses</option>
                <option value="Active">Active</option>
                <option value="Notified">Notified (Offer Pending)</option>
                <option value="Booked">Booked</option>
                <option value="Expired">Expired</option>
                <option value="Cancelled">Cancelled</option>
              </select>
            </label>
            <div className="w-full min-w-0 @min-[520px]:max-w-[160px]">
              <TextField
                label="Offer TTL (10–120m)"
                type="number"
                min={10}
                max={120}
                value={offerTtlMins}
                onChange={(e) => setOfferTtlMins(e.target.value)}
              />
            </div>
            <Button variant="outlined" onClick={() => void loadWaitlist()} disabled={loading}>
              Refresh Queue
            </Button>
          </div>

          {loading && <StateView state="loading" title="Loading waitlist queue..." />}

          {!loading && entries.length === 0 && (
            <StateView
              state="empty"
              title="Waitlist queue is empty"
              description="Patients enrolled from Doctor Discovery or Slot Conflict recovery appear here prioritized by urgency and wait time."
            />
          )}

          {!loading && entries.length > 0 && (
            <Card title={`Waitlist Entries (${entries.length})`}>
              <div style={{ display: "grid", gap: "0.75rem" }}>
                {entries.map((entry) => (
                  <div
                    key={entry.id}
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
                      <strong>Priority {entry.priority}</strong> · {entry.preferred_visit_type} ·{" "}
                      {entry.preferred_date_from} → {entry.preferred_date_to} ({entry.preferred_time_window})
                      <div style={{ fontSize: "0.82rem", color: "var(--m3-on-surface-variant)" }}>
                        Patient {entry.patient_id.slice(0, 8)} · Doctor {entry.doctor_id.slice(0, 8)}
                        {entry.offered_slot_start_at
                          ? ` · Offered: ${formatLocalDateTime(entry.offered_slot_start_at)}`
                          : ""}
                      </div>
                    </div>

                    <div style={{ display: "flex", gap: "0.5rem", alignItems: "center", flexWrap: "wrap" }}>
                      <StatusBadge label={entry.status} tone={waitlistStatusTone(entry.status)} />

                      {entry.status === "Active" && (
                        <>
                          <input
                            type="datetime-local"
                            className="m3-input w-full @min-[520px]:w-auto"
                            value={offerStartByEntry[entry.id] ?? ""}
                            onChange={(e) =>
                              setOfferStartByEntry((prev) => ({ ...prev, [entry.id]: e.target.value }))
                            }
                          />
                          <Button
                            variant="filled"
                            disabled={busy || !offerStartByEntry[entry.id]}
                            onClick={() => {
                              const raw = offerStartByEntry[entry.id];
                              if (!raw) return;
                              const iso = new Date(raw).toISOString();
                              void runAction(async () => {
                                await apiRequest(`/waitlist/${entry.id}/offer-slot`, {
                                  method: "POST",
                                  body: {
                                    offered_slot_start_at: iso,
                                    offer_ttl_minutes: Number(offerTtlMins) || 30,
                                  },
                                  ctx: headersCtx(),
                                  onTokenRefreshed: applyAuthResponse,
                                });
                              }, "Waitlist slot offer sent to patient.");
                            }}
                          >
                            Offer Slot
                          </Button>
                        </>
                      )}

                      {entry.status === "Notified" && (
                        <Button
                          variant="tonal"
                          disabled={busy}
                          onClick={() =>
                            void runAction(async () => {
                              await apiRequest<AppointmentCheckoutResponseDto>(`/waitlist/${entry.id}/book`, {
                                method: "POST",
                                ctx: headersCtx({ idempotencyKey: newIdempotencyKey("wlbook") }),
                                onTokenRefreshed: applyAuthResponse,
                              });
                            }, "Waitlist offer converted to atomic appointment.")
                          }
                        >
                          Book Offer
                        </Button>
                      )}

                      {(entry.status === "Active" || entry.status === "Notified") && (
                        <Button
                          variant="outlined"
                          disabled={busy}
                          onClick={() =>
                            void runAction(async () => {
                              await apiRequest(`/waitlist/${entry.id}/cancel`, {
                                method: "POST",
                                ctx: headersCtx(),
                                onTokenRefreshed: applyAuthResponse,
                              });
                            }, "Waitlist entry cancelled.")
                          }
                        >
                          Cancel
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
