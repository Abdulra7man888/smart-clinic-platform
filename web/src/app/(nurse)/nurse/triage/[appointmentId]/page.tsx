"use client";

import React, { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import { useParams } from "next/navigation";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge, TextField } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import {
  AttachmentUploader,
  EMPTY_VITALS_DRAFT,
  severityTone,
  triageToVitalsDraft,
  VitalsFields,
  vitalsDraftToPayload,
  type TriageIntakeDto,
  type TriageSeverity,
  type VitalsDraft,
} from "@/features/ehr-clinical";
import { NurseVitalsHubScreen } from "@/features/nurse/NurseVitalsHubScreen";
import { formatLocalDateTime, type AppointmentDto } from "@/features/scheduling";
import type { WaitingRoomEntryDto } from "@/features/consultations/types";

export default function NurseTriageEditorPage() {
  const params = useParams<{ appointmentId: string }>();
  const appointmentId = params?.appointmentId;
  if (appointmentId === "vitals") {
    return <NurseVitalsHubScreen />;
  }
  return <NurseTriageAppointmentEditor appointmentId={appointmentId} />;
}

function NurseTriageAppointmentEditor({ appointmentId }: { appointmentId?: string }) {
  const { user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t } = useI18n();

  const [appointment, setAppointment] = useState<AppointmentDto | null>(null);
  const [waitingEntry, setWaitingEntry] = useState<WaitingRoomEntryDto | null>(null);
  const [triage, setTriage] = useState<TriageIntakeDto | null>(null);
  const [etag, setEtag] = useState<string | null>(null);

  const [chiefComplaint, setChiefComplaint] = useState("");
  const [severity, setSeverity] = useState<TriageSeverity>("Moderate");
  const [vitals, setVitals] = useState<VitalsDraft>({ ...EMPTY_VITALS_DRAFT });
  const [urgentFlag, setUrgentFlag] = useState(false);
  const [urgentNotes, setUrgentNotes] = useState("");

  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [conflict, setConflict] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const loadRecord = useCallback(async () => {
    if (!user || !activeClinicId || !appointmentId) return;
    setLoading(true);
    setError(null);
    setConflict(false);
    try {
      const ctx = headersCtx();
      const apptRes = await apiRequest<AppointmentDto>(`/appointments/${appointmentId}`, {
        ctx,
        onTokenRefreshed: applyAuthResponse,
      });
      setAppointment(apptRes.data);

      try {
        const wrRes = await apiRequest<WaitingRoomEntryDto>(
          `/appointments/${appointmentId}/waiting-room`,
          { ctx, onTokenRefreshed: applyAuthResponse },
        );
        setWaitingEntry(wrRes.data);
      } catch (wrErr) {
        if (wrErr instanceof ApiClientError && wrErr.problem.status === 404) {
          setWaitingEntry(null);
        }
      }

      try {
        const triageRes = await apiRequest<TriageIntakeDto>(
          `/appointments/${appointmentId}/triage`,
          { ctx, onTokenRefreshed: applyAuthResponse },
        );
        setTriage(triageRes.data);
        setEtag(triageRes.etag);
        setChiefComplaint(triageRes.data.chief_complaint);
        setSeverity(triageRes.data.symptom_severity);
        setVitals(triageToVitalsDraft(triageRes.data));
        setUrgentFlag(triageRes.data.urgent_flag);
        setUrgentNotes(triageRes.data.urgent_notes ?? "");
      } catch (innerErr) {
        if (innerErr instanceof ApiClientError && innerErr.problem.status === 404) {
          setTriage(null);
          setEtag(null);
          setVitals({ ...EMPTY_VITALS_DRAFT });
        } else {
          throw innerErr;
        }
      }
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load triage record");
    } finally {
      setLoading(false);
    }
  }, [activeClinicId, appointmentId, applyAuthResponse, headersCtx, user]);

  useEffect(() => {
    if (!isHydrating && user && activeClinicId) void loadRecord();
  }, [activeClinicId, isHydrating, loadRecord, user]);

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!appointmentId) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    setConflict(false);
    try {
      const res = await apiRequest<TriageIntakeDto>(`/appointments/${appointmentId}/triage`, {
        method: "PATCH",
        body: {
          chief_complaint: chiefComplaint.trim(),
          symptom_severity: severity,
          questionnaire_responses: triage?.questionnaire_responses ?? {},
          ...vitalsDraftToPayload(vitals),
          urgent_flag: urgentFlag,
          urgent_notes: urgentNotes.trim() || null,
        },
        ctx: headersCtx({ ifMatch: etag ?? undefined }),
        onTokenRefreshed: applyAuthResponse,
      });
      setTriage(res.data);
      setEtag(res.etag);
      setUrgentFlag(res.data.urgent_flag);
      setUrgentNotes(res.data.urgent_notes ?? "");
      setNotice("Clinical vitals saved as NurseVerified.");
    } catch (err) {
      if (err instanceof ApiClientError && err.problem.status === 412) {
        setConflict(true);
      } else {
        setError(err instanceof ApiClientError ? err.problem.detail : "Failed to save nurse vitals");
      }
    } finally {
      setBusy(false);
    }
  };

  const handleMarkReady = async () => {
    if (!waitingEntry) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const res = await apiRequest<WaitingRoomEntryDto>(
        `/waiting-room/${waitingEntry.id}/mark-ready`,
        {
          method: "POST",
          ctx: headersCtx(),
          onTokenRefreshed: applyAuthResponse,
        },
      );
      setWaitingEntry(res.data);
      setNotice("Patient marked ReadyForDoctor and doctor notified via WebSocket.");
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to mark patient ready");
    } finally {
      setBusy(false);
    }
  };

  const vitalsLabels = {
    bpSystolic: t("vitals.bpSystolic"),
    bpDiastolic: t("vitals.bpDiastolic"),
    heartRate: t("vitals.heartRate"),
    temperature: t("vitals.temperature"),
    respRate: t("vitals.respRate"),
    spo2: t("vitals.spo2"),
    weight: t("vitals.weight"),
    height: t("vitals.height"),
    bmiLabel: t("vitals.bmi"),
    redFlagPrefix: t("vitals.redFlagPrefix"),
  };

  return (
    <AppShell title={t("scr.042.title")} screenId="SCR-042">
      <WorkspaceGuard requireClinic>
        <div style={{ display: "grid", gap: "1.25rem" }}>
          {error && <Banner tone="critical">{error}</Banner>}
          {notice && <Banner tone="success">{notice}</Banner>}
          {conflict && (
            <Banner
              tone="warning"
              action={
                <Button variant="tonal" onClick={() => void loadRecord()}>
                  {t("scr.042.reloadLatest")}
                </Button>
              }
            >
              {t("scr.042.conflictTitle")}
            </Banner>
          )}

          {loading && <StateView state="loading" title={t("common.loading")} />}

          {!loading && appointment && (
            <>
              <Card
                title={`${appointment.appointment_number} · ${appointment.visit_type}`}
                subtitle={`${formatLocalDateTime(appointment.scheduled_start_at)} — ${t("scr.042.subtitle")}`}
              >
                <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap", alignItems: "center" }}>
                  <StatusBadge label={appointment.status} tone="neutral" />
                  {triage && (
                    <>
                      <StatusBadge
                        label={triage.symptom_severity}
                        tone={severityTone(triage.symptom_severity)}
                      />
                      <StatusBadge
                        label={triage.vitals_source}
                        tone={triage.vitals_source === "NurseVerified" ? "success" : "warning"}
                      />
                    </>
                  )}
                  {etag && <StatusBadge label={`ETag ${etag}`} tone="neutral" />}
                  <Link href="/nurse">
                    <Button variant="outlined">{t("scr.042.backToBoard")}</Button>
                  </Link>
                </div>
              </Card>

              {triage?.ai_intake_summary && (
                <Card title={t("scr.042.aiSummary")}>
                  <p style={{ margin: 0, lineHeight: 1.5 }}>{triage.ai_intake_summary}</p>
                </Card>
              )}

              <form onSubmit={(e) => void handleSave(e)} style={{ display: "grid", gap: "1.25rem" }}>
                <Card title={t("scr.015.chiefComplaint")}>
                  <div style={{ display: "grid", gap: "0.85rem" }}>
                    <TextField
                      label={t("scr.015.chiefComplaint")}
                      value={chiefComplaint}
                      onChange={(e) => setChiefComplaint(e.target.value)}
                      required
                      minLength={3}
                    />
                    <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
                      <span style={{ fontWeight: 600 }}>{t("scr.015.severity")}</span>
                      <select
                        className="m3-input"
                        value={severity}
                        onChange={(e) => setSeverity(e.target.value as TriageSeverity)}
                      >
                        <option value="Mild">Mild</option>
                        <option value="Moderate">Moderate</option>
                        <option value="Severe">Severe</option>
                        <option value="Critical">Critical</option>
                      </select>
                    </label>
                  </div>
                </Card>

                <Card title={t("scr.042.title")}>
                  <VitalsFields
                    value={vitals}
                    severity={severity}
                    onChange={setVitals}
                    disabled={busy}
                    labels={vitalsLabels}
                  />
                </Card>

                <Card title={t("scr.042.urgentFlag")}>
                  <div style={{ display: "grid", gap: "0.75rem" }}>
                    <label style={{ display: "flex", alignItems: "center", gap: "0.5rem", fontWeight: 600 }}>
                      <input
                        type="checkbox"
                        checked={urgentFlag}
                        onChange={(e) => setUrgentFlag(e.target.checked)}
                      />
                      <span>{t("scr.042.urgentFlag")}</span>
                    </label>
                    <TextField
                      label={t("scr.042.urgentNotes")}
                      value={urgentNotes}
                      onChange={(e) => setUrgentNotes(e.target.value)}
                      placeholder="Escalation rationale for attending physician..."
                    />
                  </div>
                </Card>

                <div className="flex flex-wrap gap-2">
                  <Button type="submit" disabled={busy || chiefComplaint.trim().length < 3}>
                    {t("scr.042.saveVerified")}
                  </Button>
                  {waitingEntry && waitingEntry.status !== "ReadyForDoctor" && (
                    <Button
                      type="button"
                      variant="tonal"
                      disabled={busy}
                      onClick={() => void handleMarkReady()}
                    >
                      Mark Ready for Doctor
                    </Button>
                  )}
                </div>
              </form>

              <Card>
                <AttachmentUploader
                  patientId={appointment.patient_id}
                  clinicId={appointment.clinic_id}
                  defaultCategory="ExternalRecord"
                />
              </Card>
            </>
          )}
        </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
