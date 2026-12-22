"use client";

import React, { useState } from "react";
import { Button, TextField } from "@/ui/primitives";
import type { BranchDto, DepartmentDto } from "./types";

export function ProvisionStaffForm({
  branches,
  onSubmit,
  busy,
}: {
  branches: BranchDto[];
  onSubmit: (payload: {
    email: string;
    full_name: string;
    branch_id: string;
    staff_role: "Nurse" | "Receptionist" | "BillingSpecialist" | "Admin";
    employee_code: string;
    job_title?: string;
  }) => Promise<void>;
  busy: boolean;
}) {
  const [email, setEmail] = useState("");
  const [fullName, setFullName] = useState("");
  const [branchId, setBranchId] = useState(branches[0]?.id ?? "");
  const [staffRole, setStaffRole] = useState<"Nurse" | "Receptionist" | "BillingSpecialist" | "Admin">("Receptionist");
  const [employeeCode, setEmployeeCode] = useState("");
  const [jobTitle, setJobTitle] = useState("");

  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        const targetBranch = branchId || branches[0]?.id;
        if (!targetBranch) return;
        await onSubmit({
          email,
          full_name: fullName,
          branch_id: targetBranch,
          staff_role: staffRole,
          employee_code: employeeCode,
          job_title: jobTitle || undefined,
        });
        setEmail("");
        setFullName("");
        setEmployeeCode("");
        setJobTitle("");
      }}
      className="grid min-w-0 grid-cols-1 gap-3 @min-[560px]:grid-cols-2 @min-[900px]:grid-cols-3"
    >
      <TextField label="Full Name" value={fullName} onChange={(e) => setFullName(e.target.value)} required />
      <TextField label="Work Email" type="email" value={email} onChange={(e) => setEmail(e.target.value)} required />
      <label className="flex min-w-0 flex-col gap-1.5 text-body-sm">
        <span className="text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">Role</span>
        <select
          className="m3-input"
          value={staffRole}
          onChange={(e) => setStaffRole(e.target.value as "Nurse" | "Receptionist" | "BillingSpecialist" | "Admin")}
        >
          <option value="Nurse">Nurse</option>
          <option value="Receptionist">Receptionist</option>
          <option value="BillingSpecialist">BillingSpecialist</option>
          <option value="Admin">Admin</option>
        </select>
      </label>
      <label className="flex min-w-0 flex-col gap-1.5 text-body-sm">
        <span className="text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">Branch</span>
        <select className="m3-input" value={branchId || branches[0]?.id || ""} onChange={(e) => setBranchId(e.target.value)} required>
          {branches.map((b) => (
            <option key={b.id} value={b.id}>{b.name} ({b.code})</option>
          ))}
        </select>
      </label>
      <TextField label="Employee Code" placeholder="EMP-1042" value={employeeCode} onChange={(e) => setEmployeeCode(e.target.value)} required />
      <TextField label="Job Title" placeholder="Front Desk Lead" value={jobTitle} onChange={(e) => setJobTitle(e.target.value)} />
      <div style={{ display: "flex", alignItems: "flex-end" }}>
        <Button type="submit" disabled={busy || branches.length === 0}>Provision & Send Invite</Button>
      </div>
    </form>
  );
}

export function AssignClinicDoctorForm({
  branches,
  departments,
  onSubmit,
  busy,
}: {
  branches: BranchDto[];
  departments: DepartmentDto[];
  onSubmit: (payload: {
    doctor_id: string;
    branch_id: string | null;
    department_ids: string[];
    is_primary_branch: boolean;
  }) => Promise<void>;
  busy: boolean;
}) {
  const [doctorId, setDoctorId] = useState("");
  const [branchId, setBranchId] = useState(branches[0]?.id ?? "");
  const [deptId, setDeptId] = useState("");
  const [isPrimary, setIsPrimary] = useState(true);

  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        await onSubmit({
          doctor_id: doctorId.trim(),
          branch_id: branchId || branches[0]?.id || null,
          department_ids: deptId ? [deptId] : [],
          is_primary_branch: isPrimary,
        });
        setDoctorId("");
      }}
      className="grid min-w-0 grid-cols-1 gap-3 @min-[560px]:grid-cols-2 @min-[900px]:grid-cols-3"
    >
      <TextField label="Doctor UUID" placeholder="019..." value={doctorId} onChange={(e) => setDoctorId(e.target.value)} required />
      <label className="flex min-w-0 flex-col gap-1.5 text-body-sm">
        <span className="text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">Branch</span>
        <select className="m3-input" value={branchId || branches[0]?.id || ""} onChange={(e) => setBranchId(e.target.value)}>
          <option value="">All Branches</option>
          {branches.map((b) => (
            <option key={b.id} value={b.id}>{b.name}</option>
          ))}
        </select>
      </label>
      <label className="flex min-w-0 flex-col gap-1.5 text-body-sm">
        <span className="text-label-sm uppercase tracking-[0.5px] text-on-surface-variant">Primary Department</span>
        <select className="m3-input" value={deptId} onChange={(e) => setDeptId(e.target.value)}>
          <option value="">None</option>
          {departments.map((d) => (
            <option key={d.id} value={d.id}>{d.name}</option>
          ))}
        </select>
      </label>
      <label style={{ display: "flex", alignItems: "center", gap: "0.5rem", fontSize: "0.875rem", paddingTop: "1.4rem" }}>
        <input type="checkbox" checked={isPrimary} onChange={(e) => setIsPrimary(e.target.checked)} />
        <span>Primary Branch</span>
      </label>
      <div style={{ display: "flex", alignItems: "flex-end" }}>
        <Button type="submit" disabled={busy}>Assign Doctor</Button>
      </div>
    </form>
  );
}
