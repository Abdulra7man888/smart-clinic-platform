//! EHR Clinical Domain DTOs & Pure Helpers for Triage, Vitals & Quarantined Attachments.

export type TriageSeverity = "Mild" | "Moderate" | "Severe" | "Critical";
export type VitalsSource = "PatientSelfReported" | "NurseVerified";
export type AttachmentCategory =
  | "LabReportPDF"
  | "ImagingDICOM"
  | "SymptomPhoto"
  | "ReferralLetter"
  | "Handout"
  | "ExternalRecord"
  | "DoctorLicense"
  | "DigitalSignature"
  | "Other";
export type AttachmentScanStatus = "PendingScan" | "Clean" | "Infected" | "ScanFailed";
export type OcrStatus = "NotApplicable" | "Pending" | "Completed" | "Failed";

export interface QuestionnaireFieldDef {
  id: string;
  label: string;
  label_ar?: string;
  type: "text" | "number" | "boolean" | "select";
  required?: boolean;
  options?: string[];
}

export interface TriageQuestionnaireDto {
  id: string;
  clinic_id: string | null;
  department_id: string | null;
  name: string;
  name_ar: string | null;
  version: number;
  questions_schema: QuestionnaireFieldDef[];
  is_active: boolean;
}

export interface TriageIntakeDto {
  id: string;
  appointment_id: string;
  encounter_id: string | null;
  patient_id: string;
  reviewed_by_staff_id: string | null;
  chief_complaint: string;
  symptom_severity: TriageSeverity;
  questionnaire_responses: Record<string, unknown>;
  ai_intake_summary: string | null;
  bp_systolic: number | null;
  bp_diastolic: number | null;
  heart_rate_bpm: number | null;
  temperature_c: number | null;
  respiratory_rate: number | null;
  spo2_percent: number | null;
  weight_kg: number | null;
  height_cm: number | null;
  vitals_source: VitalsSource;
  urgent_flag: boolean;
  urgent_notes: string | null;
  submitted_at: string;
  reviewed_at: string | null;
}

export interface VitalsDraft {
  bp_systolic: string;
  bp_diastolic: string;
  heart_rate_bpm: string;
  temperature_c: string;
  respiratory_rate: string;
  spo2_percent: string;
  weight_kg: string;
  height_cm: string;
}

export interface MedicalAttachmentDto {
  id: string;
  patient_id: string | null;
  doctor_id: string | null;
  video_session_id: string | null;
  encounter_id: string | null;
  category: AttachmentCategory;
  file_name: string;
  mime_type: string;
  file_size_bytes: number;
  ocr_status: OcrStatus;
  ocr_extracted_data: Record<string, unknown> | null;
  created_at: string;
  scan_status: AttachmentScanStatus;
  scanned_at: string | null;
}

export interface PresignAttachmentUploadResponse {
  attachment_id: string;
  storage_key: string;
  upload_url: string;
  expires_at: string;
  required_headers: Record<string, string>;
}

export interface PresignedDownloadResponse {
  download_url: string;
  expires_at: string;
  content_type: string | null;
}

export const EMPTY_VITALS_DRAFT: VitalsDraft = {
  bp_systolic: "",
  bp_diastolic: "",
  heart_rate_bpm: "",
  temperature_c: "",
  respiratory_rate: "",
  spo2_percent: "",
  weight_kg: "",
  height_cm: "",
};

export function triageToVitalsDraft(t: TriageIntakeDto | null): VitalsDraft {
  if (!t) return { ...EMPTY_VITALS_DRAFT };
  return {
    bp_systolic: t.bp_systolic != null ? String(t.bp_systolic) : "",
    bp_diastolic: t.bp_diastolic != null ? String(t.bp_diastolic) : "",
    heart_rate_bpm: t.heart_rate_bpm != null ? String(t.heart_rate_bpm) : "",
    temperature_c: t.temperature_c != null ? String(t.temperature_c) : "",
    respiratory_rate: t.respiratory_rate != null ? String(t.respiratory_rate) : "",
    spo2_percent: t.spo2_percent != null ? String(t.spo2_percent) : "",
    weight_kg: t.weight_kg != null ? String(t.weight_kg) : "",
    height_cm: t.height_cm != null ? String(t.height_cm) : "",
  };
}

