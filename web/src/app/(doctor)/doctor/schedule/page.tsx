"use client";

import React, { useCallback, useEffect, useState } from "react";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import type { BranchDto } from "@/features/identity-tenancy/types";
import {
  CreateScheduleOverrideForm,
  CreateScheduleTemplateForm,
  DAY_OF_WEEK_LABELS,
  type ScheduleOverrideDto,
  type ScheduleTemplateDto,
} from "@/features/scheduling";

export default function DoctorSchedulePage() {
  const { user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t } = useI18n();
  const [branches, setBranches] = useState<BranchDto[]>([]);
  const [templates, setTemplates] = useState<ScheduleTemplateDto[]>([]);
  const [overrides, setOverrides] = useState<ScheduleOverrideDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const loadAll = useCallback(async () => {
    if (!user || !activeClinicId) return;
    setLoading(true);
    setError(null);
    try {
      const ctx = headersCtx();
      const [bRes, tRes, oRes] = await Promise.all([
        apiRequest<{ data: BranchDto[] }>(`/discovery/branches?clinic_id=${activeClinicId}`, {
          ctx,
          onTokenRefreshed: applyAuthResponse,
        }),
        apiRequest<{ data: ScheduleTemplateDto[] }>("/doctors/me/schedule-templates", {
          ctx,
          onTokenRefreshed: applyAuthResponse,
        }),
        apiRequest<{ data: ScheduleOverrideDto[] }>("/doctors/me/schedule-overrides", {
          ctx,
          onTokenRefreshed: applyAuthResponse,
        }),
      ]);
      setBranches(bRes.data.data);
      setTemplates(tRes.data.data);
      setOverrides(oRes.data.data);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load schedule");
    } finally {
      setLoading(false);
    }
  }, [activeClinicId, applyAuthResponse, headersCtx, user]);

  useEffect(() => {
    if (!isHydrating && user && activeClinicId) void loadAll();
  }, [activeClinicId, isHydrating, loadAll, user]);

  const runAction = async (fn: () => Promise<void>, successMsg: string) => {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await fn();
      setNotice(successMsg);
      await loadAll();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Schedule update failed");
    } finally {
      setBusy(false);
    }
  };

  const branchName = (id: string | null) =>
    id ? branches.find((b) => b.id === id)?.name ?? id.slice(0, 8) : "All Branches";

  return (
    <AppShell title={t("scr.029.title")} screenId="SCR-029">
      <WorkspaceGuard requireClinic>
        <div style={{ display: "grid", gap: "1.25rem" }}>
          {error && <Banner tone="critical">{error}</Banner>}
          {notice && <Banner tone="success">{notice}</Banner>}
          {loading && <StateView state="loading" title="Loading weekly schedule templates & overrides..." />}

          {!loading && (
            <>
              <Card
                title={`Recurring Weekly Templates (${templates.length})`}
                subtitle="Every change automatically invalidates the real-time slot cache for patients."
              >
                <div style={{ display: "grid", gap: "0.55rem", marginBottom: "1rem" }}>
                  {templates.length === 0 ? (
                    <p style={{ margin: 0, color: "var(--m3-on-surface-variant)" }}>
                      No weekly shifts configured yet. Add your first shift template below.
                    </p>
                  ) : (
                    templates.map((t) => (
                      <div
                        key={t.id}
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
                          <strong>{DAY_OF_WEEK_LABELS[t.day_of_week] ?? `Day ${t.day_of_week}`}</strong> ·{" "}
                          {t.start_time_local.slice(0, 5)} – {t.end_time_local.slice(0, 5)}
                          <div style={{ fontSize: "0.82rem", color: "var(--m3-on-surface-variant)" }}>
                            {branchName(t.branch_id)} · {t.slot_duration_minutes}m slot + {t.buffer_minutes}m buffer ·{" "}
                            {t.allowed_visit_types.join(", ")}
                          </div>
                        </div>
                        <div style={{ display: "flex", gap: "0.5rem", alignItems: "center" }}>
                          <StatusBadge label={t.is_active ? "Active" : "Paused"} tone={t.is_active ? "success" : "warning"} />
                          <Button
                            variant="outlined"
                            disabled={busy}
                            onClick={() =>
                              void runAction(async () => {
                                await apiRequest(`/doctors/me/schedule-templates/${t.id}`, {
                                  method: "PATCH",
                                  body: {
                                    branch_id: t.branch_id,
                                    day_of_week: t.day_of_week,
                                    start_time_local: t.start_time_local,
                                    end_time_local: t.end_time_local,
                                    slot_duration_minutes: t.slot_duration_minutes,
                                    buffer_minutes: t.buffer_minutes,
                                    allowed_visit_types: t.allowed_visit_types,
                                    effective_from: t.effective_from,
                                    effective_until: t.effective_until,
                                    is_active: !t.is_active,
                                  },
                                  ctx: headersCtx(),
                                  onTokenRefreshed: applyAuthResponse,
                                });
                              }, `Shift ${!t.is_active ? "activated" : "paused"}.`)
                            }
                          >
                            {t.is_active ? "Pause" : "Activate"}
                          </Button>
                          <Button
                            variant="critical"
                            disabled={busy}
                            onClick={() =>
                              void runAction(async () => {
                                await apiRequest(`/doctors/me/schedule-templates/${t.id}`, {
                                  method: "DELETE",
                                  ctx: headersCtx(),
                                  onTokenRefreshed: applyAuthResponse,
                                });
                              }, "Schedule template removed.")
                            }
                          >
                            Delete
                          </Button>
                        </div>
                      </div>
                    ))
                  )}
                </div>

                <CreateScheduleTemplateForm
                  branches={branches}
                  busy={busy}
                  onSubmit={(payload) =>
                    runAction(async () => {
                      await apiRequest("/doctors/me/schedule-templates", {
                        method: "POST",
                        body: payload,
                        ctx: headersCtx(),
                        onTokenRefreshed: applyAuthResponse,
                      });
                    }, "Weekly schedule template created.")
                  }
                />
              </Card>

              <Card
                title={`Date-Specific Overrides (${overrides.length})`}
                subtitle="Block holidays/leave or open one-off extra clinic shifts."
              >
                <div style={{ display: "grid", gap: "0.55rem", marginBottom: "1rem" }}>
                  {overrides.map((ov) => (
                    <div
                      key={ov.id}
                      style={{
                        display: "flex",
                        justifyContent: "space-between",
                        alignItems: "center",
                        flexWrap: "wrap",
                        gap: "0.75rem",
                        padding: "0.6rem 0",
                        borderBottom: "1px solid var(--m3-outline-variant)",
                      }}
                    >
                      <div>
                        <strong>{ov.override_date}</strong> ·{" "}
                        {ov.start_time_local && ov.end_time_local
                          ? `${ov.start_time_local.slice(0, 5)} – ${ov.end_time_local.slice(0, 5)}`
                          : "Full Day"}
                        <div style={{ fontSize: "0.82rem", color: "var(--m3-on-surface-variant)" }}>
                          {branchName(ov.branch_id)} {ov.reason ? `· ${ov.reason}` : ""}
                        </div>
                      </div>
                      <div style={{ display: "flex", gap: "0.5rem", alignItems: "center" }}>
                        <StatusBadge
                          label={ov.is_available ? "Extra Shift" : "Blocked / Leave"}
                          tone={ov.is_available ? "success" : "critical"}
                        />
                        <Button
                          variant="outlined"
                          disabled={busy}
                          onClick={() =>
                            void runAction(async () => {
                              await apiRequest(`/doctors/me/schedule-overrides/${ov.id}`, {
                                method: "DELETE",
                                ctx: headersCtx(),
                                onTokenRefreshed: applyAuthResponse,
                              });
                            }, "Schedule override removed.")
                          }
                        >
                          Remove
                        </Button>
                      </div>
                    </div>
                  ))}
                </div>

                <CreateScheduleOverrideForm
                  branches={branches}
                  busy={busy}
                  onSubmit={(payload) =>
                    runAction(async () => {
                      await apiRequest("/doctors/me/schedule-overrides", {
                        method: "POST",
                        body: payload,
                        ctx: headersCtx(),
                        onTokenRefreshed: applyAuthResponse,
                      });
                    }, "Schedule override saved.")
                  }
                />
              </Card>
            </>
          )}
        </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
