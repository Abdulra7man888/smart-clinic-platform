"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  M3ActionMenu,
  M3Badge,
  M3BottomSheet,
  M3Button,
  M3Card,
  M3Chip,
  M3Row,
  M3Select,
  M3StateView,
  M3StatsGrid,
  M3StatusBadge,
  M3Switch,
  M3TextField,
} from "@/components/m3";
import { M3AppShell } from "@/components/m3/M3AppShell";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { formatClinicalDate } from "@/lib/clinical-api";
import type { CarePlanTaskDto, CarePlanTaskStatus, CarePlanTaskType } from "@/lib/ehr-notes-api";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import type { CursorPageMeta } from "@/features/identity-tenancy/types";

type StatusFilter = "All" | CarePlanTaskStatus;

const TASK_TYPE_LABELS: Record<CarePlanTaskType, { en: string; ar: string }> = {
  NurseOutreach: { en: "Nurse Outreach", ar: "متابعة تمريضية" },
  MedicationReminder: { en: "Medication Reminder", ar: "تذكير دوائي" },
  VitalCheck: { en: "Vital Check", ar: "فحص علامات حيوية" },
  FollowUpBooking: { en: "Follow-Up Booking", ar: "حجز متابعة" },
};

const FILTER_LABELS: Record<StatusFilter, { en: string; ar: string }> = {
  All: { en: "All Tasks", ar: "الكل" },
  Pending: { en: "Pending", ar: "قيد الانتظار" },
  InProgress: { en: "In Progress", ar: "قيد التنفيذ" },
  Completed: { en: "Completed", ar: "مكتملة" },
  Skipped: { en: "Skipped", ar: "تم التخطي" },
};

/**
 * SCR-043 — Nurse Care Plan Outreach & Follow-Up Tasks Queue (`/nurse/care-tasks`).
 * Wired live to `GET /care-plan-tasks` (keyset cursor pagination) and `PATCH /care-plan-tasks/{taskId}`.
 */
