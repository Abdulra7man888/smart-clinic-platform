"use client";

import React from "react";
import { Banner, StatusBadge, TextField } from "@/ui/primitives";
import {
  computeBmi,
  evaluateVitalsRedFlags,
  parseOptionalFloat,
  type TriageSeverity,
  type VitalsDraft,
} from "./types";

interface VitalsFieldsProps {
  value: VitalsDraft;
  severity: TriageSeverity;
  onChange: (next: VitalsDraft) => void;
  disabled?: boolean;
  labels: {
    bpSystolic: string;
    bpDiastolic: string;
    heartRate: string;
    temperature: string;
    respRate: string;
    spo2: string;
    weight: string;
    height: string;
    bmiLabel: string;
    redFlagPrefix: string;
  };
}

export function VitalsFields({ value, severity, onChange, disabled, labels }: VitalsFieldsProps) {
  const update = (key: keyof VitalsDraft) => (e: React.ChangeEvent<HTMLInputElement>) =>
    onChange({ ...value, [key]: e.target.value });

  const bmi = computeBmi(parseOptionalFloat(value.weight_kg), parseOptionalFloat(value.height_cm));
  const alerts = evaluateVitalsRedFlags(value, severity);

  return (
    <div style={{ display: "grid", gap: "0.85rem" }}>
      <div
        style={{
          display: "grid",
          gridTemplateColumns: "repeat(auto-fit, minmax(150px, 1fr))",
          gap: "0.75rem",
        }}
      >
        <TextField
          label={labels.bpSystolic}
          type="number"
          min={40}
          max={300}
          placeholder="120"
          value={value.bp_systolic}
          onChange={update("bp_systolic")}
          disabled={disabled}
        />
        <TextField
          label={labels.bpDiastolic}
          type="number"
          min={20}
          max={200}
          placeholder="80"
          value={value.bp_diastolic}
          onChange={update("bp_diastolic")}
          disabled={disabled}
        />
        <TextField
          label={labels.heartRate}
          type="number"
          min={20}
          max={260}
          placeholder="72"
          value={value.heart_rate_bpm}
          onChange={update("heart_rate_bpm")}
          disabled={disabled}
        />
        <TextField
          label={labels.temperature}
          type="number"
          step="0.1"
          min={30}
          max={45}
          placeholder="36.8"
          value={value.temperature_c}
          onChange={update("temperature_c")}
          disabled={disabled}
        />
        <TextField
          label={labels.respRate}
          type="number"
          min={4}
          max={80}
          placeholder="16"
          value={value.respiratory_rate}
          onChange={update("respiratory_rate")}
          disabled={disabled}
        />
        <TextField
          label={labels.spo2}
          type="number"
          min={40}
          max={100}
          placeholder="98"
          value={value.spo2_percent}
          onChange={update("spo2_percent")}
          disabled={disabled}
        />
        <TextField
          label={labels.weight}
          type="number"
          step="0.1"
          min={0.5}
          max={500}
          placeholder="74.5"
          value={value.weight_kg}
          onChange={update("weight_kg")}
          disabled={disabled}
        />
        <TextField
          label={labels.height}
          type="number"
          step="0.5"
          min={20}
          max={280}
          placeholder="172"
          value={value.height_cm}
          onChange={update("height_cm")}
          disabled={disabled}
        />
      </div>

      {bmi != null && (
        <div style={{ display: "flex", alignItems: "center", gap: "0.5rem" }}>
          <StatusBadge
            label={`${labels.bmiLabel}: ${bmi.toFixed(1)} kg/m²`}
            tone={bmi >= 30 || bmi < 18.5 ? "warning" : "neutral"}
          />
        </div>
      )}

      {alerts.length > 0 && (
        <Banner tone="critical">
          <strong>{labels.redFlagPrefix}:</strong> {alerts.join(" · ")}
        </Banner>
      )}
    </div>
  );
}
