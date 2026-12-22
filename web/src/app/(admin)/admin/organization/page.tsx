"use client";

import React, { useCallback, useEffect, useState } from "react";
import {
  M3ActionMenu,
  M3Badge,
  M3Button,
  M3Card,
  M3Dialog,
  M3Row,
  M3SafetyBanner,
  M3StateView,
  M3StatusBadge,
} from "@/components/m3";
import { apiRequest } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { humanizeApiError } from "@/lib/error-messages";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/lib/toast";
import { AppShell } from "@/ui/AppShell";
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
  const { locale, t } = useI18n();
  const { showToast } = useToast();
  const ar = locale === "ar";

  const [clinics, setClinics] = useState<ClinicDto[]>([]);
  const [branches, setBranches] = useState<BranchDto[]>([]);
  const [departments, setDepartments] = useState<DepartmentDto[]>([]);
  const [rooms, setRooms] = useState<RoomDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [archiveRoom, setArchiveRoom] = useState<RoomDto | null>(null);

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
      setError(humanizeApiError(err, locale).detail);
    } finally {
      setLoading(false);
    }
  }, [activeClinicId, applyAuthResponse, headersCtx, locale, setActiveClinicId, user]);

  useEffect(() => {
    if (!isHydrating && user) void loadAll();
  }, [isHydrating, loadAll, user]);

  const mutate = async (fn: () => Promise<void>, successMsg: string) => {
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

  return (
    <AppShell title={t("scr.056.title")}>
      <WorkspaceGuard>
        <div className="grid gap-5">
          {error && <M3SafetyBanner variant="critical" title={error} />}
          {loading && <M3StateView variant="loading" title={ar ? "جارٍ تحميل هيكل العيادة…" : "Loading organization structure…"} />}

          {!loading && (
            <>
              <M3Card variant="outlined" title={ar ? `العيادات (${clinics.length})` : `Clinics (${clinics.length})`}>
                <div className="mb-4 grid gap-3">
                  {clinics.map((c) => (
                    <M3Row
                      key={c.id}
                      icon="apartment"
                      title={`${c.name}${c.name_ar ? ` · ${c.name_ar}` : ""}`}
                      detail={`/${c.slug} · ${c.default_timezone} · ${c.default_currency}`}
                      status={<M3StatusBadge status={c.status} locale={locale} />}
                      actions={
                        <M3Button
                          variant={activeClinicId === c.id ? "filled" : "tonal"}
                          onClick={() => {
                            setActiveClinicId(c.id);
                            showToast(ar ? `تم التبديل إلى ${c.name}` : `Switched active clinic to ${c.name}`);
                          }}
                        >
                          {activeClinicId === c.id ? (ar ? "نشط" : "Active") : ar ? "تحديد" : "Select"}
                        </M3Button>
                      }
                    />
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
                        ar ? "تم إنشاء العيادة بنجاح" : "Clinic tenant provisioned",
                      )
                    }
                  />
                )}
              </M3Card>

              <M3Card variant="outlined" title={ar ? `الفروع (${branches.length})` : `Branches (${branches.length})`}>
                <div className="mb-4 grid gap-2.5">
                  {branches.map((b) => (
                    <M3Row
                      key={b.id}
                      icon="apartment"
                      title={`${b.name} (${b.code})`}
                      detail={`${b.city ?? "Virtual"} · ${b.timezone}`}
                      status={<M3Badge tone="neutral">{b.branch_type}</M3Badge>}
                    />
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
                      ar ? "تمت إضافة الفرع" : "Branch created",
                    )
                  }
                />
              </M3Card>

              <M3Card variant="outlined" title={ar ? `الأقسام التخصصية (${departments.length})` : `Departments (${departments.length})`}>
                <div className="mb-4 flex flex-wrap gap-2">
                  {departments.map((d) => (
                    <M3Badge key={d.id} tone="primary">
                      {d.name} ({d.specialty_code})
                    </M3Badge>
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
                      ar ? "تمت إضافة القسم" : "Department created",
                    )
                  }
                />
              </M3Card>

              <M3Card variant="outlined" title={ar ? `الغرف (${rooms.length})` : `Rooms (${rooms.length})`}>
                <div className="mb-4 grid gap-3">
                  {rooms.map((r) => (
                    <M3Row
                      key={r.id}
                      icon="meeting_room"
                      title={`${r.room_number} · ${r.name}`}
                      detail={`${r.room_type}${r.floor ? ` · ${r.floor}` : ""}`}
                      status={<M3StatusBadge status={r.operational_status === "Available" ? "Active" : "Pending"} locale={locale} />}
                      menu={
                        <M3ActionMenu
                          ariaLabel={ar ? `إجراءات غرفة ${r.room_number}` : `Actions for room ${r.room_number}`}
                          items={[
                            {
                              id: "archive",
                              label: ar ? "أرشفة الغرفة" : "Archive Room",
                              icon: "delete",
                              danger: true,
                              disabled: busy,
                              onClick: () => setArchiveRoom(r),
                            },
                          ]}
                        />
                      }
                    />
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
                      ar ? "تمت إضافة الغرفة" : "Room provisioned",
                    )
                  }
                />
              </M3Card>
            </>
          )}
        </div>

        <M3Dialog
          open={archiveRoom !== null}
          onClose={() => setArchiveRoom(null)}
          icon="delete"
          destructive
          title={ar ? "أرشفة الغرفة؟" : "Archive Room?"}
          confirmLabel={ar ? "أرشفة" : "Archive"}
          cancelLabel={ar ? "إلغاء" : "Cancel"}
          onConfirm={() => {
            if (!archiveRoom) return;
            const target = archiveRoom;
            setArchiveRoom(null);
            void mutate(
              async () => {
                await apiRequest(`/admin/rooms/${target.id}`, {
                  method: "DELETE",
                  ctx: headersCtx(),
                  onTokenRefreshed: applyAuthResponse,
                });
              },
              ar ? `تمت أرشفة الغرفة ${target.room_number}` : `Room ${target.room_number} archived`,
            );
          }}
        >
          <p>
            {ar
              ? `أرشفة الغرفة ${archiveRoom?.room_number} (${archiveRoom?.name}) تزيلها من قائمة الغرف المتاحة للحجز الجديد.`
              : `Archiving room ${archiveRoom?.room_number} (${archiveRoom?.name}) removes it from new check-ins while preserving past encounter history.`}
          </p>
        </M3Dialog>
      </WorkspaceGuard>
    </AppShell>
  );
}