export function NurseCareTasksScreen() {
  const { locale } = useI18n();
  const { showToast } = useToast();
  const ar = locale === "ar";
  const { accessToken, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();

  const [statusFilter, setStatusFilter] = useState<StatusFilter>("All");
  const [tasks, setTasks] = useState<CarePlanTaskDto[]>([]);
  const [meta, setMeta] = useState<CursorPageMeta | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);

  const [editingTask, setEditingTask] = useState<CarePlanTaskDto | null>(null);
  const [editStatus, setEditStatus] = useState<CarePlanTaskStatus>("Completed");
  const [outcomeNotes, setOutcomeNotes] = useState("");

  const headersRef = useRef(headersCtx);
  headersRef.current = headersCtx;
  const applyAuthRef = useRef(applyAuthResponse);
  applyAuthRef.current = applyAuthResponse;

  const loadTasks = useCallback(
    async (cursor?: string | null, append = false) => {
      if (isHydrating || !accessToken || !activeClinicId) {
        setLoading(false);
        return;
      }
      setLoading(true);
      setError(null);
      try {
        const params = new URLSearchParams({ limit: "30" });
        if (statusFilter !== "All") params.set("status", statusFilter);
        if (cursor) params.set("cursor", cursor);
        const res = await apiRequest<{ data: CarePlanTaskDto[]; meta: CursorPageMeta }>(
          `/care-plan-tasks?${params.toString()}`,
          { ctx: headersRef.current({ breakGlassId: null }), onTokenRefreshed: applyAuthRef.current },
        );
        setTasks((prev) => (append ? [...prev, ...res.data.data] : res.data.data));
        setMeta(res.data.meta);
      } catch (err) {
        setError(humanizeApiError(err, locale).detail);
      } finally {
        setLoading(false);
      }
    },
    [accessToken, activeClinicId, isHydrating, locale, statusFilter],
  );

  useEffect(() => {
    void loadTasks(null, false);
  }, [loadTasks]);

  const updateTask = async (
    task: CarePlanTaskDto,
    nextStatus: CarePlanTaskStatus,
    notes?: string | null,
  ) => {
    setBusyId(task.id);
    try {
      const res = await apiRequest<CarePlanTaskDto>(`/care-plan-tasks/${task.id}`, {
        method: "PATCH",
        body: { status: nextStatus, outcome_notes: notes ?? task.outcome_notes },
        ctx: headersRef.current({ breakGlassId: null }),
        onTokenRefreshed: applyAuthRef.current,
      });
      setTasks((prev) => prev.map((x) => (x.id === task.id ? res.data : x)));
      showToast(
        nextStatus === "Completed"
          ? ar
            ? "اكتملت مهمة المتابعة التمريضية"
            : "Care task marked completed"
          : ar
            ? "تم تحديث حالة المهمة"
            : "Care task updated",
      );
      setEditingTask(null);
    } catch (err) {
      showToast(humanizeApiError(err, locale).detail);
    } finally {
      setBusyId(null);
    }
  };

  const openCount = tasks.filter((t) => t.status === "Pending" || t.status === "InProgress").length;
  const completedCount = tasks.filter((t) => t.status === "Completed").length;

  return (
    <M3AppShell title={ar ? "مهام المتابعة التمريضية" : "Follow-Up Tasks"} activePath="/nurse/care-tasks">
      <div className="grid min-w-0 max-w-full gap-4">
        <M3StatsGrid
          items={[
            { label: ar ? "مهام مفتوحة" : "Open Tasks", value: openCount, detail: ar ? "الوردية الحالية" : "Current shift", tone: "warning" },
            { label: ar ? "مكتملة" : "Completed", value: completedCount, detail: ar ? "تم توثيقها" : "Documented", tone: "success" },
            { label: ar ? "إجمالي القائمة" : "Total Queue", value: tasks.length, detail: ar ? "مهام خطط الرعاية" : "Care plan tasks", tone: "primary" },
            { label: ar ? "التصفية النشطة" : "Active Filter", value: ar ? FILTER_LABELS[statusFilter].ar : FILTER_LABELS[statusFilter].en, detail: ar ? "الحالة" : "Status" },
          ]}
        />

        <div className="flex flex-wrap gap-2" role="group">
          {(["All", "Pending", "InProgress", "Completed", "Skipped"] as const).map((st) => (
            <M3Chip key={st} variant="filter" selected={statusFilter === st} onClick={() => setStatusFilter(st)}>
              {ar ? FILTER_LABELS[st].ar : FILTER_LABELS[st].en}
            </M3Chip>
          ))}
        </div>

        <M3Card
          variant="outlined"
          title={ar ? "قائمة مهام التمريض" : "Shift Task Queue"}
          aside={<M3Badge tone="primary">{tasks.length}</M3Badge>}
        >
          {loading && tasks.length === 0 ? (
            <M3StateView variant="loading" title={ar ? "جارٍ تحميل المهام…" : "Loading care tasks…"} />
          ) : error ? (
            <M3StateView variant="error" description={error} onAction={() => void loadTasks(null, false)} />
          ) : tasks.length === 0 ? (
            <M3StateView
              variant="empty"
              title={ar ? "لا توجد مهام متابعة مطابقة" : "No matching care tasks"}
              description={ar ? "تظهر مهام متابعة خطط الرعاية هنا فور إسنادها من الطبيب." : "Follow-up tasks from patient care plans appear here when assigned."}
            />
          ) : (
            <div className="grid gap-3">
              {tasks.map((item) => {
                const done = item.status === "Completed";
                return (
                  <M3Row
                    key={item.id}
                    icon="monitor_heart"
                    title={item.title}
                    detail={`${ar ? (TASK_TYPE_LABELS[item.task_type]?.ar ?? item.task_type) : (TASK_TYPE_LABELS[item.task_type]?.en ?? item.task_type)} · ${ar ? "الاستحقاق" : "Due"} ${formatClinicalDate(item.due_at, locale)}${item.outcome_notes ? ` · ${item.outcome_notes}` : ""}`}
                    status={<M3StatusBadge status={item.status} locale={locale} />}
                    menu={
                      <M3ActionMenu
                        ariaLabel={ar ? `إجراءات ${item.title}` : `Actions for ${item.title}`}
                        items={[
                          {
                            id: "notes",
                            label: ar ? "توثيق الملاحظة والحالة" : "Update Status & Notes",
                            icon: "edit",
                            onClick: () => {
                              setEditingTask(item);
                              setEditStatus(item.status);
                              setOutcomeNotes(item.outcome_notes ?? "");
                            },
                          },
                          {
                            id: "skip",
                            label: ar ? "تخطي المهمة" : "Mark Skipped",
                            icon: "close",
                            onClick: () => void updateTask(item, "Skipped"),
                          },
                        ]}
                      />
                    }
                    actions={
                      <M3Switch
                        label={done ? (ar ? "مكتملة" : "Completed") : ar ? "تمييز كمكتملة" : "Mark complete"}
                        checked={done}
                        disabled={busyId === item.id}
                        onChange={(checked) => void updateTask(item, checked ? "Completed" : "Pending")}
                        className="min-h-0 w-auto gap-3 py-0"
                      />
                    }
                  />
                );
              })}
              {meta?.has_more && meta.next_cursor && (
                <div className="flex justify-center pt-2">
                  <M3Button variant="outlined" onClick={() => void loadTasks(meta.next_cursor, true)}>
                    {ar ? "تحميل المزيد" : "Load More Tasks"}
                  </M3Button>
                </div>
              )}
            </div>
          )}
        </M3Card>

        <M3BottomSheet
          open={editingTask !== null}
          onClose={() => setEditingTask(null)}
          title={ar ? "تحديث مهمة المتابعة" : "Update Care Task"}
        >
          <div className="grid gap-3">
            <M3Select
              label={ar ? "الحالة" : "Status"}
              value={editStatus}
              onChange={(e) => setEditStatus(e.target.value as CarePlanTaskStatus)}
            >
              <option value="Pending">{ar ? "قيد الانتظار" : "Pending"}</option>
              <option value="InProgress">{ar ? "قيد التنفيذ" : "In Progress"}</option>
              <option value="Completed">{ar ? "مكتملة" : "Completed"}</option>
              <option value="Skipped">{ar ? "تم تخطيها" : "Skipped"}</option>
            </M3Select>
            <M3TextField
              label={ar ? "ملاحظات المتابعة" : "Outcome Notes"}
              value={outcomeNotes}
              onChange={(e) => setOutcomeNotes(e.target.value)}
            />
            <div className="flex gap-2 pt-2">
              <M3Button variant="outlined" fullWidth onClick={() => setEditingTask(null)}>
                {ar ? "إلغاء" : "Cancel"}
              </M3Button>
              <M3Button
                variant="filled"
                fullWidth
                disabled={!editingTask || busyId === editingTask.id}
                onClick={() => {
                  if (editingTask) void updateTask(editingTask, editStatus, outcomeNotes.trim() || null);
                }}
              >
                {ar ? "حفظ" : "Save"}
              </M3Button>
            </div>
          </div>
        </M3BottomSheet>
      </div>
    </M3AppShell>
  );
}
