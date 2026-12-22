"use client";

import React, { useCallback, useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { useClinicRealtime } from "@/lib/ws-client";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge, TextField } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import {
  severityRank,
  severityTone,
  type TriageIntakeDto,
} from "@/features/ehr-clinical";
import {
  appointmentStatusTone,
  formatLocalDateTime,
  type AppointmentDto,
} from "@/features/scheduling";
import type { BranchDto } from "@/features/identity-tenancy/types";
import {
  formatPatientDisplayName,
  waitingRoomStatusLabel,
  type WaitingRoomEntryDto,
  type WaitingRoomQueueItemDto,
  type WaitingRoomStatus,
} from "@/features/consultations/types";

interface TriageBoardCard {
  appointment: AppointmentDto;
  triage: TriageIntakeDto | null;
  entry: WaitingRoomEntryDto | null;
  patientName?: string;
}

function sortBoardCards(cards: TriageBoardCard[]): TriageBoardCard[] {
  // O(N log N) priority ordering: urgent red-flag first, then severity, then earliest slot time
  return [...cards].sort((a, b) => {
    const urgDiff = Number(Boolean(b.triage?.urgent_flag)) - Number(Boolean(a.triage?.urgent_flag));
    if (urgDiff !== 0) return urgDiff;
    const sevA = a.triage ? severityRank(a.triage.symptom_severity) : -1;
    const sevB = b.triage ? severityRank(b.triage.symptom_severity) : -1;
    if (sevB !== sevA) return sevB - sevA;
    return (
      new Date(a.appointment.scheduled_start_at).getTime() -
      new Date(b.appointment.scheduled_start_at).getTime()
    );
  });
}

