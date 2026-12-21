"use client";

import React, { useCallback, useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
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
  type CursorPageMetaDto,
} from "@/features/scheduling";

interface TriageBoardCard {
  appointment: AppointmentDto;
  triage: TriageIntakeDto | null;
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
  const { user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t } = useI18n();
  const [cards, setCards] = useState<TriageBoardCard[]>([]);
  const [search, setSearch] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const loadBoard = useCallback(async () => {
    if (!user || !activeClinicId) return;
    setLoading(true);
    setError(null);
    try {
      const ctx = headersCtx();
      const apptRes = await apiRequest<{ data: AppointmentDto[]; meta: CursorPageMetaDto }>(
        "/appointments?limit=40",
        { ctx, onTokenRefreshed: applyAuthResponse },
      );

      const activeAppts = apptRes.data.data.filter(
        (a) => a.status === "Scheduled" || a.status === "CheckedIn" || a.status === "InProgress",
      );

      // Hydrate triage state in bounded batches of 8 concurrent requests
      const combined: TriageBoardCard[] = [];
      for (let i = 0; i < activeAppts.length; i += 8) {
        const batch = activeAppts.slice(i, i + 8);
        const batchRes = await Promise.allSettled(
          batch.map((a) =>
            apiRequest<TriageIntakeDto>(`/appointments/${a.id}/triage`, {
              ctx,
              onTokenRefreshed: applyAuthResponse,
            }),
          ),
        );
        batch.forEach((appointment, idx) => {
          const res = batchRes[idx];
          combined.push({
            appointment,
            triage: res && res.status === "fulfilled" ? res.value.data : null,
          });
        });
      }
      setCards(combined);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load nurse triage board");
    } finally {
      setLoading(false);
    }
  }, [activeClinicId, applyAuthResponse, headersCtx, user]);

  useEffect(() => {
    if (!isHydrating && user && activeClinicId) void loadBoard();
  }, [activeClinicId, isHydrating, loadBoard, user]);

  const { awaiting, submitted, verified } = useMemo(() => {
    const q = search.trim().toLowerCase();
    const filtered = q
      ? cards.filter(
          (c) =>
            c.appointment.appointment_number.toLowerCase().includes(q) ||
            (c.triage?.chief_complaint.toLowerCase().includes(q) ?? false),
        )
      : cards;

    const colAwaiting: TriageBoardCard[] = [];
    const colSubmitted: TriageBoardCard[] = [];
    const colVerified: TriageBoardCard[] = [];

    for (const item of filtered) {
      if (!item.triage) {
        colAwaiting.push(item);
      } else if (item.triage.vitals_source === "NurseVerified") {
        colVerified.push(item);
      } else {
        colSubmitted.push(item);
      }
    }

    return {
      awaiting: sortBoardCards(colAwaiting),
      submitted: sortBoardCards(colSubmitted),
      verified: sortBoardCards(colVerified),
    };
  }, [cards, search]);

  const renderColumn = (title: string, items: TriageBoardCard[], tone: "neutral" | "warning" | "success") => (
    <Card
      title={`${title} (${items.length})`}
      style={{ alignSelf: "start" }}
    >
      {items.length === 0 ? (
        <p style={{ margin: 0, fontSize: "0.875rem", color: "var(--m3-on-surface-variant)" }}>
          {t("scr.041.emptyCol")}
        </p>
      ) : (
        <div style={{ display: "grid", gap: "0.75rem" }}>
          {items.map(({ appointment, triage }) => (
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
              <div style={{ display: "flex", justifyContent: "space-between", gap: "0.5rem", flexWrap: "wrap" }}>
                <strong>{appointment.appointment_number}</strong>
                <StatusBadge
                  label={appointment.status}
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

              <div>
                <Link href={`/nurse/triage/${appointment.id}`}>
                  <Button variant={triage?.urgent_flag ? "critical" : "tonal"}>
                    {t("scr.041.openEditor")}
                  </Button>
                </Link>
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
        <div style={{ display: "grid", gap: "1.25rem" }}>
          {error && <Banner tone="critical">{error}</Banner>}

          <Card subtitle={t("scr.041.subtitle")}>
            <div style={{ display: "flex", gap: "0.75rem", flexWrap: "wrap", alignItems: "flex-end" }}>
              <div style={{ flex: "1 1 240px" }}>
                <TextField
                  label="Filter by appointment # or chief complaint"
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  placeholder="APT-... or symptom..."
                />
              </div>
              <Button variant="tonal" onClick={() => void loadBoard()} disabled={loading}>
                {t("scr.041.refresh")}
              </Button>
            </div>
          </Card>

          {loading ? (
            <StateView state="loading" title={t("common.loading")} />
          ) : (
            <div
              style={{
                display: "grid",
                gridTemplateColumns: "repeat(auto-fit, minmax(290px, 1fr))",
                gap: "1rem",
              }}
            >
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
