"use client";

import React, { useCallback, useEffect, useState } from "react";
import {
  M3ActionMenu,
  M3Badge,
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
import { AssignClinicDoctorForm, ProvisionStaffForm } from "@/features/identity-tenancy/StaffForms";
import type {
  BranchDto,
  ClinicDoctorAssignmentDto,
  DepartmentDto,
  StaffMemberDto,
} from "@/features/identity-tenancy/types";

export default function AdminStaffPage() {
  const { user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { locale, t } = useI18n();
  const { showToast } = useToast();
  const ar = locale === "ar";

  const [staff, setStaff] = useState<StaffMemberDto[]>([]);
  const [assignments, setAssignments] = useState<ClinicDoctorAssignmentDto[]>([]);
  const [branches, setBranches] = useState<BranchDto[]>([]);
  const [departments, setDepartments] = useState<DepartmentDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [editStaff, setEditStaff] = useState<StaffMemberDto | null>(null);
  const [jobTitleDraft, setJobTitleDraft] = useState("");
  const [confirmToggle, setConfirmToggle] = useState<StaffMemberDto | null>(null);
  const [confirmUnassign, setConfirmUnassign] = useState<ClinicDoctorAssignmentDto | null>(null);

  const loadAll = useCallback(async () => {
    if (!user || !activeClinicId) return;
    setLoading(true);
    setError(null);
    try {
      const ctx = headersCtx();
      const [sRes, aRes, bRes, dRes] = await Promise.all([
        apiRequest<{ data: StaffMemberDto[] }>("/admin/staff-members", { ctx, onTokenRefreshed: applyAuthResponse }),
        apiRequest<{ data: ClinicDoctorAssignmentDto[] }>("/admin/clinic-doctors", { ctx, onTokenRefreshed: applyAuthResponse }),
        apiRequest<{ data: BranchDto[] }>("/admin/branches", { ctx, onTokenRefreshed: applyAuthResponse }),
        apiRequest<{ data: DepartmentDto[] }>("/admin/departments", { ctx, onTokenRefreshed: applyAuthResponse }),
      ]);
      setStaff(sRes.data.data);
      setAssignments(aRes.data.data);
      setBranches(bRes.data.data);
      setDepartments(dRes.data.data);
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [activeClinicId, applyAuthResponse, headersCtx, locale, user]);

  useEffect(() => {
    if (!isHydrating && user && activeClinicId) void loadAll();
  }, [activeClinicId, isHydrating, loadAll, user]);

  const runAction = async (fn: () => Promise<void>, msg: string) => {
    setBusy(true);
    setError(null);
    try {
      await fn();
      showToast(msg);
      await loadAll();
    } catch (err) {
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setBusy(false);
    }
  };

  return (
    <AppShell title={t("scr.058.title")}>
      <WorkspaceGuard requireClinic>
        <div className="grid gap-5">
          {error && <M3SafetyBanner variant="critical" title={error} />}
          {loading && <M3StateView variant="loading" title={ar ? "جارٍ تحميل الموظفين…" : "Loading clinic staff…"} />}

          {!loading && (
            <>
              <M3Card
                variant="outlined"
                title={ar ? `الموظفون (${staff.length})` : `Staff Members (${staff.length})`}
              >
                <div className="mb-4 grid gap-3">
                  {staff.map((m) => (
                    <M3Row
                      key={m.id}
                      icon="group"
                      title={m.full_name}
                      detail={`${m.job_title ?? m.staff_role} · ${m.employee_code} · ${m.email ?? "—"}`}
                      status={
                        <div className="flex flex-wrap gap-1.5">
                          <M3Badge tone="neutral">{m.staff_role}</M3Badge>
                          <M3StatusBadge status={m.is_active ? "Active" : "Cancelled"} locale={locale} />
                        </div>
                      }
                      menu={
                        <M3ActionMenu
                          ariaLabel={ar ? `إجراءات ${m.full_name}` : `Actions for ${m.full_name}`}
                          items={[
                            {
                              id: "edit",
                              label: ar ? "تعديل المسمى الوظيفي" : "Edit Job Title",
                              icon: "edit",
                              disabled: busy,
                              onClick: () => {
                                setEditStaff(m);
                                setJobTitleDraft(m.job_title ?? m.staff_role);
                              },
                            },
                            m.is_active
                              ? {
                                  id: "deactivate",
                                  label: ar ? "إيقاف الحساب" : "Deactivate Account",
                                  icon: "delete",
                                  danger: true,
                                  disabled: busy,
                                  onClick: () => setConfirmToggle(m),
                                }
                              : {
                                  id: "reactivate",
                                  label: ar ? "إعادة تفعيل الحساب" : "Reactivate Account",
                                  icon: "check_circle",
                                  disabled: busy,
                                  onClick: () =>
                                    void runAction(async () => {
                                      await apiRequest(`/admin/staff-members/${m.id}`, {
                                        method: "PATCH",
                                        body: { is_active: true },
                                        ctx: headersCtx(),
                                        onTokenRefreshed: applyAuthResponse,
                                      });
                                    }, ar ? `تمت إعادة تفعيل ${m.full_name}` : `${m.full_name} reactivated`),
                                },
                          ]}
                        />
                      }
                    />
                  ))}
                </div>

                <ProvisionStaffForm
                  branches={branches}
                  busy={busy}
                  onSubmit={(payload) =>
                    runAction(
                      async () => {
                        await apiRequest("/admin/staff-members", {
                          method: "POST",
                          body: payload,
                          ctx: headersCtx(),
                          onTokenRefreshed: applyAuthResponse,
                        });
                      },
                      ar ? "تم إنشاء حساب الموظف وإرسال الدعوة" : "Staff account created and setup invite queued",
                    )
                  }
                />
              </M3Card>

              <M3Card
                variant="outlined"
                title={ar ? `تعيينات الأطباء في الفروع (${assignments.length})` : `Clinic–Doctor Assignments (${assignments.length})`}
              >
                <div className="mb-4 grid gap-3">
                  {assignments.map((a) => (
                    <M3Row
                      key={a.id}
                      icon="stethoscope"
                      title={`Doctor ${a.doctor_id.slice(0, 8)}`}
                      detail={`Branch ${a.branch_id ? a.branch_id.slice(0, 8) : "All"} · ${a.department_ids.length} department(s)`}
                      status={a.is_primary_branch ? <M3Badge tone="success">{ar ? "الفرع الرئيسي" : "Primary"}</M3Badge> : undefined}
                      menu={
                        <M3ActionMenu
                          ariaLabel={ar ? "إجراءات التعيين" : "Assignment actions"}
                          items={[
                            {
                              id: "unassign",
                              label: ar ? "إلغاء التعيين" : "Unassign Doctor",
                              icon: "delete",
                              danger: true,
                              disabled: busy,
                              onClick: () => setConfirmUnassign(a),
                            },
                          ]}
                        />
                      }
                    />
                  ))}
                </div>
                <AssignClinicDoctorForm
                  branches={branches}
                  departments={departments}
                  busy={busy}
                  onSubmit={(payload) =>
                    runAction(
                      async () => {
                        await apiRequest("/admin/clinic-doctors", {
                          method: "POST",
                          body: payload,
                          ctx: headersCtx(),
                          onTokenRefreshed: applyAuthResponse,
                        });
                      },
                      ar ? "تم تعيين الطبيب للفرع" : "Doctor assigned to clinic branch",
                    )
                  }
                />
              </M3Card>
            </>
          )}
        </div>

        <M3BottomSheet
          open={editStaff !== null}
          onClose={() => setEditStaff(null)}
          title={ar ? `تعديل بيانات ${editStaff?.full_name ?? ""}` : `Edit ${editStaff?.full_name ?? "Staff"}`}
        >
          <div className="grid gap-3">
            <M3TextField
              label={ar ? "المسمى الوظيفي" : "Job Title"}
              value={jobTitleDraft}
              onChange={(e) => setJobTitleDraft(e.target.value)}
            />
            <div className="flex gap-2 pt-2">
              <M3Button variant="outlined" fullWidth onClick={() => setEditStaff(null)}>{ar ? "إلغاء" : "Cancel"}</M3Button>
              <M3Button
                variant="filled"
                fullWidth
                loading={busy}
                disabled={!jobTitleDraft.trim()}
                onClick={() => {
                  if (!editStaff) return;
                  const target = editStaff;
                  setEditStaff(null);
                  void runAction(async () => {
                    await apiRequest(`/admin/staff-members/${target.id}`, {
                      method: "PATCH",
                      body: { job_title: jobTitleDraft.trim() },
                      ctx: headersCtx(),
                      onTokenRefreshed: applyAuthResponse,
                    });
                  }, ar ? "تم تحديث المسمى الوظيفي" : "Staff job title updated");
                }}
              >
                {ar ? "حفظ" : "Save"}
              </M3Button>
            </div>
          </div>
        </M3BottomSheet>

        <M3Dialog
          open={confirmToggle !== null}
          onClose={() => setConfirmToggle(null)}
          icon="warning"
          destructive
          title={ar ? "إيقاف حساب الموظف؟" : "Deactivate Staff Account?"}
          confirmLabel={ar ? "إيقاف الحساب" : "Deactivate"}
          cancelLabel={ar ? "إلغاء" : "Cancel"}
          onConfirm={() => {
            if (!confirmToggle) return;
            const target = confirmToggle;
            setConfirmToggle(null);
            void runAction(async () => {
              await apiRequest(`/admin/staff-members/${target.id}`, {
                method: "PATCH",
                body: { is_active: false },
                ctx: headersCtx(),
                onTokenRefreshed: applyAuthResponse,
              });
            }, ar ? `تم إيقاف حساب ${target.full_name}` : `${target.full_name} deactivated`);
          }}
        >
          <p>
            {ar
              ? `سيتم منع ${confirmToggle?.full_name} من تسجيل الدخول فورًا حتى إعادة تفعيل الحساب.`
              : `${confirmToggle?.full_name} will immediately lose access to clinic workspaces until reactivated.`}
          </p>
        </M3Dialog>

        <M3Dialog
          open={confirmUnassign !== null}
          onClose={() => setConfirmUnassign(null)}
          icon="delete"
          destructive
          title={ar ? "إلغاء تعيين الطبيب؟" : "Unassign Doctor from Branch?"}
          confirmLabel={ar ? "إلغاء التعيين" : "Unassign"}
          cancelLabel={ar ? "إلغاء" : "Cancel"}
          onConfirm={() => {
            if (!confirmUnassign) return;
            const target = confirmUnassign;
            setConfirmUnassign(null);
            void runAction(async () => {
              await apiRequest(`/admin/clinic-doctors/${target.id}`, {
                method: "DELETE",
                ctx: headersCtx(),
                onTokenRefreshed: applyAuthResponse,
              });
            }, ar ? "تم إلغاء تعيين الطبيب" : "Doctor unassigned from branch");
          }}
        >
          <p>
            {ar
              ? "سيتم إزالة الطبيب من هذا الفرع ولن تظهر مواعيده الجديدة للمرضى فيه."
              : "This removes the doctor from the branch and stops new bookings for them at this location."}
          </p>
        </M3Dialog>
      </WorkspaceGuard>
    </AppShell>
  );
}
