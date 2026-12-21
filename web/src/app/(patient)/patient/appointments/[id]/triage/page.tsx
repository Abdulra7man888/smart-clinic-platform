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
  VitalsFields,
  vitalsDraftToPayload,
  type QuestionnaireFieldDef,
  type TriageIntakeDto,
  type TriageQuestionnaireDto,
  type TriageSeverity,
  type VitalsDraft,
} from "@/features/ehr-clinical";
import {
  formatLocalDateTime,
  type AppointmentDto,
  type WaitingRoomEntryDto,
} from "@/features/scheduling";

export default function PatientPreVisitTriagePage() {
  const params = useParams<{ id: string }>();
  const appointmentId = params?.id;
  const { user, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t, locale } = useI18n();

  const [appointment, setAppointment] = useState<AppointmentDto | null>(null);
  const [existingTriage, setExistingTriage] = useState<TriageIntakeDto | null>(null);
  const [questionnaires, setQuestionnaires] = useState<TriageQuestionnaireDto[]>([]);
  const [selectedQId, setSelectedQId] = useState<string>("");
  const [answers, setAnswers] = useState<Record<string, unknown>>({});

  const [chiefComplaint, setChiefComplaint] = useState("");
  const [severity, setSeverity] = useState<TriageSeverity>("Moderate");
  const [vitals, setVitals] = useState<VitalsDraft>({ ...EMPTY_VITALS_DRAFT });
  const [deviceChecked, setDeviceChecked] = useState(false);
  const [deviceDetails, setDeviceDetails] = useState<Record<string, unknown>>({});

  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const loadData = useCallback(async () => {
    if (!user || !appointmentId) return;
    setLoading(true);
    setError(null);
    try {
      const baseCtx = headersCtx();
      const apptRes = await apiRequest<AppointmentDto>(`/appointments/${appointmentId}`, {
        ctx: baseCtx,
        onTokenRefreshed: applyAuthResponse,
      });
      const appt = apptRes.data;
      setAppointment(appt);

      const clinicCtx = headersCtx({ clinicId: appt.clinic_id });
      const qParams = new URLSearchParams();
      if (appt.department_id) qParams.set("department_id", appt.department_id);
      const qPath = qParams.toString()
        ? `/triage/questionnaires?${qParams.toString()}`
        : "/triage/questionnaires";

      const [qRes, triageRes] = await Promise.allSettled([
        apiRequest<{ data: TriageQuestionnaireDto[] }>(qPath, {
          ctx: clinicCtx,
          onTokenRefreshed: applyAuthResponse,
        }),
        apiRequest<TriageIntakeDto>(`/appointments/${appointmentId}/triage`, {
          ctx: clinicCtx,
          onTokenRefreshed: applyAuthResponse,
        }),
      ]);

      if (qRes.status === "fulfilled") {
        setQuestionnaires(qRes.value.data.data);
        if (qRes.value.data.data.length > 0) {
          setSelectedQId(qRes.value.data.data[0].id);
        }
      }
      if (triageRes.status === "fulfilled") {
        setExistingTriage(triageRes.value.data);
      } else {
        setExistingTriage(null);
      }
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load appointment triage");
    } finally {
      setLoading(false);
    }
  }, [appointmentId, applyAuthResponse, headersCtx, user]);

  useEffect(() => {
    if (!isHydrating && user) void loadData();
  }, [isHydrating, loadData, user]);

  const activeQuestionnaire = questionnaires.find((q) => q.id === selectedQId) ?? null;

  const runDeviceCheck = async () => {
    const hasMedia =
      typeof navigator !== "undefined" &&
      Boolean(navigator.mediaDevices && navigator.mediaDevices.enumerateDevices);
    let audioInputs = 0;
    let videoInputs = 0;
    if (hasMedia) {
      try {
        const devices = await navigator.mediaDevices.enumerateDevices();
        audioInputs = devices.filter((d) => d.kind === "audioinput").length;
        videoInputs = devices.filter((d) => d.kind === "videoinput").length;
      } catch {
        // Fallback when browser permissions are not yet prompted
      }
    }
    setDeviceDetails({
      online: typeof navigator !== "undefined" ? navigator.onLine : true,
      audio_inputs: audioInputs,
      video_inputs: videoInputs,
      checked_at: new Date().toISOString(),
    });
    setDeviceChecked(true);
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!appointment) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const res = await apiRequest<TriageIntakeDto>(`/appointments/${appointment.id}/triage`, {
        method: "POST",
        body: {
          questionnaire_id: selectedQId || null,
          chief_complaint: chiefComplaint.trim(),
          symptom_severity: severity,
          questionnaire_responses: answers,
          ...vitalsDraftToPayload(vitals),
        },
        ctx: headersCtx({ clinicId: appointment.clinic_id }),
        onTokenRefreshed: applyAuthResponse,
      });
      setExistingTriage(res.data);
      setNotice(t("scr.015.alreadySubmitted"));
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to submit pre-visit triage");
    } finally {
      setBusy(false);
    }
  };

  const handleCheckIn = async () => {
    if (!appointment) return;
    setBusy(true);
    setError(null);
    try {
      const res = await apiRequest<WaitingRoomEntryDto>(
        `/appointments/${appointment.id}/check-in`,
        {
          method: "POST",
          body: {
            device_check_passed: deviceChecked,
            device_check_details: deviceChecked ? deviceDetails : { source: "scr_015" },
          },
          ctx: headersCtx(),
          onTokenRefreshed: applyAuthResponse,
        },
      );
      setNotice(`Checked in — queue position #${res.data.queue_position}.`);
      await loadData();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Check-in failed");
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
    <AppShell title={t("scr.015.title")} screenId="SCR-015">
      <WorkspaceGuard>
        <div style={{ display: "grid", gap: "1.25rem" }}>
          {error && <Banner tone="critical">{error}</Banner>}
          {notice && <Banner tone="success">{notice}</Banner>}
          {loading && <StateView state="loading" title={t("common.loading")} />}

          {!loading && appointment && (
            <>
              <Card
                title={`${appointment.appointment_number} · ${appointment.visit_type}`}
                subtitle={`${formatLocalDateTime(appointment.scheduled_start_at)} — ${t("scr.015.subtitle")}`}
              >
                <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap", alignItems: "center" }}>
                  <StatusBadge label={appointment.status} tone="neutral" />
                  {existingTriage && (
                    <StatusBadge
                      label={`${existingTriage.symptom_severity} · ${existingTriage.vitals_source}`}
                      tone={severityTone(existingTriage.symptom_severity)}
                    />
                  )}
                  <Link href="/patient/appointments">
                    <Button variant="outlined">{t("scr.010.myAppointments")}</Button>
                  </Link>
                </div>
              </Card>

              {existingTriage ? (
                <Card title={t("scr.015.alreadySubmitted")} subtitle={existingTriage.ai_intake_summary ?? undefined}>
                  <div style={{ display: "grid", gap: "0.75rem" }}>
                    <div>
                      <strong>{t("scr.015.chiefComplaint")}:</strong> {existingTriage.chief_complaint}
                    </div>
                    {(existingTriage.bp_systolic != null ||
                      existingTriage.heart_rate_bpm != null ||
                      existingTriage.temperature_c != null ||
                      existingTriage.spo2_percent != null) && (
                      <div style={{ fontSize: "0.875rem", color: "var(--m3-on-surface-variant)" }}>
                        {existingTriage.bp_systolic != null && existingTriage.bp_diastolic != null
                          ? `BP ${existingTriage.bp_systolic}/${existingTriage.bp_diastolic} mmHg `
                          : ""}
                        {existingTriage.heart_rate_bpm != null
                          ? `· HR ${existingTriage.heart_rate_bpm} bpm `
                          : ""}
                        {existingTriage.temperature_c != null
                          ? `· Temp ${existingTriage.temperature_c.toFixed(1)} °C `
                          : ""}
                        {existingTriage.spo2_percent != null
                          ? `· SpO₂ ${existingTriage.spo2_percent}%`
                          : ""}
                      </div>
                    )}
                    {existingTriage.urgent_flag && (
                      <Banner tone="critical">
                        {existingTriage.urgent_notes || t("vitals.redFlagPrefix")}
                      </Banner>
                    )}
                    {appointment.status === "Scheduled" && (
                      <div>
                        <Button disabled={busy} onClick={() => void handleCheckIn()}>
                          {t("scr.015.checkInNow")}
                        </Button>
                      </div>
                    )}
                  </div>
                </Card>
              ) : (
                <form onSubmit={(e) => void handleSubmit(e)} style={{ display: "grid", gap: "1.25rem" }}>
                  <Card title={t("scr.015.questionnaire")}>
                    <div style={{ display: "grid", gap: "0.85rem" }}>
                      {questionnaires.length > 0 && (
                        <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
                          <span style={{ fontWeight: 600 }}>{t("scr.015.questionnaire")}</span>
                          <select
                            className="m3-input"
                            value={selectedQId}
                            onChange={(e) => {
                              setSelectedQId(e.target.value);
                              setAnswers({});
                            }}
                          >
                            {questionnaires.map((q) => (
                              <option key={q.id} value={q.id}>
                                {locale === "ar" && q.name_ar ? q.name_ar : q.name} (v{q.version})
                              </option>
                            ))}
                          </select>
                        </label>
                      )}

                      <TextField
                        label={t("scr.015.chiefComplaint")}
                        value={chiefComplaint}
                        onChange={(e) => setChiefComplaint(e.target.value)}
                        required
                        minLength={3}
                        placeholder="Describe your primary symptoms and duration..."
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

                      {activeQuestionnaire?.questions_schema.map((field: QuestionnaireFieldDef) => {
                        const fieldLabel =
                          locale === "ar" && field.label_ar ? field.label_ar : field.label;
                        if (field.type === "boolean") {
                          return (
                            <label
                              key={field.id}
                              style={{ display: "flex", alignItems: "center", gap: "0.5rem", fontSize: "0.9rem" }}
                            >
                              <input
                                type="checkbox"
                                checked={Boolean(answers[field.id])}
                                onChange={(e) =>
                                  setAnswers((prev) => ({ ...prev, [field.id]: e.target.checked }))
                                }
                              />
                              <span>{fieldLabel}</span>
                            </label>
                          );
                        }
                        if (field.type === "select" && field.options?.length) {
                          return (
                            <label
                              key={field.id}
                              style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}
                            >
                              <span style={{ fontWeight: 600 }}>{fieldLabel}</span>
                              <select
                                className="m3-input"
                                value={String(answers[field.id] ?? "")}
                                onChange={(e) =>
                                  setAnswers((prev) => ({ ...prev, [field.id]: e.target.value }))
                                }
                              >
                                <option value="">—</option>
                                {field.options.map((opt) => (
                                  <option key={opt} value={opt}>
                                    {opt}
                                  </option>
                                ))}
                              </select>
                            </label>
                          );
                        }
                        return (
                          <TextField
                            key={field.id}
                            label={fieldLabel}
                            type={field.type === "number" ? "number" : "text"}
                            required={Boolean(field.required)}
                            value={String(answers[field.id] ?? "")}
                            onChange={(e) =>
                              setAnswers((prev) => ({
                                ...prev,
                                [field.id]:
                                  field.type === "number"
                                    ? e.target.value === ""
                                      ? ""
                                      : Number(e.target.value)
                                    : e.target.value,
                              }))
                            }
                          />
                        );
                      })}
                    </div>
                  </Card>

                  <Card title={t("scr.015.selfVitals")}>
                    <VitalsFields
                      value={vitals}
                      severity={severity}
                      onChange={setVitals}
                      disabled={busy}
                      labels={vitalsLabels}
                    />
                  </Card>

                  <Card title={t("scr.015.deviceCheck")}>
                    <div style={{ display: "grid", gap: "0.75rem" }}>
                      {deviceChecked && <Banner tone="success">{t("scr.015.deviceReady")}</Banner>}
                      <div>
                        <Button type="button" variant="tonal" onClick={() => void runDeviceCheck()}>
                          {t("scr.015.runDeviceCheck")}
                        </Button>
                      </div>
                    </div>
                  </Card>

                  <div style={{ display: "flex", gap: "0.75rem", flexWrap: "wrap" }}>
                    <Button type="submit" disabled={busy || chiefComplaint.trim().length < 3}>
                      {t("scr.015.submitTriage")}
                    </Button>
                  </div>
                </form>
              )}

              <Card>
                <AttachmentUploader
                  patientId={appointment.patient_id}
                  clinicId={appointment.clinic_id}
                  defaultCategory="SymptomPhoto"
                />
              </Card>
            </>
          )}
        </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
