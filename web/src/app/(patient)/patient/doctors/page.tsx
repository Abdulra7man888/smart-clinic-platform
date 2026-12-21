"use client";

import React, { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge, TextField } from "@/ui/primitives";
import type { BranchDto, DepartmentDto } from "@/features/identity-tenancy/types";
import type {
  CursorPageMetaDto,
  DoctorDiscoveryCardDto,
  VisitType,
} from "@/features/scheduling";

export default function DoctorDiscoveryPage() {
  const { headersCtx, applyAuthResponse } = useAuth();
  const { t } = useI18n();
  const [branches, setBranches] = useState<BranchDto[]>([]);
  const [departments, setDepartments] = useState<DepartmentDto[]>([]);
  const [doctors, setDoctors] = useState<DoctorDiscoveryCardDto[]>([]);
  const [meta, setMeta] = useState<CursorPageMetaDto | null>(null);

  const [q, setQ] = useState("");
  const [branchId, setBranchId] = useState("");
  const [departmentId, setDepartmentId] = useState("");
  const [language, setLanguage] = useState("");
  const [visitType, setVisitType] = useState<VisitType | "">("");
  const [maxFee, setMaxFee] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const loadFacets = useCallback(async () => {
    try {
      const ctx = headersCtx();
      const [bRes, dRes] = await Promise.all([
        apiRequest<{ data: BranchDto[] }>("/discovery/branches", { ctx, onTokenRefreshed: applyAuthResponse }),
        apiRequest<{ data: DepartmentDto[] }>("/discovery/departments", { ctx, onTokenRefreshed: applyAuthResponse }),
      ]);
      setBranches(bRes.data.data);
      setDepartments(dRes.data.data);
    } catch {
      // Facets are best-effort; doctors search will report connectivity issues if any
    }
  }, [applyAuthResponse, headersCtx]);

  const searchDoctors = useCallback(
    async (cursor?: string | null, append = false) => {
      setLoading(true);
      setError(null);
      try {
        const params = new URLSearchParams();
        if (q.trim()) params.set("q", q.trim());
        if (branchId) params.set("branch_id", branchId);
        if (departmentId) params.set("department_id", departmentId);
        if (language) params.set("language", language);
        if (visitType) params.set("visit_type", visitType);
        if (maxFee.trim()) params.set("max_fee", maxFee.trim());
        if (cursor) params.set("cursor", cursor);
        params.set("limit", "20");

        const res = await apiRequest<{ data: DoctorDiscoveryCardDto[]; meta: CursorPageMetaDto }>(
          `/discovery/doctors?${params.toString()}`,
          { ctx: headersCtx(), onTokenRefreshed: applyAuthResponse },
        );
        setDoctors((prev) => (append ? [...prev, ...res.data.data] : res.data.data));
        setMeta(res.data.meta);
      } catch (err) {
        setError(err instanceof ApiClientError ? err.problem.detail : "Failed to search doctors");
      } finally {
        setLoading(false);
      }
    },
    [applyAuthResponse, branchId, departmentId, headersCtx, language, maxFee, q, visitType],
  );

  useEffect(() => {
    void loadFacets();
  }, [loadFacets]);

  useEffect(() => {
    void searchDoctors();
  }, [searchDoctors]);

  return (
    <AppShell title={t("scr.011.title")} screenId="SCR-011">
      <div style={{ display: "grid", gap: "1.25rem" }}>
        {error && <Banner tone="critical">{error}</Banner>}

        <Card title="Search & Filter Specialists" subtitle="Only licensed, verified, and currently accepting clinicians are listed.">
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void searchDoctors();
            }}
            style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(170px, 1fr))", gap: "0.75rem", alignItems: "end" }}
          >
            <TextField label="Doctor Name / Keyword" placeholder="Dr. Layla / Cardiology" value={q} onChange={(e) => setQ(e.target.value)} />
            <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
              <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Branch</span>
              <select className="m3-input" value={branchId} onChange={(e) => setBranchId(e.target.value)}>
                <option value="">All Branches</option>
                {branches.map((b) => (
                  <option key={b.id} value={b.id}>
                    {b.name} {b.city ? `(${b.city})` : ""}
                  </option>
                ))}
              </select>
            </label>
            <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
              <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Specialty</span>
              <select className="m3-input" value={departmentId} onChange={(e) => setDepartmentId(e.target.value)}>
                <option value="">All Specialties</option>
                {departments.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.name}
                  </option>
                ))}
              </select>
            </label>
            <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
              <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Visit Type</span>
              <select className="m3-input" value={visitType} onChange={(e) => setVisitType(e.target.value as VisitType | "")}>
                <option value="">Any Modality</option>
                <option value="Video">Video Telemedicine</option>
                <option value="AudioOnly">Audio Only</option>
                <option value="InPerson">In-Person Clinic</option>
              </select>
            </label>
            <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
              <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Language</span>
              <select className="m3-input" value={language} onChange={(e) => setLanguage(e.target.value)}>
                <option value="">Any Language</option>
                <option value="en">English (en)</option>
                <option value="ar">Arabic (ar)</option>
              </select>
            </label>
            <TextField label="Max Fee (SAR)" type="number" min={0} placeholder="300" value={maxFee} onChange={(e) => setMaxFee(e.target.value)} />
            <div style={{ display: "flex", gap: "0.5rem" }}>
              <Button type="submit" disabled={loading}>
                {loading ? "Searching..." : "Search"}
              </Button>
              <Button
                type="button"
                variant="outlined"
                onClick={() => {
                  setQ("");
                  setBranchId("");
                  setDepartmentId("");
                  setLanguage("");
                  setVisitType("");
                  setMaxFee("");
                }}
              >
                Reset
              </Button>
            </div>
          </form>
        </Card>

        {loading && doctors.length === 0 && <StateView state="loading" title="Loading verified doctors..." />}

        {!loading && doctors.length === 0 && (
          <StateView
            state="empty"
            title="No matching doctors found"
            description="Try broadening your filters or clearing the branch/specialty selection."
          />
        )}

        <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(310px, 1fr))", gap: "1rem" }}>
          {doctors.map((doc) => (
            <Card key={doc.id}>
              <div style={{ display: "grid", gap: "0.65rem" }}>
                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "start", gap: "0.5rem" }}>
                  <div>
                    <strong style={{ fontSize: "1.05rem" }}>Dr. {doc.full_name}</strong>
                    {doc.full_name_ar && (
                      <div style={{ fontSize: "0.85rem", color: "var(--m3-on-surface-variant)" }}>
                        {doc.full_name_ar}
                      </div>
                    )}
                  </div>
                  <StatusBadge label={`★ ${doc.average_rating.toFixed(1)} (${doc.review_count})`} tone="success" />
                </div>

                <div style={{ display: "flex", gap: "0.35rem", flexWrap: "wrap" }}>
                  {doc.departments.map((dep) => (
                    <StatusBadge key={dep.id} label={dep.name} />
                  ))}
                  {doc.languages.map((lang) => (
                    <StatusBadge key={lang} label={lang.toUpperCase()} tone="neutral" />
                  ))}
                </div>

                <div style={{ fontSize: "0.85rem", color: "var(--m3-on-surface-variant)" }}>
                  {doc.years_of_experience} yrs experience · License {doc.license_number}
                </div>
                <div style={{ fontSize: "0.85rem", color: "var(--m3-on-surface-variant)" }}>
                  Branches: {doc.branches.map((b) => b.name).join(", ") || "Primary Clinic"}
                </div>

                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginTop: "0.35rem" }}>
                  <strong>
                    {doc.starting_fee != null
                      ? `From ${doc.starting_fee.toFixed(2)} ${doc.currency}`
                      : `Standard Fee (${doc.currency})`}
                  </strong>
                  <Link href={`/patient/doctors/${doc.id}`}>
                    <Button>View Slots &amp; Book</Button>
                  </Link>
                </div>
              </div>
            </Card>
          ))}
        </div>

        {meta?.has_more && meta.next_cursor && (
          <div style={{ textAlign: "center" }}>
            <Button variant="tonal" disabled={loading} onClick={() => void searchDoctors(meta.next_cursor, true)}>
              Load More Doctors
            </Button>
          </div>
        )}
      </div>
    </AppShell>
  );
}
