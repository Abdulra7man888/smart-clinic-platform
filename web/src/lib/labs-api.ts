/**
 * Lab & Imaging Orders, Structured Biomarker Results, and External Lab Upload DTOs
 * aligned 1:1 with `api/openapi.yaml` (`SCR-023`, `SCR-034`).
 */

export type LabOrderCategory = "Laboratory" | "Imaging" | "Pathology";
export type LabOrderPriority = "Routine" | "Urgent" | "Emergency";
export type LabOrderStatus =
  | "Ordered"
  | "SampleCollected"
  | "ResultReceived"
  | "ReviewedByDoctor"
  | "Cancelled";
export type LabAbnormalFlag =
  | "Normal"
  | "Low"
  | "High"
  | "CriticalLow"
  | "CriticalHigh"
  | "Abnormal";

export interface LabOrderDto {
  id: string;
  encounter_id: string;
  patient_id: string;
  doctor_id: string;
  order_number: string;
  order_category: LabOrderCategory;
  test_code: string;
  test_name: string;
  priority: LabOrderPriority;
  status: LabOrderStatus;
  clinical_indication: string | null;
  fasting_required: boolean;
  external_lab_name: string | null;
  sample_collected_at: string | null;
  result_received_at: string | null;
  reviewed_at: string | null;
  has_abnormal_results: boolean;
}

export interface LabResultDto {
  id: string;
  lab_order_id: string;
  attachment_id: string | null;
  biomarker_code: string | null;
  biomarker_name: string;
  value_numeric: number | null;
  value_text: string | null;
  unit: string | null;
  reference_range_low: number | null;
  reference_range_high: number | null;
  reference_range_text: string | null;
  abnormal_flag: LabAbnormalFlag;
  is_abnormal: boolean;
  extracted_by_ai_ocr: boolean;
  ocr_confidence: number | null;
  observed_at: string;
}

export interface IngestLabResultsResponseDto {
  lab_order: LabOrderDto;
  results: LabResultDto[];
}

export interface PresignAttachmentUploadResponseDto {
  attachment_id: string;
  storage_key: string;
  upload_url: string;
  expires_at: string;
  required_headers: Record<string, string>;
}

export interface MedicalAttachmentDto {
  id: string;
  patient_id: string | null;
  file_name: string;
  mime_type: string;
  file_size_bytes: number;
  scan_status: "PendingScan" | "Clean" | "Infected" | "ScanFailed";
  ocr_status: "NotApplicable" | "Pending" | "Completed" | "Failed";
  created_at: string;
}

/** Computes clean visual scale bounds for `M3RangeBar` from numeric value & healthy limits. */
export function computeRangeBounds(
  value: number,
  safeMin: number,
  safeMax: number,
): { min: number; max: number } {
  const span = Math.max(safeMax - safeMin, Math.abs(safeMax) * 0.25, 1);
  const pad = span * 0.35;
  const rawMin = Math.min(value, safeMin) - pad;
  const min = safeMin >= 0 && value >= 0 ? Math.max(0, Number(rawMin.toFixed(1))) : Number(rawMin.toFixed(1));
  const max = Number((Math.max(value, safeMax) + pad).toFixed(1));
  return { min, max: max > min ? max : min + 1 };
}
