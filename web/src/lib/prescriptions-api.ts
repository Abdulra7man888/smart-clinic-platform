/**
 * E-Prescriptions, Clinical Decision Support (CDS), Signed PDF/QR & Pharmacy Fulfillment DTOs
 * aligned 1:1 with `api/openapi.yaml` (`SCR-005`, `SCR-022`, `SCR-033`).
 */

export type CdsAlertType = "DrugAllergy" | "DrugDrugInteraction" | "DuplicateTherapy";
export type CdsSeverity = "Mild" | "Moderate" | "Severe" | "LifeThreatening";
export type PrescriptionStatus = "Draft" | "Signed" | "Dispensed" | "Revoked";

export interface CdsAlertDto {
  alert_type: CdsAlertType;
  severity: CdsSeverity;
  formulary_drug_id: string;
  conflicting_allergen_or_drug: string;
  message: string;
  requires_override_justification: boolean;
}

export interface CdsCheckResponseDto {
  has_high_severity_alerts: boolean;
  alerts: CdsAlertDto[];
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
  cds_alerts_detected: CdsAlertDto[];
  cds_override_reason: string | null;
}

export interface PrescriptionDto {
  id: string;
  encounter_id: string;
  patient_id: string;
  doctor_id: string;
  replaces_prescription_id: string | null;
  prescription_number: string;
  status: PrescriptionStatus;
  qr_verification_hash: string | null;
  signed_at: string | null;
  expires_at: string | null;
  selected_pharmacy_name: string | null;
  dispensed_at: string | null;
  revoked_at: string | null;
  revocation_reason: string | null;
  cds_override_logged: boolean;
  cds_override_reason: string | null;
  items: PrescriptionItemDto[];
}

export interface RevokePrescriptionResponseDto {
  revoked_prescription: PrescriptionDto;
  replacement_draft: PrescriptionDto | null;
}

export interface PresignedDownloadResponseDto {
  download_url: string;
  expires_at: string;
  content_type?: string | null;
}

export interface PublicPrescriptionVerificationDto {
  prescription_number: string;
  status: PrescriptionStatus;
  signed_at: string | null;
  expires_at: string | null;
  dispensed_at: string | null;
  revoked_at: string | null;
  revocation_reason: string | null;
  clinic_name: string;
  doctor_full_name: string;
  doctor_license: string;
  patient_initials: string;
  item_count: number;
}
