"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import { M3Badge, M3Card, M3StateView, M3StatusBadge, M3Switch } from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import type { CarePlanDto, CarePlanTaskDto } from "@/lib/ehr-notes-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import { L, PatientShell } from "./patient-shared";

/**
 * SCR-021 — Patient Care Plans & Daily Health Goals (`/patient/records/care-plans`).
 * Wired live to `GET /patients/{patientId}/care-plans` and `PATCH /care-plan-tasks/{taskId}`.
 */
export function PatientCarePlansScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const { accessToken, user, activePatientProfileId, headersCtx, applyAuthResponse, isHydrating } =
    useAuth();

  const patientId = activePatientProfileId ?? user?.patient_id ?? null;

  const [plans, setPlans] = useState<CarePlanDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busyTaskId, setBusyTaskId] = useState<string | null>(null);

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadCarePlans = useCallback(async () => {
    if (isHydrating || !accessToken || !patientId) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const res = await apiRequest<{ data: CarePlanDto[] }>(
        `/patients/${patientId}/care-plans`,
        { ctx: headersRef.current(), onTokenRefreshed: applyAuthRef.current },
      );
      setPlans(res.data.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [accessToken, isHydrating, locale, patientId]);

  useEffect(() => {
    void loadCarePlans();
  }, [loadCarePlans]);

  const toggleTask = async (planId: string, task: CarePlanTaskDto, checked: boolean) => {
    const nextStatus = checked ? "Completed" : "Pending";
    setBusyTaskId(task.id);
    try {
      const res = await apiRequest<CarePlanTaskDto>(`/care-plan-tasks/${task.id}`, {
        method: "PATCH",
        body: { status: nextStatus },
        ctx: headersRef.current(),
        onTokenRefreshed: applyAuthRef.current,
      });
      setPlans((prev) =>
        prev.map((p) =>
          p.id === planId
            ? { ...p, tasks: p.tasks.map((t) => (t.id === task.id ? res.data : t)) }
            : p,
        ),
      );
      showToast(
        checked
          ? L(locale, "Goal marked as completed", "تم تمييز الهدف كمكتمل")
          : L(locale, "Goal reopened", "تمت إعادة فتح الهدف"),
      );
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusyTaskId(null);
    }
  };

  return (
    <PatientShell
      activePath="/patient/records/timeline"
      title={L(locale, "Care Plan & Goals", "خطة الرعاية والأهداف")}
    >
      <div className="grid min-w-0 max-w-full gap-4">
        {loading ? (
          <M3StateView variant="loading" title={L(locale, "Loading care plans…", "جارٍ تحميل خطط الرعاية…")} />
        ) : error ? (
          <M3StateView variant="error" description={error} onAction={() => void loadCarePlans()} />
        ) : plans.length === 0 ? (
          <M3StateView
            variant="empty"
            title={L(locale, "No active care plans yet", "لا توجد خطط رعاية نشطة بعد")}
            description={L(
              locale,
              "When your doctor creates a follow-up care plan after a visit, your daily health goals and instructions will appear here.",
              "عندما ينشئ طبيبك خطة رعاية بعد الزيارة ستظهر أهدافك اليومية وإرشاداتك هنا.",
            )}
          />
        ) : (
          plans.map((plan) => {
            const doneCount = plan.tasks.filter((t) => t.status === "Completed").length;
            return (
              <div
                key={plan.id}
                className="grid gap-4 @min-[760px]:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]"
              >
                <M3Card
                  variant="outlined"
                  title={plan.title}
                  aside={
                    <div className="flex items-center gap-2">
                      <M3StatusBadge status={plan.status} locale={locale} />
                      {plan.tasks.length > 0 && (
                        <M3Badge tone="success">
                          {doneCount}/{plan.tasks.length}
                        </M3Badge>
                      )}
                    </div>
                  }
                >
                  <div className="grid gap-1">
                    {plan.tasks.length === 0 ? (
                      plan.goals.map((g, idx) => (
                        <p key={idx} className="py-1.5 text-body-md text-on-surface">
                          • {String(g.title ?? g.goal ?? "")}
                          {g.cadence ? ` — ${String(g.cadence)}` : ""}
                        </p>
                      ))
                    ) : (
                      plan.tasks.map((task) => (
                        <M3Switch
                          key={task.id}
                          label={task.title}
                          description={task.instructions ?? undefined}
                          checked={task.status === "Completed"}
                          disabled={busyTaskId === task.id}
                          onChange={(checked) => void toggleTask(plan.id, task, checked)}
                        />
                      ))
                    )}
                  </div>
                </M3Card>

                <M3Card variant="outlined" title={L(locale, "Doctor's Guidance", "توجيه الطبيب")}>
                  <div className="grid gap-2">
                    <p className="text-body-md text-on-surface-variant">
                      {plan.lifestyle_instructions ??
                        L(
                          locale,
                          "Follow your prescribed schedule and mark each daily health goal as you complete it.",
                          "اتبع جدولك العلاجي وحدّد كل هدف صحي يومي عند إكماله.",
                        )}
                    </p>
                    {plan.follow_up_due_date && (
                      <p className="text-label-md text-primary">
                        {L(locale, `Next follow-up target: ${plan.follow_up_due_date}`, `موعد المتابعة المستهدف: ${plan.follow_up_due_date}`)}
                      </p>
                    )}
                  </div>
                </M3Card>
              </div>
            );
          })
        )}
      </div>
    </PatientShell>
  );
}
