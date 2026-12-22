"use client";

import React, { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge, TextField } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import type { CursorPageMeta, PatientSummaryDto } from "@/features/identity-tenancy/types";

export default function DoctorRebacPatientsPage() {
  const { user, activeClinicId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t } = useI18n();
  const [query, setQuery] = useState("");
  const [patients, setPatients] = useState<PatientSummaryDto[]>([]);
  const [meta, setMeta] = useState<CursorPageMeta | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const loadPatients = useCallback(
    async (cursor?: string | null, append = false) => {
      if (!user || !activeClinicId) return;
      setLoading(true);
      setError(null);
      try {
        const params = new URLSearchParams();
        if (query.trim()) params.set("q", query.trim());
        if (cursor) params.set("cursor", cursor);
        const qs = params.toString() ? `?${params.toString()}` : "";
        const res = await apiRequest<{ data: PatientSummaryDto[]; meta: CursorPageMeta }>(
          `/doctors/me/patients${qs}`,
          { ctx: headersCtx(), onTokenRefreshed: applyAuthResponse },
        );
        setPatients((prev) => (append ? [...prev, ...res.data.data] : res.data.data));
        setMeta(res.data.meta);
      } catch (err) {
        setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load assigned patients");
      } finally {
        setLoading(false);
      }
    },
    [activeClinicId, applyAuthResponse, headersCtx, query, user],
  );

  useEffect(() => {
    if (!isHydrating && user && activeClinicId) void loadPatients(null, false);
  }, [activeClinicId, isHydrating, loadPatients, user]);

  return (
    <AppShell title={t("scr.037.title")} screenId="SCR-037">
      <WorkspaceGuard requireClinic>
      <div className="grid min-w-0 grid-cols-1 gap-4">
        {error && <Banner tone="critical">{error}</Banner>}

        <Card
          title="Search Assigned Patients"
          subtitle="Displays only patients with an active or historical care relationship. Need emergency access to an unassigned patient?"
        >
          <div className="flex min-w-0 flex-wrap items-end gap-3">
            <div className="min-w-0 flex-1 basis-full @min-[520px]:basis-[240px]">
              <TextField
                label="Search by MRN or Name (EN/AR)"
                placeholder="MRN-... or patient name"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
            </div>
            <Button onClick={() => loadPatients(null, false)}>Search</Button>
            <Link href="/forbidden">
              <Button variant="tonal">Emergency Break-Glass</Button>
            </Link>
          </div>
        </Card>

        {loading && patients.length === 0 && <StateView state="loading" title="Loading ReBAC patient directory..." />}
        {!loading && patients.length === 0 && (
          <StateView
            state="empty"
            title="No assigned patients found"
            description="Only patients with whom you have an appointment, encounter, or async consultation appear here."
          />
        )}

        {patients.length > 0 && (
          <Card title={`Assigned Patients (${patients.length})`}>
            <div style={{ display: "grid", gap: "0.5rem" }}>
              {patients.map((p) => (
                <div
                  key={p.id}
                  style={{
                    display: "flex",
                    justifyContent: "space-between",
                    alignItems: "center",
                    padding: "0.7rem 0.75rem",
                    borderBottom: "1px solid var(--m3-outline-variant)",
                    gap: "0.75rem",
                    flexWrap: "wrap",
                  }}
                >
                  <div>
                    <strong>{p.first_name} {p.last_name}</strong>{" "}
                    {p.full_name_ar && <span dir="rtl">({p.full_name_ar})</span>}
                    <div style={{ fontSize: "0.8rem", color: "var(--m3-on-surface-variant)" }}>
                      MRN: {p.mrn} · DOB: {p.date_of_birth} · {p.biological_sex}
                    </div>
                  </div>
                  <div style={{ display: "flex", gap: "0.5rem", alignItems: "center" }}>
                    <StatusBadge label={p.guardian_relationship} />
                    <Link href={`/doctor/patients/${p.id}/chart`}>
                      <Button variant="tonal">Open Chart</Button>
                    </Link>
                  </div>
                </div>
              ))}
            </div>
            {meta?.has_more && meta.next_cursor && (
              <div style={{ marginTop: "1rem" }}>
                <Button variant="outlined" onClick={() => loadPatients(meta.next_cursor, true)}>
                  Load More
                </Button>
              </div>
            )}
          </Card>
        )}
      </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
