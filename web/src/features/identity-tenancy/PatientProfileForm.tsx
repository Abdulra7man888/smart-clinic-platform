"use client";

import React, { useState } from "react";
import { Button, StatusBadge, TextField } from "@/ui/primitives";
import type { PatientProfileDto } from "./types";

export function PatientProfileForm({
  profile,
  etag,
  onSave,
  busy,
}: {
  profile: PatientProfileDto;
  etag: string | null;
  onSave: (payload: Record<string, unknown>) => Promise<void>;
  busy: boolean;
}) {
  const [firstName, setFirstName] = useState(profile.first_name);
  const [lastName, setLastName] = useState(profile.last_name);
  const [fullNameAr, setFullNameAr] = useState(profile.full_name_ar ?? "");
  const [bloodType, setBloodType] = useState(profile.blood_type ?? "");
  const [phone, setPhone] = useState(profile.contact_phone ?? "");
  const [address, setAddress] = useState(profile.address ?? "");
  const [nationalIdType, setNationalIdType] = useState(profile.national_id_type ?? "NationalID");
  const [newNationalId, setNewNationalId] = useState("");
  const [emergencyName, setEmergencyName] = useState(profile.emergency_contact_name ?? "");
  const [emergencyPhone, setEmergencyPhone] = useState(profile.emergency_contact_phone ?? "");
  const [emergencyRelation, setEmergencyRelation] = useState(profile.emergency_contact_relation ?? "");

  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        const payload: Record<string, unknown> = {
          first_name: firstName,
          last_name: lastName,
          full_name_ar: fullNameAr || undefined,
          blood_type: bloodType || undefined,
          contact_phone: phone || undefined,
          address: address || undefined,
          emergency_contact_name: emergencyName || undefined,
          emergency_contact_phone: emergencyPhone || undefined,
          emergency_contact_relation: emergencyRelation || undefined,
        };
        if (newNationalId.trim()) {
          payload.national_id_type = nationalIdType;
          payload.national_id_value = newNationalId.trim();
        }
        await onSave(payload);
        setNewNationalId("");
      }}
      style={{ display: "grid", gap: "1rem" }}
    >
      <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap", alignItems: "center" }}>
        <StatusBadge label={`MRN: ${profile.mrn}`} />
        <StatusBadge label={profile.national_id_masked ? `ID: ${profile.national_id_masked}` : "No National ID"} />
        {etag && <StatusBadge label={`ETag: ${etag}`} tone="success" />}
      </div>

      <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(200px, 1fr))", gap: "0.75rem" }}>
        <TextField label="First Name" value={firstName} onChange={(e) => setFirstName(e.target.value)} required />
        <TextField label="Last Name" value={lastName} onChange={(e) => setLastName(e.target.value)} required />
        <TextField label="Arabic Full Name" dir="rtl" value={fullNameAr} onChange={(e) => setFullNameAr(e.target.value)} />
        <TextField label="Blood Type" placeholder="O+" value={bloodType} onChange={(e) => setBloodType(e.target.value)} />
        <TextField label="Contact Phone" value={phone} onChange={(e) => setPhone(e.target.value)} />
        <TextField label="Encrypted Address" value={address} onChange={(e) => setAddress(e.target.value)} />
      </div>

      <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(200px, 1fr))", gap: "0.75rem" }}>
        <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
          <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>ID Type</span>
          <select className="m3-input" value={nationalIdType} onChange={(e) => setNationalIdType(e.target.value)}>
            <option value="NationalID">National ID (Saudi)</option>
            <option value="Iqama">Iqama</option>
            <option value="Passport">Passport</option>
          </select>
        </label>
        <TextField
          label="Update National ID (AEAD encrypted)"
          placeholder="Leave blank to keep existing"
          value={newNationalId}
          onChange={(e) => setNewNationalId(e.target.value)}
        />
      </div>

      <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(200px, 1fr))", gap: "0.75rem" }}>
        <TextField label="Emergency Contact Name" value={emergencyName} onChange={(e) => setEmergencyName(e.target.value)} />
        <TextField label="Emergency Contact Phone" value={emergencyPhone} onChange={(e) => setEmergencyPhone(e.target.value)} />
        <TextField label="Relationship" value={emergencyRelation} onChange={(e) => setEmergencyRelation(e.target.value)} />
      </div>

      <div>
        <Button type="submit" disabled={busy}>Save Health Profile (If-Match)</Button>
      </div>
    </form>
  );
}
