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
      className="grid min-w-0 grid-cols-1 gap-4"
    >
      <div className="flex flex-wrap items-center gap-2">
        <StatusBadge label={`MRN: ${profile.mrn}`} />
        <StatusBadge label={profile.national_id_masked ? `ID: ${profile.national_id_masked}` : "No National ID"} />
        {etag && <StatusBadge label={`ETag: ${etag}`} tone="success" />}
      </div>

      <div className="grid min-w-0 grid-cols-1 gap-3 @min-[560px]:grid-cols-2 @min-[900px]:grid-cols-3">
        <TextField label="First Name" value={firstName} onChange={(e) => setFirstName(e.target.value)} required />
        <TextField label="Last Name" value={lastName} onChange={(e) => setLastName(e.target.value)} required />
        <TextField label="Arabic Full Name" dir="rtl" value={fullNameAr} onChange={(e) => setFullNameAr(e.target.value)} />
        <TextField label="Blood Type" placeholder="O+" value={bloodType} onChange={(e) => setBloodType(e.target.value)} />
        <TextField label="Contact Phone" value={phone} onChange={(e) => setPhone(e.target.value)} />
        <TextField label="Encrypted Address" value={address} onChange={(e) => setAddress(e.target.value)} />
      </div>

      <div className="grid min-w-0 grid-cols-1 gap-3 @min-[560px]:grid-cols-2">
        <label className="flex min-w-0 flex-col gap-1.5 text-body-sm">
          <span className="text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">ID Type</span>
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

      <div className="grid min-w-0 grid-cols-1 gap-3 @min-[560px]:grid-cols-2 @min-[900px]:grid-cols-3">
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
