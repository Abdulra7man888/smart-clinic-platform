"use client";

import React, { useState } from "react";
import type { BranchDto } from "@/features/identity-tenancy/types";
import { Button, TextField } from "@/ui/primitives";
import { DAY_OF_WEEK_LABELS, toIsoDate, type VisitType } from "./types";

const ALL_VISIT_TYPES: VisitType[] = ["Video", "AudioOnly", "InPerson"];

export function CreateScheduleTemplateForm({
  branches,
  busy,
  onSubmit,
}: {
  branches: BranchDto[];
  busy: boolean;
  onSubmit: (payload: {
    branch_id: string;
    day_of_week: number;
    start_time_local: string;
    end_time_local: string;
    slot_duration_minutes: number;
    buffer_minutes: number;
    allowed_visit_types: VisitType[];
    effective_from: string;
    is_active: boolean;
  }) => Promise<void>;
}) {
  const [branchId, setBranchId] = useState(branches[0]?.id ?? "");
  const [dayOfWeek, setDayOfWeek] = useState(0);
  const [startTime, setStartTime] = useState("09:00");
  const [endTime, setEndTime] = useState("17:00");
  const [slotDuration, setSlotDuration] = useState("20");
  const [bufferMins, setBufferMins] = useState("5");
  const [effectiveFrom, setEffectiveFrom] = useState(() => toIsoDate(new Date()));
  const [visitTypes, setVisitTypes] = useState<VisitType[]>(["Video", "AudioOnly", "InPerson"]);

  const effectiveBranchId = branchId || branches[0]?.id || "";

  const toggleVisitType = (vt: VisitType) => {
    setVisitTypes((prev) =>
      prev.includes(vt) ? (prev.length > 1 ? prev.filter((x) => x !== vt) : prev) : [...prev, vt],
    );
  };

  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        if (!effectiveBranchId) return;
        await onSubmit({
          branch_id: effectiveBranchId,
          day_of_week: dayOfWeek,
          start_time_local: startTime.length === 5 ? `${startTime}:00` : startTime,
          end_time_local: endTime.length === 5 ? `${endTime}:00` : endTime,
          slot_duration_minutes: Number(slotDuration) || 20,
          buffer_minutes: Number(bufferMins) || 0,
          allowed_visit_types: visitTypes,
          effective_from: effectiveFrom,
          is_active: true,
        });
      }}
      style={{ display: "grid", gap: "0.75rem" }}
    >
      <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(180px, 1fr))", gap: "0.75rem" }}>
        <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
          <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Branch</span>
          <select
            className="m3-input"
            value={effectiveBranchId}
            onChange={(e) => setBranchId(e.target.value)}
            required
          >
            {branches.map((b) => (
              <option key={b.id} value={b.id}>
                {b.name} ({b.timezone})
              </option>
            ))}
          </select>
        </label>

        <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
          <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Day of Week</span>
          <select
            className="m3-input"
            value={dayOfWeek}
            onChange={(e) => setDayOfWeek(Number(e.target.value))}
          >
            {DAY_OF_WEEK_LABELS.map((label, idx) => (
              <option key={label} value={idx}>
                {label}
              </option>
            ))}
          </select>
        </label>

        <TextField label="Start Time (Local)" type="time" value={startTime} onChange={(e) => setStartTime(e.target.value)} required />
        <TextField label="End Time (Local)" type="time" value={endTime} onChange={(e) => setEndTime(e.target.value)} required />
        <TextField label="Slot Duration (min)" type="number" min={5} max={240} value={slotDuration} onChange={(e) => setSlotDuration(e.target.value)} required />
        <TextField label="Buffer (min)" type="number" min={0} max={60} value={bufferMins} onChange={(e) => setBufferMins(e.target.value)} required />
        <TextField label="Effective From" type="date" value={effectiveFrom} onChange={(e) => setEffectiveFrom(e.target.value)} required />
      </div>

      <div style={{ display: "flex", gap: "0.5rem", alignItems: "center", flexWrap: "wrap" }}>
        <span style={{ fontSize: "0.85rem", fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>
          Allowed Visit Types:
        </span>
        {ALL_VISIT_TYPES.map((vt) => (
          <Button
            key={vt}
            type="button"
            variant={visitTypes.includes(vt) ? "tonal" : "outlined"}
            onClick={() => toggleVisitType(vt)}
          >
            {visitTypes.includes(vt) ? `✓ ${vt}` : vt}
          </Button>
        ))}
      </div>

      <div>
        <Button type="submit" disabled={busy || !effectiveBranchId}>
          {busy ? "Saving..." : "Add Weekly Shift Template"}
        </Button>
      </div>
    </form>
  );
}

