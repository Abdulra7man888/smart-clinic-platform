/**
 * Clinical Catalogs, Allergies & Longitudinal EHR Chart API contracts
 * aligned 1:1 with `api/openapi.yaml` (`SCR-059`, `SCR-020`, `SCR-037B`).
 */

import type { CursorPageMeta, PatientProfileDto } from "@/features/identity-tenancy/types";

export interface FormularyDrugDto {
  id: string;
  clinic_id: string | null;
  generic_name: string;
  brand_name: string | null;
  brand_name_ar: string | null;
  active_ingredients: string[];
  rxnorm_code: string | null;
  atc_code: string | null;
  sfda_code: string | null;
  strength: string;
  dosage_form: string;
  route: string;
  drug_class: string | null;
  allergy_cross_reactivity_classes: string[];
  is_controlled_substance: boolean;
  is_active: boolean;
}

export interface FormularyDrugInputDto {
  generic_name: string;
  brand_name?: string | null;
  brand_name_ar?: string | null;
  active_ingredients?: string[];
  rxnorm_code?: string | null;
  atc_code?: string | null;
  sfda_code?: string | null;
  strength: string;
  dosage_form: string;
  route?: string;
  drug_class?: string | null;
  allergy_cross_reactivity_classes?: string[];
  interaction_codes?: Array<Record<string, unknown>>;
  is_controlled_substance?: boolean;
  is_active?: boolean;
}

export interface ClinicalNoteTemplateDto {
  id: string;
  clinic_id: string | null;
  department_id: string | null;
  name: string;
  name_ar: string | null;
  specialty_code: string | null;
  template_schema: Record<string, unknown>;
  default_soap_sections: Record<string, unknown>;
  is_active: boolean;
}

export interface ClinicalNoteTemplateInputDto {
  department_id?: string | null;
  name: string;
  name_ar?: string | null;
  specialty_code?: string | null;
  template_schema?: Record<string, unknown>;
  default_soap_sections?: Record<string, unknown>;
  is_active?: boolean;
}

export interface TriageQuestionnaireDto {
  id: string;
  clinic_id: string | null;
  department_id: string | null;
  name: string;
  name_ar: string | null;
  version: number;
  questions_schema: Array<Record<string, unknown>>;
  is_active: boolean;
}

export interface TriageQuestionnaireInputDto {
  department_id?: string | null;
  name: string;
  name_ar?: string | null;
  questions_schema: Array<Record<string, unknown>>;
  is_active?: boolean;
}

export type AllergenType = "Drug" | "Food" | "Environmental" | "Latex" | "Other";
export type AllergySeverity = "Mild" | "Moderate" | "Severe" | "LifeThreatening";
export type AllergyStatus = "Active" | "Inactive" | "Refuted";

export interface AllergyDto {
  id: string;
  patient_id: string;
  allergen_name: string;
  allergen_type: AllergenType;
  rxnorm_or_atc_code: string | null;
  reaction: string;
  severity: AllergySeverity;
  status: AllergyStatus;
  onset_date: string | null;
  verified_by_doctor_id: string | null;
}

export interface AllergyInputDto {
  allergen_name: string;
  allergen_type: AllergenType;
  rxnorm_or_atc_code?: string | null;
  reaction: string;
  severity: AllergySeverity;
  status?: AllergyStatus;
  onset_date?: string | null;
}

export interface BreakGlassBannerDto {
  break_glass_event_id: string;
  granted_at: string;
  expires_at: string;
  clinical_justification: string;
}

export interface DiagnosisDto {
  id: string;
  encounter_id: string;
  icd10_code: string;
  icd10_description: string;
  diagnosis_type: string;
  clinical_status: string;
  onset_date: string | null;
  notes: string | null;
}

export interface PrescriptionItemDto {
  id: string;
  prescription_id: string;
  formulary_drug_id: string;
  drug_name_snapshot: string;
  strength_snapshot: string;
  dosage_form_snapshot: string;
  dosage_instruction: string;
  frequency: string;
  duration_days: number;
  quantity: number;
  refills_allowed: number;
  special_instructions: string | null;
}

export interface PrescriptionDto {
  id: string;
  encounter_id: string;
  patient_id: string;
  doctor_id: string;
  prescription_number: string;
  status: string;
  signed_at: string | null;
  expires_at: string | null;
  selected_pharmacy_name: string | null;
  items: PrescriptionItemDto[];
}

export interface LabOrderDto {
  id: string;
  encounter_id: string;
  patient_id: string;
  doctor_id: string;
  order_number: string;
  order_category: string;
  test_code: string;
  test_name: string;
  priority: string;
  status: string;
  clinical_indication: string | null;
  fasting_required: boolean;
  external_lab_name: string | null;
  has_abnormal_results: boolean;
}

export interface MedicalAttachmentDto {
  id: string;
  category: string;
  file_name: string;
  mime_type: string;
  file_size_bytes: number;
  ocr_status: string;
  scan_status: string;
  created_at: string;
}

export interface EncounterDetailDto {
  id: string;
  clinic_id: string;
  branch_id: string;
  patient_id: string;
  doctor_id: string;
  encounter_number: string;
  encounter_type: string;
  status: string;
  started_at: string;
  ended_at: string | null;
  diagnoses: DiagnosisDto[];
  prescriptions: PrescriptionDto[];
  lab_orders: LabOrderDto[];
}

export interface PatientLongitudinalChartDto {
  patient: PatientProfileDto;
  allergies: AllergyDto[];
  encounters: EncounterDetailDto[];
  active_prescriptions: PrescriptionDto[];
  recent_lab_orders: LabOrderDto[];
  attachments: MedicalAttachmentDto[];
  is_read_only: boolean;
  break_glass_banner: BreakGlassBannerDto | null;
}

export type TimelineItemType = "Encounter" | "Diagnosis" | "Allergy" | "Referral" | "Attachment";

export interface PatientTimelineItemDto {
  item_type: TimelineItemType;
  occurred_at: string;
  entity_id: string;
  summary: string;
  payload: Record<string, unknown>;
}

export interface PatientTimelineResponseDto {
  data: PatientTimelineItemDto[];
  meta: CursorPageMeta;
}

export function formatRemainingCountdown(expiresAtIso: string, nowMs: number): string {
  const diffSec = Math.max(0, Math.floor((new Date(expiresAtIso).getTime() - nowMs) / 1000));
  const mins = Math.floor(diffSec / 60);
  const secs = diffSec % 60;
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}

export function formatClinicalDate(iso: string, locale: "en" | "ar"): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return new Intl.DateTimeFormat(locale === "ar" ? "ar-SA" : "en-US", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(d);
}
