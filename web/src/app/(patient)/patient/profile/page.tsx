"use client";

import React, { useCallback, useEffect, useState } from "react";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import { PatientProfileForm } from "@/features/identity-tenancy/PatientProfileForm";
import type { PatientProfileDto } from "@/features/identity-tenancy/types";

export default function PatientProfilePage() {
  const { user, activePatientProfileId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const { t } = useI18n();
  const targetPatientId = activePatientProfileId ?? user?.patient_id ?? null;

  const [profile, setProfile] = useState<PatientProfileDto | null>(null);
  const [etag, setEtag] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [conflict, setConflict] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  const loadProfile = useCallback(async () => {
    if (!targetPatientId) return;
    setLoading(true);
    setError(null);
    setConflict(false);
    try {
      const res = await apiRequest<PatientProfileDto>(`/patients/${targetPatientId}`, {
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      setProfile(res.data);
      setEtag(res.etag);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load patient profile");
    } finally {
      setLoading(false);
    }
  }, [applyAuthResponse, headersCtx, targetPatientId]);

  useEffect(() => {
    if (!isHydrating) {
      if (targetPatientId) {
        void loadProfile();
      } else {
        setLoading(false);
      }
    }
  }, [isHydrating, loadProfile, targetPatientId]);

  return (
    <AppShell title={t("scr.026.title")} screenId="SCR-026">
      <WorkspaceGuard>
      <div style={{ display: "grid", gap: "1.25rem" }}>
        {error && <Banner tone="critical">{error}</Banner>}
        {conflict && (
          <Banner
            tone="warning"
            action={<Button variant="tonal" onClick={() => loadProfile()}>Reload Latest</Button>}
          >
            Concurrent modification detected (412 Precondition Failed). Reload the latest profile before saving.
          </Banner>
        )}
        {notice && <Banner tone="success">{notice}</Banner>}
        {loading && <StateView state="loading" title="Loading encrypted health profile..." />}

        {!loading && profile && targetPatientId && (
          <Card
            title={`${profile.first_name} ${profile.last_name}`}
            subtitle="National ID and address are encrypted at rest with AES-256-GCM; saves use ETag / If-Match optimistic locking."
          >
            <PatientProfileForm
              key={etag ?? profile.id}
              profile={profile}
              etag={etag}
              busy={busy}
              onSave={async (payload) => {
                setBusy(true);
                setError(null);
                setConflict(false);
                setNotice(null);
                try {
                  const res = await apiRequest<PatientProfileDto>(`/patients/${targetPatientId}`, {
                    method: "PATCH",
                    body: payload,
                    ctx: headersCtx({ ifMatch: etag }),
                    onTokenRefreshed: applyAuthResponse,
                  });
                  setProfile(res.data);
                  setEtag(res.etag);
                  setNotice("Health profile saved with updated ETag.");
                } catch (err) {
                  if (err instanceof ApiClientError && err.problem.status === 412) {
                    setConflict(true);
                  } else {
                    setError(err instanceof ApiClientError ? err.problem.detail : "Failed to save profile");
                  }
                } finally {
                  setBusy(false);
                }
              }}
            />
          </Card>
        )}
      </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