export function CreateScheduleOverrideForm({
  branches,
  busy,
  onSubmit,
}: {
  branches: BranchDto[];
  busy: boolean;
  onSubmit: (payload: {
    branch_id: string | null;
    override_date: string;
    start_time_local: string | null;
    end_time_local: string | null;
    is_available: boolean;
    reason: string | null;
  }) => Promise<void>;
}) {
  const [branchId, setBranchId] = useState<string>("");
  const [overrideDate, setOverrideDate] = useState(() => toIsoDate(new Date()));
  const [isAvailable, setIsAvailable] = useState(false);
  const [fullDay, setFullDay] = useState(true);
  const [startTime, setStartTime] = useState("10:00");
  const [endTime, setEndTime] = useState("14:00");
  const [reason, setReason] = useState("");

  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        await onSubmit({
          branch_id: branchId || null,
          override_date: overrideDate,
          start_time_local: fullDay ? null : startTime.length === 5 ? `${startTime}:00` : startTime,
          end_time_local: fullDay ? null : endTime.length === 5 ? `${endTime}:00` : endTime,
          is_available: isAvailable,
          reason: reason.trim() || null,
        });
        setReason("");
      }}
      style={{ display: "grid", gap: "0.75rem" }}
    >
      <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(180px, 1fr))", gap: "0.75rem" }}>
        <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
          <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Override Type</span>
          <select
            className="m3-input"
            value={isAvailable ? "extra" : "block"}
            onChange={(e) => setIsAvailable(e.target.value === "extra")}
          >
            <option value="block">Holiday / Leave Block (Unavailable)</option>
            <option value="extra">Extra Shift (Available)</option>
          </select>
        </label>

        <label style={{ display: "flex", flexDirection: "column", gap: "0.35rem", fontSize: "0.875rem" }}>
          <span style={{ fontWeight: 600, color: "var(--m3-on-surface-variant)" }}>Branch Scope</span>
          <select className="m3-input" value={branchId} onChange={(e) => setBranchId(e.target.value)}>
            <option value="">All Branches</option>
            {branches.map((b) => (
              <option key={b.id} value={b.id}>
                {b.name}
              </option>
            ))}
          </select>
        </label>

        <TextField label="Date" type="date" value={overrideDate} onChange={(e) => setOverrideDate(e.target.value)} required />
        <TextField label="Reason" placeholder="Annual leave / Conference / Weekend clinic" value={reason} onChange={(e) => setReason(e.target.value)} />
      </div>

      <div style={{ display: "flex", gap: "0.75rem", alignItems: "center", flexWrap: "wrap" }}>
        <label style={{ display: "flex", alignItems: "center", gap: "0.4rem", fontSize: "0.875rem" }}>
          <input type="checkbox" checked={fullDay} onChange={(e) => setFullDay(e.target.checked)} />
          Full-day override
        </label>
        {!fullDay && (
          <>
            <TextField label="Start Time" type="time" value={startTime} onChange={(e) => setStartTime(e.target.value)} required />
            <TextField label="End Time" type="time" value={endTime} onChange={(e) => setEndTime(e.target.value)} required />
          </>
        )}
      </div>

      <div>
        <Button type="submit" variant={isAvailable ? "filled" : "tonal"} disabled={busy}>
          {busy ? "Saving..." : isAvailable ? "Add Extra Shift" : "Block Date / Hours"}
        </Button>
      </div>
    </form>
  );
}
