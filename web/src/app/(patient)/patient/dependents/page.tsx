"use client";

import React, { useCallback, useEffect, useState } from "react";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge, TextField } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import type { PatientProfileDto } from "@/features/identity-tenancy/types";

export default function PatientDependentsPage() {
  const { user, activePatientProfileId, setActivePatientProfileId, headersCtx, applyAuthResponse, isHydrating } =
    useAuth();
  const { t } = useI18n();
  const [dependents, setDependents] = useState<PatientProfileDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [relationship, setRelationship] = useState("Child");
  const [firstName, setFirstName] = useState("");
  const [lastName, setLastName] = useState("");
  const [dob, setDob] = useState("");
  const [sex, setSex] = useState("Female");
  const [nationalId, setNationalId] = useState("");

  const loadDependents = useCallback(async () => {
    if (!user) return;
    setLoading(true);
    setError(null);
    try {
      const res = await apiRequest<{ data: PatientProfileDto[] }>("/patients/me/dependents", {
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      setDependents(res.data.data);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load dependents");
    } finally {
      setLoading(false);
    }
  }, [applyAuthResponse, headersCtx, user]);

  useEffect(() => {
    if (!isHydrating && user) void loadDependents();
  }, [isHydrating, loadDependents, user]);

  return (
    <AppShell title={t("scr.027.title")} screenId="SCR-027">
      <WorkspaceGuard>
      <div style={{ display: "grid", gap: "1.25rem" }}>
        {error && <Banner tone="critical">{error}</Banner>}
        {notice && <Banner tone="success">{notice}</Banner>}

        <Card title="Active Patient Profile Switcher" subtitle="Switch between your primary profile and depth-1 family dependents (sent via X-Patient-Profile-Id).">
          <div style={{ display: "flex", gap: "0.75rem", flexWrap: "wrap", alignItems: "center" }}>
            {user?.patient_id && (
              <Button
                variant={activePatientProfileId === user.patient_id ? "filled" : "tonal"}
                onClick={() => setActivePatientProfileId(user.patient_id ?? null)}
              >
                Self ({user.full_name})
              </Button>
            )}
            {dependents.map((d) => (
              <Button
                key={d.id}
                variant={activePatientProfileId === d.id ? "filled" : "tonal"}
                onClick={() => setActivePatientProfileId(d.id)}
              >
                {d.first_name} {d.last_name} ({d.guardian_relationship})
              </Button>
            ))}
          </div>
        </Card>

        {loading && <StateView state="loading" title="Loading family profiles..." />}

        {!loading && dependents.length > 0 && (
          <Card title={`Linked Dependents (${dependents.length})`}>
            <div style={{ display: "grid", gap: "0.5rem" }}>
              {dependents.map((d) => (
                <div
                  key={d.id}
                  style={{
                    display: "flex",
                    justifyContent: "space-between",
                    alignItems: "center",
                    padding: "0.65rem 0.75rem",
                    borderBottom: "1px solid var(--m3-outline-variant)",
                  }}
                >
                  <div>
                    <strong>{d.first_name} {d.last_name}</strong> · MRN {d.mrn}
                    <div style={{ fontSize: "0.8rem", color: "var(--m3-on-surface-variant)" }}>
                      DOB: {d.date_of_birth} · {d.biological_sex} · {d.national_id_masked ?? "No ID"}
                    </div>
                  </div>
                  <StatusBadge label={d.guardian_relationship} tone="neutral" />
                </div>
              ))}
            </div>
          </Card>
        )}

        <Card title="Add Family Dependent (Max Depth 1)" subtitle="Guardian hierarchy is strictly enforced at database level.">
          <form
            onSubmit={async (e) => {
              e.preventDefault();
              setBusy(true);
              setError(null);
              setNotice(null);
              try {
                await apiRequest("/patients/me/dependents", {
                  method: "POST",
                  body: {
                    guardian_relationship: relationship,
                    first_name: firstName,
                    last_name: lastName,
                    date_of_birth: dob,
                    biological_sex: sex,
                    national_id_type: nationalId ? "NationalID" : undefined,
                    national_id_value: nationalId || undefined,
                  },
                  ctx: headersCtx(),
                  onTokenRefreshed: applyAuthResponse,
                });
                setFirstName("");
                setLastName("");
                setDob("");
                setNationalId("");
                setNotice("Dependent profile created.");
                await loadDependents();
              } catch (err) {
                setError(err instanceof ApiClientError ? err.problem.detail : "Failed to add dependent");
              } finally {
                setBusy(false);
              }
            }}
            style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(180px, 1fr))", gap: "0.75rem" }}
          >
            <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
              <span style={{ fontWeight: 600 }}>Relationship</span>
              <select className="m3-input" value={relationship} onChange={(e) => setRelationship(e.target.value)}>
                <option value="Child">Child</option>
                <option value="Spouse">Spouse</option>
                <option value="Parent">Parent</option>
                <option value="ElderlyDependent">ElderlyDependent</option>
                <option value="LegalWard">LegalWard</option>
              </select>
            </label>
            <TextField label="First Name" value={firstName} onChange={(e) => setFirstName(e.target.value)} required />
            <TextField label="Last Name" value={lastName} onChange={(e) => setLastName(e.target.value)} required />
            <TextField label="Date of Birth" type="date" value={dob} onChange={(e) => setDob(e.target.value)} required />
            <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
              <span style={{ fontWeight: 600 }}>Biological Sex</span>
              <select className="m3-input" value={sex} onChange={(e) => setSex(e.target.value)}>
                <option value="Female">Female</option>
                <option value="Male">Male</option>
              </select>
            </label>
            <TextField label="National ID (Optional)" value={nationalId} onChange={(e) => setNationalId(e.target.value)} />
            <div style={{ gridColumn: "1 / -1" }}>
              <Button type="submit" disabled={busy}>Create Dependent Profile</Button>
            </div>
          </form>
        </Card>
      </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
