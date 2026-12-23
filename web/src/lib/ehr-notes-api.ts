/**
 * Encounters, Clinical Notes, Amendments, Diagnoses, Care Plans & Referrals API contracts
 * aligned 1:1 with `api/openapi.yaml` (`SCR-021`, `SCR-032`, `SCR-036`, `SCR-043`).
 */

import type { DiagnosisDto, EncounterDetailDto } from "./clinical-api";

export type AmendmentSection = "Subjective" | "Objective" | "Assessment" | "Plan" | "General";

export interface NoteAmendmentDto {
  id: string;
  clinical_note_id: string;
  author_doctor_id: string;
  amendment_sequence: number;
  section_amended: AmendmentSection;
  reason: string;
  amendment_text: string;
  signature_hash: string;
  signed_at: string;
}

export interface NoteAmendmentInputDto {
  section_amended: AmendmentSection;
  reason: string;
  amendment_text: string;
}

export interface ClinicalNoteDto {
  id: string;
  encounter_id: string;
  patient_id: string;
  author_doctor_id: string;
  template_id: string | null;
  ai_transcript_id: string | null;
  note_type: string;
  subjective: string | null;
  objective: string | null;
  assessment: string | null;
  plan: string | null;
  structured_fields: Record<string, unknown>;
  ai_draft_applied: boolean;
  is_signed: boolean;
  signed_at: string | null;
  signed_by_doctor_id: string | null;
  signature_hash: string | null;
  content_sha256: string | null;
  amendments: NoteAmendmentDto[];
}

export interface ClinicalNoteInputDto {
  template_id?: string | null;
  ai_transcript_id?: string | null;
  note_type?: string;
  subjective?: string | null;
  objective?: string | null;
  assessment?: string | null;
  plan?: string | null;
  structured_fields?: Record<string, unknown>;
  ai_draft_applied?: boolean;
}

export interface DiagnosisInputDto {
  icd10_code: string;
  icd10_description: string;
  diagnosis_type?: "Primary" | "Secondary" | "Differential" | "RuleOut";
  clinical_status?: "Active" | "Resolved" | "Chronic";
  onset_date?: string | null;
  notes?: string | null;
}

export type CarePlanStatus = "Active" | "Completed" | "Discontinued";
export type CarePlanTaskType =
  | "NurseOutreach"
  | "MedicationReminder"
  | "VitalCheck"
  | "FollowUpBooking";
export type CarePlanTaskStatus = "Pending" | "InProgress" | "Completed" | "Skipped";

export interface CarePlanTaskDto {
  id: string;
  care_plan_id: string;
  patient_id: string;
  assigned_staff_id: string | null;
  task_type: CarePlanTaskType;
  title: string;
  instructions: string | null;
  due_at: string;
  status: CarePlanTaskStatus;
  completed_at: string | null;
  outcome_notes: string | null;
}

export interface CarePlanDto {
  id: string;
  encounter_id: string;
  patient_id: string;
  doctor_id: string;
  assigned_nurse_staff_id: string | null;
  title: string;
  goals: Array<Record<string, unknown>>;
  lifestyle_instructions: string | null;
  medication_adherence_schedule: Array<Record<string, unknown>>;
  education_handouts: Array<Record<string, unknown>>;
  follow_up_due_date: string | null;
  status: CarePlanStatus;
  tasks: CarePlanTaskDto[];
}

export interface CarePlanInputDto {
  assigned_nurse_staff_id?: string | null;
  title: string;
  goals: Array<Record<string, unknown>>;
  lifestyle_instructions?: string | null;
  medication_adherence_schedule?: Array<Record<string, unknown>>;
  education_handouts?: Array<Record<string, unknown>>;
  follow_up_due_date?: string | null;
  status?: CarePlanStatus;
}

export interface ReferralDto {
  id: string;
  encounter_id: string;
  patient_id: string;
  referring_doctor_id: string;
  referral_type: "Internal" | "External";
  target_department_id: string | null;
  target_doctor_id: string | null;
  external_specialist_name: string | null;
  external_facility_name: string | null;
  urgency: "Routine" | "Urgent" | "Emergency";
  clinical_summary: string;
  reason_for_referral: string;
  status: string;
}

export interface ReferralInputDto {
  referral_type: "Internal" | "External";
  target_department_id?: string | null;
  target_doctor_id?: string | null;
  external_specialist_name?: string | null;
  external_facility_name?: string | null;
  external_contact_info?: string | null;
  urgency: "Routine" | "Urgent" | "Emergency";
  clinical_summary: string;
  reason_for_referral: string;
}

export interface EncounterDetailFullDto extends EncounterDetailDto {
  clinical_notes: ClinicalNoteDto[];
  diagnoses: DiagnosisDto[];
  referrals: ReferralDto[];
  care_plan: CarePlanDto | null;
}
