"use client";

import React, { useState } from "react";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { Banner, Button, TextField } from "@/ui/primitives";
import { addDaysIso, toIsoDate, type VisitType, type WaitlistEntryDto } from "./types";

export function WaitlistSheet({
  clinicId,
  branchId,
  doctorId,
  defaultVisitType = "Video",
  onJoined,
}: {
  clinicId: string;
  branchId: string;
  doctorId: string;
  defaultVisitType?: VisitType;
  onJoined?: (entry: WaitlistEntryDto) => void;
}) {
  const { user, headersCtx, applyAuthResponse } = useAuth();
  const [visitType, setVisitType] = useState<VisitType>(defaultVisitType);
  const [dateFrom, setDateFrom] = useState(() => toIsoDate(new Date()));
  const [dateTo, setDateTo] = useState(() => addDaysIso(toIsoDate(new Date()), 7));
  const [windowPref, setWindowPref] = useState("Any");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [joinedEntry, setJoinedEntry] = useState<WaitlistEntryDto | null>(null);

  if (!user) {
    return (
      <Banner tone="info">
        Sign in as a Patient to join this doctor&apos;s waitlist for automatic slot-release alerts.
      </Banner>
    );
  }

  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        setBusy(true);
        setError(null);
        try {
          const res = await apiRequest<WaitlistEntryDto>("/waitlist", {
            method: "POST",
            body: {
              clinic_id: clinicId,
              branch_id: branchId,
              doctor_id: doctorId,
              preferred_visit_type: visitType,
              preferred_date_from: dateFrom,
              preferred_date_to: dateTo,
              preferred_time_window: windowPref,
            },
            ctx: headersCtx(),
            onTokenRefreshed: applyAuthResponse,
          });
          setJoinedEntry(res.data);
          onJoined?.(res.data);
        } catch (err) {
          setError(err instanceof ApiClientError ? err.problem.detail : "Failed to join waitlist");
        } finally {
          setBusy(false);
        }
      }}
      style={{ display: "grid", gap: "0.75rem" }}
    >
      {error && <Banner tone="critical">{error}</Banner>}
      {joinedEntry && (
        <Banner tone="success">
          Waitlist enrollment confirmed! You will receive a 30-minute priority offer if a matching slot opens.
        </Banner>
      )}
      <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(160px, 1fr))", gap: "0.75rem" }}>
        <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
          <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Visit Type</span>
          <select
            className="m3-input"
            value={visitType}
            onChange={(e) => setVisitType(e.target.value as VisitType)}
          >
            <option value="Video">Video</option>
            <option value="AudioOnly">Audio Only</option>
            <option value="InPerson">In-Person</option>
          </select>
        </label>
        <TextField label="From Date" type="date" value={dateFrom} onChange={(e) => setDateFrom(e.target.value)} required />
        <TextField label="To Date" type="date" value={dateTo} onChange={(e) => setDateTo(e.target.value)} required />
        <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
          <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Time Preference</span>
          <select className="m3-input" value={windowPref} onChange={(e) => setWindowPref(e.target.value)}>
            <option value="Any">Any time</option>
            <option value="Morning">Morning</option>
            <option value="Afternoon">Afternoon</option>
            <option value="Evening">Evening</option>
          </select>
        </label>
      </div>
      <div>
        <Button type="submit" variant="tonal" disabled={busy}>
          {busy ? "Joining Waitlist..." : "Join Auto-Backfill Waitlist"}
        </Button>
      </div>
    </form>
  );
}
