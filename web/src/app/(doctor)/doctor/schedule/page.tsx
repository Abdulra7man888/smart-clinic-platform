"use client";

import React, { useCallback, useEffect, useState } from "react";
import {
  M3ActionMenu,
  M3BottomSheet,
  M3Button,
  M3Card,
  M3Dialog,
  M3Row,
  M3SafetyBanner,
  M3StateView,
  M3StatusBadge,
  M3TextField,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import { AppShell } from "@/ui/AppShell";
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
  const { locale, t } = useI18n();
  const { showToast } = useToast();
  const ar = locale === "ar";
  const [branches, setBranches] = useState<BranchDto[]>([]);
  const [templates, setTemplates] = useState<ScheduleTemplateDto[]>([]);
  const [overrides, setOverrides] = useState<ScheduleOverrideDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [editTpl, setEditTpl] = useState<ScheduleTemplateDto | null>(null);
  const [editStart, setEditStart] = useState("09:00");
  const [editEnd, setEditEnd] = useState("17:00");
  const [editSlot, setEditSlot] = useState("20");
  const [editBuffer, setEditBuffer] = useState("5");
  const [deleteConfirm, setDeleteConfirm] = useState<{ kind: "template" | "override"; id: string; label: string } | null>(null);

  const loadAll = useCallback(async () => {
    if (!user || !activeClinicId) return;
    setLoading(true);
    setError(null);
    try {
      const ctx = headersCtx();
      const [bRes, tRes, oRes] = await Promise.all([
        apiRequest<{ data: BranchDto[] }>(`/discovery/branches?clinic_id=${activeClinicId}`, { ctx, onTokenRefreshed: applyAuthResponse }),
        apiRequest<{ data: ScheduleTemplateDto[] }>("/doctors/me/schedule-templates", { ctx, onTokenRefreshed: applyAuthResponse }),
        apiRequest<{ data: ScheduleOverrideDto[] }>("/doctors/me/schedule-overrides", { ctx, onTokenRefreshed: applyAuthResponse }),
      ]);
      setBranches(bRes.data.data);
      setTemplates(tRes.data.data);
      setOverrides(oRes.data.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [activeClinicId, applyAuthResponse, headersCtx, locale, user]);

  useEffect(() => {
    if (!isHydrating && user && activeClinicId) void loadAll();
  }, [activeClinicId, isHydrating, loadAll, user]);

  const runAction = async (fn: () => Promise<void>, successMsg: string) => {
    setBusy(true);
    setError(null);
    try {
      await fn();
      showToast(successMsg);
      await loadAll();
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  const branchName = (id: string | null) =>
    id ? branches.find((b) => b.id === id)?.name ?? id.slice(0, 8) : ar ? "جميع الفروع" : "All Branches";

  const openEditTemplate = (tpl: ScheduleTemplateDto) => {
    setEditTpl(tpl);
    setEditStart(tpl.start_time_local.slice(0, 5));
    setEditEnd(tpl.end_time_local.slice(0, 5));
    setEditSlot(String(tpl.slot_duration_minutes));
    setEditBuffer(String(tpl.buffer_minutes));
  };

  return (
    <AppShell title={t("scr.029.title")}>
      <WorkspaceGuard requireClinic>
        <div className="grid gap-5">
          {error && <M3SafetyBanner variant="critical" title={error} />}
          {loading && <M3StateView variant="loading" title={ar ? "جارٍ تحميل أوقات العمل…" : "Loading weekly schedule…"} />}

          {!loading && (
            <>
              <M3Card
                variant="outlined"
                title={ar ? `الورديات الأسبوعية المتكررة (${templates.length})` : `Recurring Weekly Shifts (${templates.length})`}
              >
                <div className="mb-4 grid gap-3">
                  {templates.length === 0 ? (
                    <p className="text-body-md text-on-surface-variant">
                      {ar ? "لا توجد ورديات أسبوعية بعد. أضف أول وردية أدناه." : "No weekly shifts configured yet. Add your first shift below."}
                    </p>
                  ) : (
                    templates.map((tpl) => {
                      const dayLabel = DAY_OF_WEEK_LABELS[tpl.day_of_week] ?? `Day ${tpl.day_of_week}`;
                      return (
                        <M3Row
                          key={tpl.id}
                          icon="calendar"
                          title={`${dayLabel} · ${tpl.start_time_local.slice(0, 5)} – ${tpl.end_time_local.slice(0, 5)}`}
                          detail={`${branchName(tpl.branch_id)} · ${tpl.slot_duration_minutes}m slot + ${tpl.buffer_minutes}m buffer · ${tpl.allowed_visit_types.join(", ")}`}
                          status={<M3StatusBadge status={tpl.is_active ? "Active" : "Pending"} locale={locale} />}
                          menu={
                            <M3ActionMenu
                              ariaLabel={ar ? `إجراءات وردية ${dayLabel}` : `Shift actions for ${dayLabel}`}
                              items={[
                                { id: "edit", label: ar ? "تعديل الوردية" : "Edit Shift", icon: "edit", disabled: busy, onClick: () => openEditTemplate(tpl) },
                                {
                                  id: "toggle",
                                  label: tpl.is_active ? (ar ? "إيقاف مؤقت" : "Pause Shift") : ar ? "تفعيل الوردية" : "Activate Shift",
                                  icon: "schedule",
                                  disabled: busy,
                                  onClick: () =>
                                    void runAction(async () => {
                                      await apiRequest(`/doctors/me/schedule-templates/${tpl.id}`, {
                                        method: "PATCH",
                                        body: { ...tpl, is_active: !tpl.is_active },
                                        ctx: headersCtx(),
                                        onTokenRefreshed: applyAuthResponse,
                                      });
                                    }, ar ? "تم تحديث حالة الوردية" : `Shift ${!tpl.is_active ? "activated" : "paused"}`),
                                },
                                {
                                  id: "delete",
                                  label: ar ? "حذف الوردية" : "Delete Shift",
                                  icon: "delete",
                                  danger: true,
                                  disabled: busy,
                                  onClick: () =>
                                    setDeleteConfirm({
                                      kind: "template",
                                      id: tpl.id,
                                      label: `${dayLabel} (${tpl.start_time_local.slice(0, 5)}–${tpl.end_time_local.slice(0, 5)})`,
                                    }),
                                },
                              ]}
                            />
                          }
                        />
                      );
                    })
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
                    }, ar ? "تم إنشاء الوردية الأسبوعية" : "Weekly shift created")
                  }
                />
              </M3Card>

              <M3Card
                variant="outlined"
                title={ar ? `استثناءات التواريخ والإجازات (${overrides.length})` : `Date Exceptions & Leave (${overrides.length})`}
              >
                <div className="mb-4 grid gap-3">
                  {overrides.map((ov) => (
                    <M3Row
                      key={ov.id}
                      icon="schedule"
                      title={`${ov.override_date} · ${ov.start_time_local && ov.end_time_local ? `${ov.start_time_local.slice(0, 5)} – ${ov.end_time_local.slice(0, 5)}` : ar ? "اليوم كامل" : "Full Day"}`}
                      detail={`${branchName(ov.branch_id)}${ov.reason ? ` · ${ov.reason}` : ""}`}
                      status={<M3StatusBadge status={ov.is_available ? "Active" : "Cancelled"} locale={locale} />}
                      menu={
                        <M3ActionMenu
                          ariaLabel={ar ? `إجراءات استثناء ${ov.override_date}` : `Exception actions for ${ov.override_date}`}
                          items={[
                            {
                              id: "delete",
                              label: ar ? "حذف الاستثناء" : "Remove Exception",
                              icon: "delete",
                              danger: true,
                              disabled: busy,
                              onClick: () => setDeleteConfirm({ kind: "override", id: ov.id, label: ov.override_date }),
                            },
                          ]}
                        />
                      }
                    />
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
                    }, ar ? "تم حفظ الاستثناء" : "Date exception saved")
                  }
                />
              </M3Card>
            </>
          )}
        </div>

        <M3BottomSheet
          open={editTpl !== null}
          onClose={() => setEditTpl(null)}
          title={ar ? "تعديل الوردية الأسبوعية" : "Edit Weekly Shift"}
        >
          <div className="grid gap-3">
            <div className="grid grid-cols-1 gap-3 @min-[380px]:grid-cols-2">
              <M3TextField label={ar ? "وقت البداية" : "Start Time"} type="time" value={editStart} onChange={(e) => setEditStart(e.target.value)} />
              <M3TextField label={ar ? "وقت النهاية" : "End Time"} type="time" value={editEnd} onChange={(e) => setEditEnd(e.target.value)} />
            </div>
            <div className="grid grid-cols-1 gap-3 @min-[380px]:grid-cols-2">
              <M3TextField label={ar ? "مدة الموعد (دقيقة)" : "Slot Duration (min)"} type="number" min={10} max={90} value={editSlot} onChange={(e) => setEditSlot(e.target.value)} />
              <M3TextField label={ar ? "فاصل بين المواعيد (دقيقة)" : "Buffer (min)"} type="number" min={0} max={30} value={editBuffer} onChange={(e) => setEditBuffer(e.target.value)} />
            </div>
            <div className="flex gap-2 pt-2">
              <M3Button variant="outlined" fullWidth onClick={() => setEditTpl(null)}>{ar ? "إلغاء" : "Cancel"}</M3Button>
              <M3Button
                variant="filled"
                fullWidth
                loading={busy}
                disabled={editEnd <= editStart}
                onClick={() => {
                  if (!editTpl) return;
                  const target = editTpl;
                  setEditTpl(null);
                  void runAction(async () => {
                    await apiRequest(`/doctors/me/schedule-templates/${target.id}`, {
                      method: "PATCH",
                      body: {
                        ...target,
                        start_time_local: `${editStart}:00`,
                        end_time_local: `${editEnd}:00`,
                        slot_duration_minutes: Number(editSlot) || target.slot_duration_minutes,
                        buffer_minutes: Number(editBuffer) || 0,
                      },
                      ctx: headersCtx(),
                      onTokenRefreshed: applyAuthResponse,
                    });
                  }, ar ? "تم تحديث أوقات الوردية" : "Weekly shift updated");
                }}
              >
                {ar ? "حفظ التعديلات" : "Save Changes"}
              </M3Button>
            </div>
          </div>
        </M3BottomSheet>

        <M3Dialog
          open={deleteConfirm !== null}
          onClose={() => setDeleteConfirm(null)}
          icon="delete"
          destructive
          title={ar ? "تأكيد الحذف؟" : "Confirm Deletion?"}
          confirmLabel={ar ? "حذف" : "Delete"}
          cancelLabel={ar ? "إلغاء" : "Cancel"}
          onConfirm={() => {
            if (!deleteConfirm) return;
            const item = deleteConfirm;
            setDeleteConfirm(null);
            const path =
              item.kind === "template"
                ? `/doctors/me/schedule-templates/${item.id}`
                : `/doctors/me/schedule-overrides/${item.id}`;
            void runAction(async () => {
              await apiRequest(path, {
                method: "DELETE",
                ctx: headersCtx(),
                onTokenRefreshed: applyAuthResponse,
              });
            }, ar ? "تم الحذف بنجاح" : "Removed from schedule");
          }}
        >
          <p>
            {ar
              ? `هل تريد حذف "${deleteConfirm?.label}" من جدول أوقات عملك؟`
              : `Remove "${deleteConfirm?.label}" from your schedule? Existing booked appointments remain unaffected.`}
          </p>
        </M3Dialog>
      </WorkspaceGuard>
    </AppShell>
  );
}
