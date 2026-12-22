"use client";

import React, { useState } from "react";
import { apiRequest, ApiClientError } from "@/lib/api-client";
import { useAuth } from "@/lib/auth-context";
import { useI18n } from "@/lib/i18n";
import { AppShell } from "@/ui/AppShell";
import { Banner, Button, Card, StatusBadge, TextField } from "@/ui/primitives";
import { WorkspaceGuard } from "@/ui/WorkspaceGuard";
import type { PatientProfileDto, PatientSummaryDto } from "@/features/identity-tenancy/types";

export default function WalkInRegistrationPage() {
  const { headersCtx, applyAuthResponse } = useAuth();
  const { t } = useI18n();

  const [searchQ, setSearchQ] = useState("");
  const [matches, setMatches] = useState<PatientSummaryDto[]>([]);
  const [searching, setSearching] = useState(false);

  const [firstName, setFirstName] = useState("");
  const [lastName, setLastName] = useState("");
  const [fullNameAr, setFullNameAr] = useState("");
  const [dob, setDob] = useState("");
  const [sex, setSex] = useState("Male");
  const [phone, setPhone] = useState("+9665");
  const [email, setEmail] = useState("");
  const [nationalIdType, setNationalIdType] = useState("NationalID");
  const [nationalIdValue, setNationalIdValue] = useState("");
  const [vatExempt, setVatExempt] = useState(true);

  const [busy, setBusy] = useState(false);
  const [created, setCreated] = useState<PatientProfileDto | null>(null);
  const [error, setError] = useState<string | null>(null);

  const handleSearch = async (e: React.FormEvent) => {
    e.preventDefault();
    setSearching(true);
    setError(null);
    try {
      const qs = searchQ.trim() ? `?q=${encodeURIComponent(searchQ.trim())}` : "";
      const res = await apiRequest<{ data: PatientSummaryDto[] }>(`/patients/search${qs}`, {
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      setMatches(res.data.data);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Patient search failed");
    } finally {
      setSearching(false);
    }
  };

  const handleRegister = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    setCreated(null);
    try {
      const res = await apiRequest<PatientProfileDto>("/patients/walk-in", {
        method: "POST",
        body: {
          first_name: firstName,
          last_name: lastName,
          full_name_ar: fullNameAr || undefined,
          date_of_birth: dob,
          biological_sex: sex,
          is_vat_exempt_citizen: vatExempt,
          national_id_type: nationalIdValue ? nationalIdType : undefined,
          national_id_value: nationalIdValue || undefined,
          contact_phone: phone,
          contact_email: email || undefined,
        },
        ctx: headersCtx(),
        onTokenRefreshed: applyAuthResponse,
      });
      setCreated(res.data);
      setFirstName("");
      setLastName("");
      setFullNameAr("");
      setNationalIdValue("");
    } catch (err) {
      setError(err instanceof ApiClientError ? err.problem.detail : "Walk-in registration failed");
    } finally {
      setBusy(false);
    }
  };

  return (
    <AppShell title={t("scr.048.title")} screenId="SCR-048">
      <WorkspaceGuard requireClinic>
      <div className="grid min-w-0 grid-cols-1 gap-5">
        {error && <Banner tone="critical">{error}</Banner>}
        {created && (
          <Banner tone="success">
            Walk-in patient registered: <strong>{created.first_name} {created.last_name}</strong> · MRN{" "}
            <code>{created.mrn}</code>
          </Banner>
        )}

        <Card title="Duplicate Check (Clinic Patient Search)" subtitle="Search by MRN, exact National ID (HMAC blind index), phone, or bilingual name before creating a new MRN.">
          <form onSubmit={handleSearch} className="flex min-w-0 flex-wrap items-end gap-3">
            <div className="min-w-0 flex-1 basis-full @min-[520px]:basis-[240px]">
              <TextField label="MRN, National ID, Phone, or Name" value={searchQ} onChange={(e) => setSearchQ(e.target.value)} />
            </div>
            <Button type="submit" variant="tonal" disabled={searching}>Check Existing</Button>
          </form>
          {matches.length > 0 && (
            <div className="mt-3.5 grid min-w-0 gap-2">
              {matches.map((m) => (
                <div key={m.id} className="flex flex-wrap items-center justify-between gap-2 border-b border-outline-variant px-2 py-2">
                  <span className="min-w-0 text-body-md"><strong>{m.first_name} {m.last_name}</strong> · {m.mrn} · DOB {m.date_of_birth}</span>
                  <StatusBadge label="Existing MRN" tone="warning" />
                </div>
              ))}
            </div>
          )}
        </Card>

        <Card title="New Walk-In Patient" subtitle="Links registered_clinic_id automatically so the patient is immediately bookable and later claimable via OTP signup.">
          <form onSubmit={handleRegister} className="grid min-w-0 grid-cols-1 gap-3 @min-[560px]:grid-cols-2 @min-[900px]:grid-cols-3">
            <TextField label="First Name" value={firstName} onChange={(e) => setFirstName(e.target.value)} required />
            <TextField label="Last Name" value={lastName} onChange={(e) => setLastName(e.target.value)} required />
            <TextField label="Arabic Full Name" dir="rtl" value={fullNameAr} onChange={(e) => setFullNameAr(e.target.value)} />
            <TextField label="Date of Birth" type="date" value={dob} onChange={(e) => setDob(e.target.value)} required />
            <label className="flex min-w-0 flex-col gap-1.5 text-body-sm">
              <span className="text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">Biological Sex</span>
              <select className="m3-input" value={sex} onChange={(e) => setSex(e.target.value)}>
                <option value="Male">Male</option>
                <option value="Female">Female</option>
              </select>
            </label>
            <TextField label="Mobile (E.164)" value={phone} onChange={(e) => setPhone(e.target.value)} required />
            <TextField label="Email (Optional)" type="email" value={email} onChange={(e) => setEmail(e.target.value)} />
            <label className="flex min-w-0 flex-col gap-1.5 text-body-sm">
              <span className="text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">ID Type</span>
              <select className="m3-input" value={nationalIdType} onChange={(e) => setNationalIdType(e.target.value)}>
                <option value="NationalID">National ID</option>
                <option value="Iqama">Iqama</option>
                <option value="Passport">Passport</option>
              </select>
            </label>
            <TextField label="National ID / Iqama" value={nationalIdValue} onChange={(e) => setNationalIdValue(e.target.value)} />
            <label className="flex items-center gap-2 pt-2 text-body-md @min-[560px]:pt-6">
              <input type="checkbox" checked={vatExempt} onChange={(e) => setVatExempt(e.target.checked)} />
              <span>VAT-Exempt Citizen (KSA)</span>
            </label>
            <div className="col-span-full">
              <Button type="submit" disabled={busy}>Register Walk-In & Generate MRN</Button>
            </div>
          </form>
        </Card>
      </div>
      </WorkspaceGuard>
    </AppShell>
  );
}
