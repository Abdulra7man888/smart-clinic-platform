"use client";

import React, { useState } from "react";
import { Button, TextField } from "@/ui/primitives";
import type { ClinicDto } from "./types";

export function ClinicPolicyForm({
  clinic,
  onSave,
  busy,
}: {
  clinic: ClinicDto;
  onSave: (payload: Record<string, unknown>) => Promise<void>;
  busy: boolean;
}) {
  const [freeWindow, setFreeWindow] = useState(String(clinic.cancellation_free_window_hours));
  const [graceMins, setGraceMins] = useState(String(clinic.no_show_grace_minutes));
  const [lateFee, setLateFee] = useState(String(clinic.late_cancel_fee_percent));
  const [bgTtl, setBgTtl] = useState(String(clinic.break_glass_ttl_minutes));
  const [clinicalYrs, setClinicalYrs] = useState(String(clinic.retention_years_clinical));
  const [financialYrs, setFinancialYrs] = useState(String(clinic.retention_years_financial));

  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        await onSave({
          cancellation_free_window_hours: Number(freeWindow),
          no_show_grace_minutes: Number(graceMins),
          late_cancel_fee_percent: Number(lateFee),
          break_glass_ttl_minutes: Number(bgTtl),
          retention_years_clinical: Number(clinicalYrs),
          retention_years_financial: Number(financialYrs),
        });
      }}
      style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(210px, 1fr))", gap: "0.9rem" }}
    >
      <TextField label="Free Cancellation Window (hrs)" type="number" min={0} value={freeWindow} onChange={(e) => setFreeWindow(e.target.value)} />
      <TextField label="No-Show Grace (mins)" type="number" min={0} value={graceMins} onChange={(e) => setGraceMins(e.target.value)} />
      <TextField label="Late Cancel Fee (%)" type="number" min={0} max={100} value={lateFee} onChange={(e) => setLateFee(e.target.value)} />
      <TextField label="Break-Glass TTL (15–60 mins)" type="number" min={15} max={60} value={bgTtl} onChange={(e) => setBgTtl(e.target.value)} />
      <TextField label="Clinical Retention (yrs ≥ 5)" type="number" min={5} value={clinicalYrs} onChange={(e) => setClinicalYrs(e.target.value)} />
      <TextField label="Financial Retention (yrs ≥ 5)" type="number" min={5} value={financialYrs} onChange={(e) => setFinancialYrs(e.target.value)} />
      <div style={{ gridColumn: "1 / -1" }}>
        <Button type="submit" disabled={busy}>Save Governance Settings</Button>
      </div>
    </form>
  );
}

export function PublishConsentForm({
  onPublish,
  busy,
}: {
  onPublish: (payload: {
    consent_type: string;
    version: string;
    title: string;
    title_ar: string;
    body_markdown: string;
    body_markdown_ar: string;
    is_mandatory: boolean;
  }) => Promise<void>;
  busy: boolean;
}) {
  const [consentType, setConsentType] = useState("Telemedicine");
  const [version, setVersion] = useState("2026.2");
  const [title, setTitle] = useState("");
  const [titleAr, setTitleAr] = useState("");
  const [body, setBody] = useState("");
  const [bodyAr, setBodyAr] = useState("");
  const [isMandatory, setIsMandatory] = useState(true);

  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        await onPublish({
          consent_type: consentType,
          version,
          title,
          title_ar: titleAr,
          body_markdown: body,
          body_markdown_ar: bodyAr,
          is_mandatory: isMandatory,
        });
        setTitle("");
        setTitleAr("");
        setBody("");
        setBodyAr("");
      }}
      style={{ display: "grid", gap: "0.75rem" }}
    >
      <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(180px, 1fr))", gap: "0.75rem" }}>
        <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
          <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Consent Type</span>
          <select className="m3-input" value={consentType} onChange={(e) => setConsentType(e.target.value)}>
            <option value="Telemedicine">Telemedicine</option>
            <option value="PrivacyPolicy">PrivacyPolicy</option>
            <option value="SessionRecording">SessionRecording</option>
            <option value="AIScribe">AIScribe</option>
            <option value="DataProcessing">DataProcessing</option>
            <option value="GuardianConsent">GuardianConsent</option>
          </select>
        </label>
        <TextField label="Version" value={version} onChange={(e) => setVersion(e.target.value)} required />
        <TextField label="Title (EN)" value={title} onChange={(e) => setTitle(e.target.value)} required />
        <TextField label="Title (AR)" value={titleAr} onChange={(e) => setTitleAr(e.target.value)} required />
      </div>
      <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
        <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Body Markdown (EN)</span>
        <textarea className="m3-input" rows={3} value={body} onChange={(e) => setBody(e.target.value)} required />
      </label>
      <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
        <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Body Markdown (AR)</span>
        <textarea className="m3-input" rows={3} dir="rtl" value={bodyAr} onChange={(e) => setBodyAr(e.target.value)} required />
      </label>
      <label style={{ display: "flex", alignItems: "center", gap: "0.5rem", fontSize: "0.875rem" }}>
        <input type="checkbox" checked={isMandatory} onChange={(e) => setIsMandatory(e.target.checked)} />
        <span>Mandatory (triggers 428 Consent Gate until signed)</span>
      </label>
      <div>
        <Button type="submit" disabled={busy}>Publish New Consent Version</Button>
      </div>
    </form>
  );
}
