"use client";

import React, { useCallback, useEffect, useState } from "react";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge, TextField } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import type { DoctorDetailDto } from "@/features/identity-tenancy/types";

export default function DoctorCredentialsPage() {
  const { user, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t } = useI18n();
  const [doctor, setDoctor] = useState<DoctorDetailDto | null>(null);
  const [bio, setBio] = useState("");
  const [bioAr, setBioAr] = useState("");
  const [languages, setLanguages] = useState("en,ar");
  const [accepting, setAccepting] = useState(true);
  const [availableNow, setAvailableNow] = useState(false);

  const [licenseNumber, setLicenseNumber] = useState("");
  const [authority, setAuthority] = useState("SCFHS");
  const [expiresAt, setExpiresAt] = useState("");
  const [docKey, setDocKey] = useState("licenses/scfhs-renewal.pdf");

  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const loadSelf = useCallback(async () => {
    if (!user) return;
    setLoading(true);
    try {
      const res = await apiRequest<DoctorDetailDto>("/doctors/me", {
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      const d = res.data;
      setDoctor(d);
      setBio(d.bio ?? "");
      setBioAr(d.bio_ar ?? "");
      setLanguages(d.languages.join(","));
      setAccepting(d.is_accepting_patients);
      setAvailableNow(d.is_available_now);
      setLicenseNumber(d.license_number);
      setAuthority(d.license_issuing_authority);
      setExpiresAt(d.license_expires_at);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load doctor profile");
    } finally {
      setLoading(false);
    }
  }, [applyAuthResponse, headersCtx, user]);

  useEffect(() => {
    if (!isHydrating && user) void loadSelf();
  }, [isHydrating, loadSelf, user]);

  return (
    <AppShell title={t("scr.040.title")} screenId="SCR-040">
      <WorkspaceGuard>
      <div className="grid min-w-0 grid-cols-1 gap-5">
        {error && <Banner tone="critical">{error}</Banner>}
        {notice && <Banner tone="success">{notice}</Banner>}
        {loading && <StateView state="loading" title="Loading doctor profile..." />}

        {!loading && doctor && (
          <>
            <Card
              title={/^Dr\.?\s+/i.test(doctor.full_name) ? doctor.full_name : `Dr. ${doctor.full_name}`}
              subtitle="Manage your public bilingual profile and real-time availability."
            >
              <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap", marginBottom: "1rem" }}>
                <StatusBadge
                  label={`Status: ${doctor.verification_status}`}
                  tone={doctor.verification_status === "Approved" ? "success" : "warning"}
                />
                <StatusBadge label={`${doctor.license_issuing_authority} #${doctor.license_number}`} />
                <StatusBadge label={`Expires ${doctor.license_expires_at}`} />
              </div>
              {doctor.verification_rejection_reason && (
                <Banner tone="critical">Rejection feedback: {doctor.verification_rejection_reason}</Banner>
              )}

              <form
                onSubmit={async (e) => {
                  e.preventDefault();
                  setBusy(true);
                  setError(null);
                  setNotice(null);
                  try {
                    const updated = await apiRequest<DoctorDetailDto>("/doctors/me", {
                      method: "PATCH",
                      body: {
                        bio,
                        bio_ar: bioAr,
                        languages: languages.split(",").map((s) => s.trim()).filter(Boolean),
                        is_accepting_patients: accepting,
                        is_available_now: availableNow,
                      },
                      ctx: headersCtx(),
                      onTokenRefreshed: applyAuthResponse,
                    });
                    setDoctor(updated.data);
                    setNotice("Doctor profile updated.");
                  } catch (err) {
                    setError(err instanceof ApiClientError ? err.problem.detail : "Update failed");
                  } finally {
                    setBusy(false);
                  }
                }}
                style={{ display: "grid", gap: "0.75rem", marginTop: "0.75rem" }}
              >
                <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
                  <span style={{ fontWeight: 600 }}>Bio (EN)</span>
                  <textarea className="m3-input" rows={3} value={bio} onChange={(e) => setBio(e.target.value)} />
                </label>
                <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
                  <span style={{ fontWeight: 600 }}>Bio (AR)</span>
                  <textarea className="m3-input" rows={3} dir="rtl" value={bioAr} onChange={(e) => setBioAr(e.target.value)} />
                </label>
                <TextField label="Languages (comma-separated)" value={languages} onChange={(e) => setLanguages(e.target.value)} />
                <div style={{ display: "flex", gap: "1.5rem", flexWrap: "wrap" }}>
                  <label style={{ display: "flex", alignItems: "center", gap: "0.45rem", fontSize: "0.875rem" }}>
                    <input type="checkbox" checked={accepting} onChange={(e) => setAccepting(e.target.checked)} />
                    <span>Accepting new patients</span>
                  </label>
                  <label style={{ display: "flex", alignItems: "center", gap: "0.45rem", fontSize: "0.875rem" }}>
                    <input type="checkbox" checked={availableNow} onChange={(e) => setAvailableNow(e.target.checked)} />
                    <span>Available for instant telemedicine</span>
                  </label>
                </div>
                <div>
                  <Button type="submit" disabled={busy}>Save Profile</Button>
                </div>
              </form>
            </Card>

            <Card title="Submit Medical License Credentials" subtitle="Submitting credentials transitions your profile to Pending for Clinic Admin verification.">
              <form
                onSubmit={async (e) => {
                  e.preventDefault();
                  setBusy(true);
                  setError(null);
                  setNotice(null);
                  try {
                    const updated = await apiRequest<DoctorDetailDto>("/doctors/me/credentials/submit", {
                      method: "POST",
                      body: {
                        license_number: licenseNumber,
                        license_issuing_authority: authority,
                        license_expires_at: expiresAt,
                        license_document_storage_key: docKey,
                        specialty_certificates: [],
                      },
                      ctx: headersCtx(),
                      onTokenRefreshed: applyAuthResponse,
                    });
                    setDoctor(updated.data);
                    setNotice("Credentials submitted for Clinic Admin review.");
                  } catch (err) {
                    setError(err instanceof ApiClientError ? err.problem.detail : "Submission failed");
                  } finally {
                    setBusy(false);
                  }
                }}
                className="grid min-w-0 grid-cols-1 gap-3 @min-[560px]:grid-cols-2"
              >
                <TextField label="License Number" value={licenseNumber} onChange={(e) => setLicenseNumber(e.target.value)} required />
                <TextField label="Issuing Authority" value={authority} onChange={(e) => setAuthority(e.target.value)} required />
                <TextField label="Expiration Date" type="date" value={expiresAt} onChange={(e) => setExpiresAt(e.target.value)} required />
                <TextField label="Uploaded Document Key (S3/MinIO)" value={docKey} onChange={(e) => setDocKey(e.target.value)} required />
                <div className="col-span-full">
                  <Button type="submit" variant="tonal" disabled={busy}>Submit for Verification</Button>
                </div>
              </form>
            </Card>
          </>
        )}
      </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
