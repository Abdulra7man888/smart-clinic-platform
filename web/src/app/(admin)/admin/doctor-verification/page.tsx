"use client";

import React, { useCallback, useEffect, useState } from "react";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge, TextField } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import type { DoctorDetailDto, OffsetPageMeta } from "@/features/identity-tenancy/types";

export default function DoctorVerificationQueuePage() {
  const { user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t } = useI18n();
  const [statusFilter, setStatusFilter] = useState<string>("Pending");
  const [doctors, setDoctors] = useState<DoctorDetailDto[]>([]);
  const [meta, setMeta] = useState<OffsetPageMeta | null>(null);
  const [reasons, setReasons] = useState<Record<string, string>>({});
  const [loading, setLoading] = useState(true);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const loadQueue = useCallback(async () => {
    if (!user || !activeClinicId) return;
    setLoading(true);
    setError(null);
    try {
      const qs = statusFilter ? `?status=${encodeURIComponent(statusFilter)}` : "";
      const res = await apiRequest<{ data: DoctorDetailDto[]; meta: OffsetPageMeta }>(
        `/admin/doctors/verification-queue${qs}`,
        { ctx: headersCtx(), onTokenRefreshed: applyAuthResponse },
      );
      setDoctors(res.data.data);
      setMeta(res.data.meta);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load verification queue");
    } finally {
      setLoading(false);
    }
  }, [activeClinicId, applyAuthResponse, headersCtx, statusFilter, user]);

  useEffect(() => {
    if (!isHydrating && user && activeClinicId) void loadQueue();
  }, [activeClinicId, isHydrating, loadQueue, user]);

  const handleApprove = async (doctorId: string) => {
    setBusyId(doctorId);
    setError(null);
    setNotice(null);
    try {
      await apiRequest(`/admin/doctors/${doctorId}/approve`, {
        method: "POST",
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      setNotice("Doctor license approved and DoctorVerified audit entry recorded.");
      await loadQueue();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Approval failed");
    } finally {
      setBusyId(null);
    }
  };

  const handleReject = async (doctorId: string) => {
    const reason = (reasons[doctorId] ?? "").trim();
    if (reason.length < 5) {
      setError("Rejection requires a clear reason (at least 5 characters).");
      return;
    }
    setBusyId(doctorId);
    setError(null);
    setNotice(null);
    try {
      await apiRequest(`/admin/doctors/${doctorId}/reject`, {
        method: "POST",
        body: { verification_rejection_reason: reason },
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      setNotice("Doctor verification rejected with recorded reason.");
      await loadQueue();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Rejection failed");
    } finally {
      setBusyId(null);
    }
  };

  return (
    <AppShell title={t("scr.057.title")} screenId="SCR-057">
      <WorkspaceGuard requireClinic>
      <div className="grid min-w-0 grid-cols-1 gap-4">
        {error && <Banner tone="critical">{error}</Banner>}
        {notice && <Banner tone="success">{notice}</Banner>}

        <Card title="Queue Filter" subtitle={`Clinic-scoped SCFHS / medical license approvals (${meta?.total_items ?? 0} total).`}>
          <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap" }}>
            {["Pending", "Expired", "Rejected", "Approved", ""].map((st) => (
              <Button
                key={st || "ALL"}
                variant={statusFilter === st ? "filled" : "tonal"}
                onClick={() => setStatusFilter(st)}
              >
                {st || "All Statuses"}
              </Button>
            ))}
          </div>
        </Card>

        {loading && <StateView state="loading" title="Loading doctor verification queue..." />}
        {!loading && doctors.length === 0 && (
          <StateView state="empty" title="No doctors in this queue" description="All medical licenses in this filter have been processed." />
        )}

        {!loading &&
          doctors.map((doc) => (
            <Card
              key={doc.id}
              title={/^Dr\.?\s+/i.test(doc.full_name) ? doc.full_name : `Dr. ${doc.full_name}`}
              subtitle={`${doc.license_issuing_authority} #${doc.license_number} · Expires ${doc.license_expires_at}`}
            >
              <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap", marginBottom: "0.75rem" }}>
                <StatusBadge
                  label={doc.verification_status}
                  tone={
                    doc.verification_status === "Approved"
                      ? "success"
                      : doc.verification_status === "Pending"
                        ? "warning"
                        : "critical"
                  }
                />
                <StatusBadge label={`${doc.years_of_experience} yrs exp`} />
                {doc.languages.map((l) => (
                  <StatusBadge key={l} label={l} />
                ))}
              </div>

              {doc.verification_rejection_reason && (
                <Banner tone="warning">Previous rejection: {doc.verification_rejection_reason}</Banner>
              )}

              <div className="mt-3 grid min-w-0 grid-cols-1 items-end gap-3 @min-[640px]:grid-cols-[1fr_auto_auto]">
                <TextField
                  label="Rejection Reason (mandatory if rejecting)"
                  placeholder="e.g., SCFHS license scan unreadable or expired"
                  value={reasons[doc.id] ?? ""}
                  onChange={(e) => setReasons((prev) => ({ ...prev, [doc.id]: e.target.value }))}
                />
                <div className="flex flex-wrap gap-2 @min-[640px]:contents">
                  <Button variant="filled" disabled={busyId === doc.id} onClick={() => handleApprove(doc.id)}>
                    Approve
                  </Button>
                  <Button variant="critical" disabled={busyId === doc.id} onClick={() => handleReject(doc.id)}>
                    Reject
                  </Button>
                </div>
              </div>
            </Card>
          ))}
      </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
