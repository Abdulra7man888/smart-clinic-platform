"use client";

import React, { useState } from "react";
import { Button, TextField } from "@/ui/primitives";
import type { BranchDto, DepartmentDto } from "./types";

export function CreateClinicForm({
  onSubmit,
  busy,
}: {
  onSubmit: (payload: { name: string; name_ar: string; slug: string; primary_color: string }) => Promise<void>;
  busy: boolean;
}) {
  const [name, setName] = useState("");
  const [nameAr, setNameAr] = useState("");
  const [slug, setSlug] = useState("");
  const [color, setColor] = useState("#007A78");

  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        await onSubmit({ name, name_ar: nameAr, slug, primary_color: color });
        setName("");
        setNameAr("");
        setSlug("");
      }}
      style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(180px, 1fr))", gap: "0.75rem" }}
    >
      <TextField label="Clinic Name (EN)" value={name} onChange={(e) => setName(e.target.value)} required />
      <TextField label="Clinic Name (AR)" value={nameAr} onChange={(e) => setNameAr(e.target.value)} required />
      <TextField label="Slug" placeholder="al-shifa-riyadh" value={slug} onChange={(e) => setSlug(e.target.value)} required />
      <TextField label="Brand Color" value={color} onChange={(e) => setColor(e.target.value)} />
      <div style={{ display: "flex", alignItems: "flex-end" }}>
        <Button type="submit" disabled={busy}>Provision Clinic</Button>
      </div>
    </form>
  );
}

export function CreateBranchForm({
  onSubmit,
  busy,
}: {
  onSubmit: (payload: {
    name: string;
    name_ar: string;
    code: string;
    branch_type: "Physical" | "Virtual" | "Hybrid";
    city: string;
    timezone: string;
  }) => Promise<void>;
  busy: boolean;
}) {
  const [name, setName] = useState("");
  const [nameAr, setNameAr] = useState("");
  const [code, setCode] = useState("");
  const [branchType, setBranchType] = useState<"Physical" | "Virtual" | "Hybrid">("Hybrid");
  const [city, setCity] = useState("Riyadh");
  const [timezone, setTimezone] = useState("Asia/Riyadh");

  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        await onSubmit({ name, name_ar: nameAr, code, branch_type: branchType, city, timezone });
        setName("");
        setNameAr("");
        setCode("");
      }}
      style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(170px, 1fr))", gap: "0.75rem" }}
    >
      <TextField label="Branch Name (EN)" value={name} onChange={(e) => setName(e.target.value)} required />
      <TextField label="Branch Name (AR)" value={nameAr} onChange={(e) => setNameAr(e.target.value)} required />
      <TextField label="Code" placeholder="RUH-OLAYA" value={code} onChange={(e) => setCode(e.target.value)} required />
      <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
        <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Type</span>
        <select
          className="m3-input"
          value={branchType}
          onChange={(e) => setBranchType(e.target.value as "Physical" | "Virtual" | "Hybrid")}
        >
          <option value="Physical">Physical</option>
          <option value="Virtual">Virtual</option>
          <option value="Hybrid">Hybrid</option>
        </select>
      </label>
      <TextField label="City" value={city} onChange={(e) => setCity(e.target.value)} />
      <TextField label="IANA Timezone" value={timezone} onChange={(e) => setTimezone(e.target.value)} required />
      <div style={{ display: "flex", alignItems: "flex-end" }}>
        <Button type="submit" disabled={busy}>Add Branch</Button>
      </div>
    </form>
  );
}

export function CreateDepartmentForm({
  branches,
  onSubmit,
  busy,
}: {
  branches: BranchDto[];
  onSubmit: (payload: { branch_id: string; name: string; name_ar: string; specialty_code: string }) => Promise<void>;
  busy: boolean;
}) {
  const [branchId, setBranchId] = useState(branches[0]?.id ?? "");
  const [name, setName] = useState("");
  const [nameAr, setNameAr] = useState("");
  const [code, setCode] = useState("");

  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        const targetBranch = branchId || branches[0]?.id;
        if (!targetBranch) return;
        await onSubmit({ branch_id: targetBranch, name, name_ar: nameAr, specialty_code: code });
        setName("");
        setNameAr("");
        setCode("");
      }}
      style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(170px, 1fr))", gap: "0.75rem" }}
    >
      <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
        <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Branch</span>
        <select className="m3-input" value={branchId || branches[0]?.id || ""} onChange={(e) => setBranchId(e.target.value)} required>
          {branches.map((b) => (
            <option key={b.id} value={b.id}>{b.name} ({b.code})</option>
          ))}
        </select>
      </label>
      <TextField label="Department (EN)" value={name} onChange={(e) => setName(e.target.value)} required />
      <TextField label="Department (AR)" value={nameAr} onChange={(e) => setNameAr(e.target.value)} required />
      <TextField label="Specialty Code" placeholder="CARDIO" value={code} onChange={(e) => setCode(e.target.value)} required />
      <div style={{ display: "flex", alignItems: "flex-end" }}>
        <Button type="submit" disabled={busy || branches.length === 0}>Add Department</Button>
      </div>
    </form>
  );
}

export function CreateRoomForm({
  branches,
  departments,
  onSubmit,
  busy,
}: {
  branches: BranchDto[];
  departments: DepartmentDto[];
  onSubmit: (payload: {
    branch_id: string;
    department_id: string | null;
    room_number: string;
    name: string;
    floor: string;
    room_type: string;
  }) => Promise<void>;
  busy: boolean;
}) {
  const [branchId, setBranchId] = useState(branches[0]?.id ?? "");
  const [deptId, setDeptId] = useState("");
  const [roomNumber, setRoomNumber] = useState("");
  const [name, setName] = useState("");
  const [floor, setFloor] = useState("2F");
  const [roomType, setRoomType] = useState("Consultation");

  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        const targetBranch = branchId || branches[0]?.id;
        if (!targetBranch) return;
        await onSubmit({
          branch_id: targetBranch,
          department_id: deptId || null,
          room_number: roomNumber,
          name,
          floor,
          room_type: roomType,
        });
        setRoomNumber("");
        setName("");
      }}
      style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(160px, 1fr))", gap: "0.75rem" }}
    >
      <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
        <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Branch</span>
        <select className="m3-input" value={branchId || branches[0]?.id || ""} onChange={(e) => setBranchId(e.target.value)} required>
          {branches.map((b) => (
            <option key={b.id} value={b.id}>{b.name}</option>
          ))}
        </select>
      </label>
      <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
        <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Department</span>
        <select className="m3-input" value={deptId} onChange={(e) => setDeptId(e.target.value)}>
          <option value="">General</option>
          {departments.map((d) => (
            <option key={d.id} value={d.id}>{d.name}</option>
          ))}
        </select>
      </label>
      <TextField label="Room #" placeholder="R-201" value={roomNumber} onChange={(e) => setRoomNumber(e.target.value)} required />
      <TextField label="Room Name" placeholder="Exam Room 201" value={name} onChange={(e) => setName(e.target.value)} required />
      <TextField label="Floor" value={floor} onChange={(e) => setFloor(e.target.value)} />
      <TextField label="Room Type" value={roomType} onChange={(e) => setRoomType(e.target.value)} />
      <div style={{ display: "flex", alignItems: "flex-end" }}>
        <Button type="submit" disabled={busy || branches.length === 0}>Provision Room</Button>
      </div>
    </form>
  );
}
