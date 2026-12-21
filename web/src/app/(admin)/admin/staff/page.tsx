"use client";

import React, { useCallback, useEffect, useState } from "react";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge } from "@/ui/primitives";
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
  const { t } = useI18n();
  const [staff, setStaff] = useState<StaffMemberDto[]>([]);
  const [assignments, setAssignments] = useState<ClinicDoctorAssignmentDto[]>([]);
  const [branches, setBranches] = useState<BranchDto[]>([]);
  const [departments, setDepartments] = useState<DepartmentDto[]>([]);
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
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load staff roster");
    } finally {
      setLoading(false);
    }
  }, [activeClinicId, applyAuthResponse, headersCtx, user]);

  useEffect(() => {
    if (!isHydrating && user && activeClinicId) void loadAll();
  }, [activeClinicId, isHydrating, loadAll, user]);

  const runAction = async (fn: () => Promise<void>, msg: string) => {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await fn();
      setNotice(msg);
      await loadAll();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Action failed");
    } finally {
      setBusy(false);
    }
  };

  return (
    <AppShell title={t("scr.058.title")} screenId="SCR-058">
      <WorkspaceGuard requireClinic>
      <div style={{ display: "grid", gap: "1.25rem" }}>
        {error && <Banner tone="critical">{error}</Banner>}
        {notice && <Banner tone="success">{notice}</Banner>}
        {loading && <StateView state="loading" title="Loading clinic staff & assignments..." />}

        {!loading && (
          <>
            <Card title={`Staff Members (${staff.length})`} subtitle="Provision Nurse, Receptionist, BillingSpecialist, and Clinic Admin accounts.">
              <div style={{ display: "grid", gap: "0.5rem", marginBottom: "1rem" }}>
                {staff.map((m) => (
                  <div
                    key={m.id}
                    style={{
                      display: "flex",
                      justifyContent: "space-between",
                      alignItems: "center",
                      padding: "0.65rem 0.75rem",
                      borderBottom: "1px solid var(--m3-outline-variant)",
                      gap: "0.75rem",
                      flexWrap: "wrap",
                    }}
                  >
                    <div>
                      <strong>{m.full_name}</strong> ({m.employee_code}) · {m.email ?? "—"}
                      <div style={{ fontSize: "0.8rem", color: "var(--m3-on-surface-variant)" }}>
                        {m.job_title ?? m.staff_role}
                      </div>
                    </div>
                    <div style={{ display: "flex", gap: "0.5rem", alignItems: "center" }}>
                      <StatusBadge label={m.staff_role} />
                      <StatusBadge label={m.is_active ? "Active" : "Inactive"} tone={m.is_active ? "success" : "critical"} />
                      <Button
                        variant="outlined"
                        disabled={busy}
                        onClick={() =>
                          runAction(
                            async () => {
                              await apiRequest(`/admin/staff-members/${m.id}`, {
                                method: "PATCH",
                                body: { is_active: !m.is_active },
                                ctx: headersCtx(),
                                onTokenRefreshed: applyAuthResponse,
                              });
                            },
                            `${m.full_name} marked ${!m.is_active ? "active" : "inactive"}.`,
                          )
                        }
                      >
                        {m.is_active ? "Deactivate" : "Reactivate"}
                      </Button>
                    </div>
                  </div>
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
                    "Staff account provisioned and password-setup invite queued.",
                  )
                }
              />
            </Card>

            <Card title={`Clinic–Doctor Assignments (${assignments.length})`} subtitle="Assign verified doctors to clinic branches and specialties.">
              <div style={{ display: "grid", gap: "0.5rem", marginBottom: "1rem" }}>
                {assignments.map((a) => (
                  <div
                    key={a.id}
                    style={{
                      display: "flex",
                      justifyContent: "space-between",
                      alignItems: "center",
                      padding: "0.6rem 0.75rem",
                      borderBottom: "1px solid var(--m3-outline-variant)",
                    }}
                  >
                    <span>
                      Doctor <code>{a.doctor_id.slice(0, 8)}</code> · Branch{" "}
                      <code>{a.branch_id ? a.branch_id.slice(0, 8) : "All"}</code> · {a.department_ids.length} dept(s)
                    </span>
                    <div style={{ display: "flex", gap: "0.5rem", alignItems: "center" }}>
                      {a.is_primary_branch && <StatusBadge label="Primary" tone="success" />}
                      <Button
                        variant="outlined"
                        disabled={busy}
                        onClick={() =>
                          runAction(
                            async () => {
                              await apiRequest(`/admin/clinic-doctors/${a.id}`, {
                                method: "DELETE",
                                ctx: headersCtx(),
                                onTokenRefreshed: applyAuthResponse,
                              });
                            },
                            "Doctor unassigned from branch.",
                          )
                        }
                      >
                        Unassign
                      </Button>
                    </div>
                  </div>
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
                    "Doctor assigned to clinic branch.",
                  )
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