export default function NurseTriageKanbanBoardPage() {
  const { accessToken, user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } =
    useAuth();
  const { locale, t } = useI18n();
  const [cards, setCards] = useState<TriageBoardCard[]>([]);
  const [branchIds, setBranchIds] = useState<string[]>([]);
  const [search, setSearch] = useState("");
  const [loading, setLoading] = useState(true);
  const [busyEntryId, setBusyEntryId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const loadBoard = useCallback(async () => {
    if (!user || !activeClinicId) return;
    setLoading(true);
    setError(null);
    try {
      const ctx = headersCtx();
      const res = await apiRequest<{ data: WaitingRoomQueueItemDto[] }>(
        "/waiting-room?view=nurse_board",
        { ctx, onTokenRefreshed: applyAuthResponse },
      );
      const combined: TriageBoardCard[] = res.data.data.map((item) => ({
        appointment: item.appointment,
        triage: item.triage,
        entry: item.entry,
        patientName: formatPatientDisplayName(item.patient, locale),
      }));
      setCards(combined);
    } catch (err) {
      setError(
        err instanceof ApiClientError ? err.problem.detail : "Failed to load nurse triage board",
      );
    } finally {
      setLoading(false);
    }
  }, [activeClinicId, applyAuthResponse, headersCtx, locale, user]);

  useEffect(() => {
    if (!isHydrating && user && activeClinicId) {
      void loadBoard();
      void apiRequest<{ data: BranchDto[] }>(`/discovery/branches?clinic_id=${activeClinicId}`, {
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      })
        .then((res) => setBranchIds(res.data.data.map((b) => b.id)))
        .catch(() => undefined);
    }
  }, [activeClinicId, applyAuthResponse, headersCtx, isHydrating, loadBoard, user]);

  const branchChannels = useMemo(() => {
    const ids = [
      ...new Set([...branchIds, ...cards.map((c) => c.appointment.branch_id)].filter(Boolean)),
    ];
    return ids.map((bid) => `branch.${bid}.triage_board`);
  }, [branchIds, cards]);

  const { status: wsStatus } = useClinicRealtime({
    accessToken,
    channels: branchChannels,
    enabled: Boolean(user && activeClinicId && branchChannels.length > 0),
    onEvent: () => {
      void loadBoard();
    },
  });

  const transitionEntry = async (entryId: string, nextStatus: WaitingRoomStatus) => {
    setBusyEntryId(entryId);
    setError(null);
    try {
      if (nextStatus === "ReadyForDoctor") {
        await apiRequest(`/waiting-room/${entryId}/mark-ready`, {
          method: "POST",
          ctx: headersCtx(),
          onTokenRefreshed: applyAuthResponse,
        });
      } else {
        await apiRequest(`/waiting-room/${entryId}/status`, {
          method: "PATCH",
          body: { status: nextStatus },
          ctx: headersCtx(),
          onTokenRefreshed: applyAuthResponse,
        });
      }
      await loadBoard();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to update triage card");
    } finally {
      setBusyEntryId(null);
    }
  };

  const { awaiting, submitted, verified } = useMemo(() => {
    const q = search.trim().toLowerCase();
    const filtered = q
      ? cards.filter(
          (c) =>
            c.appointment.appointment_number.toLowerCase().includes(q) ||
            (c.patientName?.toLowerCase().includes(q) ?? false) ||
            (c.triage?.chief_complaint.toLowerCase().includes(q) ?? false),
        )
      : cards;

    const colAwaiting: TriageBoardCard[] = [];
    const colSubmitted: TriageBoardCard[] = [];
    const colVerified: TriageBoardCard[] = [];

    for (const item of filtered) {
      if (item.entry?.status === "ReadyForDoctor" || item.triage?.vitals_source === "NurseVerified") {
        colVerified.push(item);
      } else if (item.entry?.status === "TriageInProgress" || item.triage) {
        colSubmitted.push(item);
      } else {
        colAwaiting.push(item);
      }
    }

    return {
      awaiting: sortBoardCards(colAwaiting),
      submitted: sortBoardCards(colSubmitted),
      verified: sortBoardCards(colVerified),
    };
  }, [cards, search]);

  const renderColumn = (
    title: string,
    items: TriageBoardCard[],
    tone: "neutral" | "warning" | "success",
  ) => (
    <Card title={`${title} (${items.length})`} style={{ alignSelf: "start" }}>
      {items.length === 0 ? (
        <p style={{ margin: 0, fontSize: "0.875rem", color: "var(--m3-on-surface-variant)" }}>
          {t("scr.041.emptyCol")}
        </p>
      ) : (
        <div style={{ display: "grid", gap: "0.75rem" }}>
          {items.map(({ appointment, triage, entry, patientName }) => (
            <div
              key={appointment.id}
              style={{
                padding: "0.85rem",
                borderRadius: "var(--m3-radius-md)",
                border: triage?.urgent_flag
                  ? "2px solid var(--clinical-critical)"
                  : "1px solid var(--m3-outline-variant)",
                display: "grid",
                gap: "0.5rem",
              }}
            >
              <div
                style={{
                  display: "flex",
                  justifyContent: "space-between",
                  gap: "0.5rem",
                  flexWrap: "wrap",
                }}
              >
                <strong>{patientName ? `${patientName} · ${appointment.appointment_number}` : appointment.appointment_number}</strong>
                <StatusBadge
                  label={entry ? waitingRoomStatusLabel(entry.status, locale) : appointment.status}
                  tone={appointmentStatusTone(appointment.status)}
                />
              </div>
              <div style={{ fontSize: "0.8rem", color: "var(--m3-on-surface-variant)" }}>
                {appointment.visit_type} · {formatLocalDateTime(appointment.scheduled_start_at)}
              </div>

              {triage && (
                <>
                  <div style={{ fontSize: "0.875rem" }}>{triage.chief_complaint}</div>
                  <div style={{ display: "flex", gap: "0.4rem", flexWrap: "wrap" }}>
                    <StatusBadge
                      label={triage.symptom_severity}
                      tone={severityTone(triage.symptom_severity)}
                    />
                    <StatusBadge label={triage.vitals_source} tone={tone} />
                    {triage.urgent_flag && <StatusBadge label="URGENT" tone="critical" />}
                  </div>
                  {triage.bp_systolic != null && triage.bp_diastolic != null && (
                    <div style={{ fontSize: "0.78rem", color: "var(--m3-on-surface-variant)" }}>
                      BP {triage.bp_systolic}/{triage.bp_diastolic}
                      {triage.heart_rate_bpm != null ? ` · HR ${triage.heart_rate_bpm}` : ""}
                      {triage.spo2_percent != null ? ` · SpO₂ ${triage.spo2_percent}%` : ""}
                    </div>
                  )}
                </>
              )}

              <div className="flex flex-wrap gap-2">
                <Link href={`/nurse/triage/${appointment.id}`}>
                  <Button variant={triage?.urgent_flag ? "critical" : "tonal"}>
                    {t("scr.041.openEditor")}
                  </Button>
                </Link>
                {entry && entry.status === "Waiting" && (
                  <Button
                    variant="outlined"
                    disabled={busyEntryId === entry.id}
                    onClick={() => void transitionEntry(entry.id, "TriageInProgress")}
                  >
                    {locale === "ar" ? "بدء الفرز" : "Start Review"}
                  </Button>
                )}
                {entry && entry.status !== "ReadyForDoctor" && (
                  <Button
                    variant="filled"
                    disabled={busyEntryId === entry.id}
                    onClick={() => void transitionEntry(entry.id, "ReadyForDoctor")}
                  >
                    {locale === "ar" ? "جاهز للطبيب" : "Mark Ready"}
                  </Button>
                )}
              </div>
            </div>
          ))}
        </div>
      )}
    </Card>
  );

  return (
    <AppShell title={t("scr.041.title")} screenId="SCR-041">
      <WorkspaceGuard requireClinic>
        <div className="grid min-w-0 grid-cols-1 gap-5">
          {error && <Banner tone="critical">{error}</Banner>}

          <Card subtitle={t("scr.041.subtitle")}>
            <div className="flex min-w-0 flex-wrap items-end gap-3">
              <div className="min-w-0 flex-1 basis-full @min-[520px]:basis-[240px]">
                <TextField
                  label="Filter by patient, appointment # or chief complaint"
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  placeholder="APT-... or symptom..."
                />
              </div>
              <StatusBadge
                label={wsStatus === "connected" ? "Live WS" : "Syncing"}
                tone={wsStatus === "connected" ? "success" : "neutral"}
              />
              <Button variant="tonal" onClick={() => void loadBoard()} disabled={loading}>
                {t("scr.041.refresh")}
              </Button>
            </div>
          </Card>

          {loading ? (
            <StateView state="loading" title={t("common.loading")} />
          ) : (
            <div className="grid min-w-0 grid-cols-1 gap-4 @min-[700px]:grid-cols-2 @min-[1024px]:grid-cols-3">
              {renderColumn(t("scr.041.colAwaiting"), awaiting, "neutral")}
              {renderColumn(t("scr.041.colSubmitted"), submitted, "warning")}
              {renderColumn(t("scr.041.colVerified"), verified, "success")}
            </div>
          )}
        </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
