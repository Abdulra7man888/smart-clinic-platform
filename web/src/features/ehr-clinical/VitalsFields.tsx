"use client";
/** SCR-015 & SCR-042 vitals editor — M3 rebuild matching VitalsDraft & existing tests. */
import { M3Chip, M3SafetyBanner, M3TextField } from "@/components/m3";
import {
  computeBmi,
  evaluateVitalsRedFlags,
  parseOptionalFloat,
  type TriageSeverity,
  type VitalsDraft,
} from "./types";

export interface VitalsFieldLabels {
  bpSystolic?: string;
  bpDiastolic?: string;
  heartRate?: string;
  temperature?: string;
  respRate?: string;
  spo2?: string;
  weight?: string;
  height?: string;
  bmiLabel?: string;
  redFlagPrefix?: string;
}

export interface VitalsFieldsProps {
  value: VitalsDraft;
  severity?: TriageSeverity;
  onChange: (value: VitalsDraft) => void;
  disabled?: boolean;
  labels?: VitalsFieldLabels;
}

const FIELDS: Array<[keyof VitalsDraft, keyof VitalsFieldLabels, string, string]> = [
  ["bp_systolic", "bpSystolic", "Systolic BP (mmHg)", "120"],
  ["bp_diastolic", "bpDiastolic", "Diastolic BP (mmHg)", "80"],
  ["heart_rate_bpm", "heartRate", "Heart Rate (bpm)", "72"],
  ["temperature_c", "temperature", "Temperature (°C)", "37.0"],
  ["respiratory_rate", "respRate", "Resp Rate (/min)", "16"],
  ["spo2_percent", "spo2", "SpO₂ (%)", "98"],
  ["weight_kg", "weight", "Weight (kg)", "70"],
  ["height_cm", "height", "Height (cm)", "170"],
];

export function VitalsFields({
  value,
  severity = "Moderate",
  onChange,
  disabled,
  labels,
}: VitalsFieldsProps) {
  const flags = evaluateVitalsRedFlags(value, severity);
  const bmi = computeBmi(parseOptionalFloat(value.weight_kg), parseOptionalFloat(value.height_cm));
  const set = (k: keyof VitalsDraft, v: string) => onChange({ ...value, [k]: v });

  return (
    <div className="flex flex-col gap-4">
      <div className="grid min-w-0 grid-cols-1 gap-3 @min-[360px]:grid-cols-2 @min-[640px]:grid-cols-4">
        {FIELDS.map(([key, labelKey, fallbackLabel, ph]) => (
          <M3TextField
            key={key}
            label={labels?.[labelKey] ?? fallbackLabel}
            placeholder={ph}
            inputMode="decimal"
            disabled={disabled}
            value={value[key] ?? ""}
            onChange={(e) => set(key, e.target.value)}
          />
        ))}
      </div>
      {bmi !== null && (
        <div>
          <M3Chip variant="info" icon="monitor_heart">
            {`${labels?.bmiLabel ?? "BMI"}: ${bmi.toFixed(1)}`}
          </M3Chip>
        </div>
      )}
      {flags.length > 0 && (
        <M3SafetyBanner
          variant="warning"
          title={labels?.redFlagPrefix ?? "Clinical Red-Flag Alert"}
          description={flags.join(" · ")}
        />
      )}
    </div>
  );
}

export default VitalsFields;