export function parseOptionalInt(raw: string): number | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  const n = Number.parseInt(trimmed, 10);
  return Number.isFinite(n) ? n : null;
}

export function parseOptionalFloat(raw: string): number | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  const n = Number.parseFloat(trimmed);
  return Number.isFinite(n) ? n : null;
}

export function vitalsDraftToPayload(v: VitalsDraft) {
  return {
    bp_systolic: parseOptionalInt(v.bp_systolic),
    bp_diastolic: parseOptionalInt(v.bp_diastolic),
    heart_rate_bpm: parseOptionalInt(v.heart_rate_bpm),
    temperature_c: parseOptionalFloat(v.temperature_c),
    respiratory_rate: parseOptionalInt(v.respiratory_rate),
    spo2_percent: parseOptionalInt(v.spo2_percent),
    weight_kg: parseOptionalFloat(v.weight_kg),
    height_cm: parseOptionalFloat(v.height_cm),
  };
}

export function computeBmi(weightKg: number | null, heightCm: number | null): number | null {
  if (!weightKg || !heightCm || heightCm <= 0) return null;
  const heightM = heightCm / 100;
  return Math.round((weightKg / (heightM * heightM)) * 10) / 10;
}

/** Deterministic O(1) client-side red-flag preview mirroring clinic-domain::ehr_clinical::triage. */
export function evaluateVitalsRedFlags(v: VitalsDraft, severity: TriageSeverity): string[] {
  const alerts: string[] = [];
  if (severity === "Critical") alerts.push("Critical symptom severity");
  const sys = parseOptionalInt(v.bp_systolic);
  const dia = parseOptionalInt(v.bp_diastolic);
  const hr = parseOptionalInt(v.heart_rate_bpm);
  const temp = parseOptionalFloat(v.temperature_c);
  const rr = parseOptionalInt(v.respiratory_rate);
  const spo2 = parseOptionalInt(v.spo2_percent);

  if (sys != null && dia != null && sys <= dia) alerts.push("Systolic BP must exceed diastolic BP");
  if (spo2 != null && spo2 < 92) alerts.push(`Hypoxemia (SpO2 ${spo2}%)`);
  if (sys != null && sys >= 180) alerts.push(`Hypertensive crisis (SBP ${sys} mmHg)`);
  if (sys != null && sys < 85) alerts.push(`Hypotension (SBP ${sys} mmHg)`);
  if (hr != null && (hr >= 130 || hr <= 45)) alerts.push(`Abnormal heart rate (${hr} bpm)`);
  if (temp != null && temp >= 39.5) alerts.push(`High fever (${temp.toFixed(1)} °C)`);
  if (rr != null && rr >= 28) alerts.push(`Tachypnea (RR ${rr}/min)`);
  return alerts;
}

export function severityTone(sev: TriageSeverity): "neutral" | "success" | "warning" | "critical" {
  switch (sev) {
    case "Mild":
      return "success";
    case "Moderate":
      return "neutral";
    case "Severe":
      return "warning";
    case "Critical":
      return "critical";
  }
}

export function scanStatusTone(
  status: AttachmentScanStatus,
): "neutral" | "success" | "warning" | "critical" {
  switch (status) {
    case "Clean":
      return "success";
    case "PendingScan":
      return "warning";
    case "Infected":
    case "ScanFailed":
      return "critical";
  }
}

export function severityRank(sev: TriageSeverity): number {
  switch (sev) {
    case "Critical":
      return 3;
    case "Severe":
      return 2;
    case "Moderate":
      return 1;
    case "Mild":
      return 0;
  }
}
