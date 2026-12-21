"use client";

import React, { useEffect, useState } from "react";
import Link from "next/link";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StateView, StatusBadge } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import type { PatientDashboardDto } from "@/features/identity-tenancy/types";

export default function PatientDashboardPage() {
  const { user, activePatientProfileId, headersCtx, applyAuthResponse, isHydrating } = useAuth();
  const [data, setData] = useState<PatientDashboardDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (isHydrating || !user) return;
    setLoading(true);
    apiRequest<PatientDashboardDto>("/patients/me/dashboard", {
      ctx: headersCtx(),
      onTokenRefreshed: applyAuthResponse,
    })
      .then((res) => setData(res.data))
      .catch((err) => setError(err instanceof ApiClientError ? err.problem.detail : "Failed to load patient dashboard"))
      .finally(() => setLoading(false));
  }, [activePatientProfileId, applyAuthResponse, headersCtx, isHydrating, user]);

  return (
    <AppShell title="Patient Health Portal" screenId="SCR-010">
      <WorkspaceGuard>
      <div style={{ display: "grid", gap: "1.25rem" }}>
        {error && <Banner tone="critical">{error}</Banner>}
        {activePatientProfileId && user?.patient_id && activePatientProfileId !== user.patient_id && (
          <Banner tone="info" action={<Link href="/patient/dependents"><Button variant="tonal">Switch Profile</Button></Link>}>
            Acting on behalf of dependent profile <code>{activePatientProfileId.slice(0, 8)}</code>.
          </Banner>
        )}

        {loading && <StateView state="loading" title="Loading your health dashboard..." />}

        {!loading && data && (
          <>
            <Card title="Upcoming Appointment" subtitle="Your next confirmed video or in-person clinic visit.">
              {data.next_appointment ? (
                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: "0.75rem" }}>
                  <div>
                    <strong>{data.next_appointment.appointment_number}</strong> · {data.next_appointment.visit_type}
                    <div style={{ fontSize: "0.85rem", color: "var(--m3-on-surface-variant)" }}>
                      {new Date(data.next_appointment.scheduled_start_at).toLocaleString()}
                    </div>
                  </div>
                  <StatusBadge label={data.next_appointment.status} tone="success" />
                </div>
              ) : (
                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: "0.75rem" }}>
                  <span style={{ color: "var(--m3-on-surface-variant)" }}>No upcoming appointments scheduled.</span>
                  <Link href="/patient/doctors"><Button>Find a Doctor</Button></Link>
                </div>
              )}
            </Card>

            <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(190px, 1fr))", gap: "1rem" }}>
              <Card title="Pending Pre-Visit Triage">
                <div style={{ fontSize: "2rem", fontWeight: 800, color: "var(--m3-primary)" }}>{data.pending_triage_count}</div>
              </Card>
              <Card title="Unpaid Invoices">
                <div style={{ fontSize: "2rem", fontWeight: 800 }}>{data.unpaid_invoices_count}</div>
              </Card>
              <Card title="Active Prescriptions">
                <div style={{ fontSize: "2rem", fontWeight: 800 }}>{data.active_prescriptions_count}</div>
              </Card>
              <Card title="Unread Notifications">
                <div style={{ fontSize: "2rem", fontWeight: 800 }}>{data.unread_notifications_count}</div>
              </Card>
            </div>

            <Card title="Quick Actions">
              <div style={{ display: "flex", gap: "0.75rem", flexWrap: "wrap" }}>
                <Link href="/patient/doctors"><Button>Book Appointment</Button></Link>
                <Link href="/patient/profile"><Button variant="tonal">Health Profile & Medical History</Button></Link>
                <Link href="/patient/dependents"><Button variant="outlined">Family & Dependents</Button></Link>
                <Link href="/account"><Button variant="outlined">Account & Security</Button></Link>
              </div>
            </Card>
          </>
        )}
      </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
