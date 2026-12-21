"use client";

import React, { useCallback, useEffect, useState } from "react";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import {
  CreateBranchForm,
  CreateClinicForm,
  CreateDepartmentForm,
  CreateRoomForm,
} from "@/features/identity-tenancy/OrgForms";
import type { BranchDto, ClinicDto, DepartmentDto, RoomDto } from "@/features/identity-tenancy/types";

export default function AdminOrganizationPage() {
  const { user, activeClinicId, setActiveClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t } = useI18n();
  const [clinics, setClinics] = useState<ClinicDto[]>([]);
  const [branches, setBranches] = useState<BranchDto[]>([]);
  const [departments, setDepartments] = useState<DepartmentDto[]>([]);
  const [rooms, setRooms] = useState<RoomDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const loadAll = useCallback(async () => {
    if (!user) return;
    setLoading(true);
    setError(null);
    try {
      const ctx = headersCtx();
      const cRes = await apiRequest<{ data: ClinicDto[] }>("/admin/clinics", {
        ctx,
        onTokenRefreshed: applyAuthResponse,
      });
      setClinics(cRes.data.data);
      const clinicId = activeClinicId ?? cRes.data.data[0]?.id ?? null;
      if (clinicId && !activeClinicId) setActiveClinicId(clinicId);
      if (clinicId) {
        const scopedCtx = headersCtx({ clinicId });
        const [bRes, dRes, rRes] = await Promise.all([
          apiRequest<{ data: BranchDto[] }>("/admin/branches", { ctx: scopedCtx, onTokenRefreshed: applyAuthResponse }),
          apiRequest<{ data: DepartmentDto[] }>("/admin/departments", { ctx: scopedCtx, onTokenRefreshed: applyAuthResponse }),
          apiRequest<{ data: RoomDto[] }>("/admin/rooms", { ctx: scopedCtx, onTokenRefreshed: applyAuthResponse }),
        ]);
        setBranches(bRes.data.data);
        setDepartments(dRes.data.data);
        setRooms(rRes.data.data);
      }
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load organization structure");
    } finally {
      setLoading(false);
    }
  }, [activeClinicId, applyAuthResponse, headersCtx, setActiveClinicId, user]);

  useEffect(() => {
    if (!isHydrating && user) void loadAll();
  }, [isHydrating, loadAll, user]);

  const mutate = async (fn: () => Promise<void>, successMsg: string) => {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await fn();
      setNotice(successMsg);
      await loadAll();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Operation failed");
    } finally {
      setBusy(false);
    }
  };

  return (
    <AppShell title={t("scr.056.title")} screenId="SCR-056">
      <WorkspaceGuard>
      <div style={{ display: "grid", gap: "1.25rem" }}>
        {error && <Banner tone="critical">{error}</Banner>}
        {notice && <Banner tone="success">{notice}</Banner>}
        {loading && <StateView state="loading" title="Loading organization structure..." />}

        {!loading && (
          <>
            <Card
              title="Clinics"
              subtitle={
                user?.is_platform_admin
                  ? "PlatformAdmin mode: provision new clinic tenants or switch active clinic."
                  : "Clinics assigned to your administrator account."
              }
            >
              <div style={{ display: "grid", gap: "0.75rem", marginBottom: "1rem" }}>
                {clinics.map((c) => (
                  <div
                    key={c.id}
                    style={{
                      display: "flex",
                      justifyContent: "space-between",
                      alignItems: "center",
                      padding: "0.75rem",
                      borderRadius: "var(--m3-radius-md)",
                      border: "1px solid var(--m3-outline-variant)",
                    }}
                  >
                    <div>
                      <strong>{c.name}</strong> · <span dir="rtl">{c.name_ar}</span>
                      <div style={{ fontSize: "0.8rem", color: "var(--m3-on-surface-variant)" }}>
                        /{c.slug} · {c.default_timezone} · {c.default_currency}
                      </div>
                    </div>
                    <div style={{ display: "flex", gap: "0.5rem", alignItems: "center" }}>
                      <StatusBadge label={c.status} tone={c.status === "Active" ? "success" : "warning"} />
                      <Button
                        variant={activeClinicId === c.id ? "filled" : "tonal"}
                        onClick={() => setActiveClinicId(c.id)}
                      >
                        {activeClinicId === c.id ? "Active" : "Select"}
                      </Button>
                    </div>
                  </div>
                ))}
              </div>
              {user?.is_platform_admin && (
                <CreateClinicForm
                  busy={busy}
                  onSubmit={(payload) =>
                    mutate(
                      async () => {
                        await apiRequest("/admin/clinics", {
                          method: "POST",
                          body: payload,
                          ctx: headersCtx(),
                          onTokenRefreshed: applyAuthResponse,
                        });
                      },
                      "Clinic tenant provisioned.",
                    )
                  }
                />
              )}
            </Card>

            <Card title={`Branches (${branches.length})`} subtitle="Physical, virtual, and hybrid branch locations with IANA timezones.">
              <div style={{ display: "grid", gap: "0.5rem", marginBottom: "1rem" }}>
                {branches.map((b) => (
                  <div key={b.id} style={{ display: "flex", justifyContent: "space-between", padding: "0.6rem 0.75rem", borderBottom: "1px solid var(--m3-outline-variant)" }}>
                    <span><strong>{b.name}</strong> ({b.code}) — {b.city ?? "Virtual"} · {b.timezone}</span>
                    <StatusBadge label={b.branch_type} tone="neutral" />
                  </div>
                ))}
              </div>
              <CreateBranchForm
                busy={busy}
                onSubmit={(payload) =>
                  mutate(
                    async () => {
                      await apiRequest("/admin/branches", {
                        method: "POST",
                        body: payload,
                        ctx: headersCtx(),
                        onTokenRefreshed: applyAuthResponse,
                      });
                    },
                    "Branch created.",
                  )
                }
              />
            </Card>

            <Card title={`Departments (${departments.length})`} subtitle="Clinical specialties scoped per branch.">
              <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap", marginBottom: "1rem" }}>
                {departments.map((d) => (
                  <StatusBadge key={d.id} label={`${d.name} (${d.specialty_code})`} />
                ))}
              </div>
              <CreateDepartmentForm
                branches={branches}
                busy={busy}
                onSubmit={(payload) =>
                  mutate(
                    async () => {
                      await apiRequest("/admin/departments", {
                        method: "POST",
                        body: payload,
                        ctx: headersCtx(),
                        onTokenRefreshed: applyAuthResponse,
                      });
                    },
                    "Department created.",
                  )
                }
              />
            </Card>

            <Card title={`Rooms (${rooms.length})`} subtitle="Physical consultation & procedure rooms (soft-deletable).">
              <div style={{ display: "grid", gap: "0.5rem", marginBottom: "1rem" }}>
                {rooms.map((r) => (
                  <div key={r.id} style={{ display: "flex", justifyContent: "space-between", alignItems: "center", padding: "0.6rem 0.75rem", borderBottom: "1px solid var(--m3-outline-variant)" }}>
                    <span>
                      <strong>{r.room_number}</strong> · {r.name} ({r.room_type}{r.floor ? `, ${r.floor}` : ""})
                    </span>
                    <div style={{ display: "flex", gap: "0.5rem", alignItems: "center" }}>
                      <StatusBadge label={r.operational_status} tone={r.operational_status === "Available" ? "success" : "warning"} />
                      <Button
                        variant="outlined"
                        disabled={busy}
                        onClick={() =>
                          mutate(
                            async () => {
                              await apiRequest(`/admin/rooms/${r.id}`, {
                                method: "DELETE",
                                ctx: headersCtx(),
                                onTokenRefreshed: applyAuthResponse,
                              });
                            },
                            `Room ${r.room_number} archived.`,
                          )
                        }
                      >
                        Archive
                      </Button>
                    </div>
                  </div>
                ))}
              </div>
              <CreateRoomForm
                branches={branches}
                departments={departments}
                busy={busy}
                onSubmit={(payload) =>
                  mutate(
                    async () => {
                      await apiRequest("/admin/rooms", {
                        method: "POST",
                        body: payload,
                        ctx: headersCtx(),
                        onTokenRefreshed: applyAuthResponse,
                      });
                    },
                    "Room provisioned.",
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
