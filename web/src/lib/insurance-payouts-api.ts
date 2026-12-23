import type { HybridPageMetaDto } from "./billing-api";

export interface InsurancePolicyDto {
  id: string;
  patient_id: string;
  insurer_name: string;
  insurer_code: string | null;
  policy_number_masked: string | null;
  member_id_masked: string | null;
  plan_tier: string | null;
  copay_amount: number | null;
  copay_percent: number | null;
  annual_deductible: number | null;
  deductible_met: number;
  coverage_start_date: string;
  coverage_end_date: string;
  eligibility_status: "Unverified" | "Eligible" | "Ineligible" | "Expired";
  eligibility_verified_at: string | null;
  is_primary: boolean;
  is_active: boolean;
}

export interface InsurancePolicyListResponseDto {
  data: InsurancePolicyDto[];
  meta: HybridPageMetaDto;
}

export interface InsuranceClaimDto {
  id: string;
  clinic_id: string;
  invoice_id: string;
  insurance_policy_id: string;
  patient_id: string;
  claim_number: string;
  external_claim_ref: string | null;
  cpt_codes: string[];
  icd10_codes: string[];
  claimed_amount: number;
  approved_amount: number | null;
  patient_balance_transferred: number;
  status: "Submitted" | "Approved" | "Denied" | "Appealed";
  denial_reason_code: string | null;
  denial_reason_text: string | null;
  appeal_notes: string | null;
  appealed_at: string | null;
  submitted_at: string;
  adjudicated_at: string | null;
}

export interface InsuranceClaimListResponseDto {
  data: InsuranceClaimDto[];
  meta: HybridPageMetaDto;
}

export interface VatLedgerReportDto {
  period_start: string;
  period_end: string;
  currency: string;
  exempt_healthcare_total: number;
  taxable_15_subtotal: number;
  vat_15_collected: number;
  credit_notes_total: number;
  net_vat_payable: number;
  zatca_cleared_count: number;
  zatca_pending_count: number;
  zatca_rejected_count: number;
}

export interface DoctorPayoutDto {
  id: string;
  clinic_id: string;
  doctor_id: string;
  payout_batch_number: string;
  period_start_date: string;
  period_end_date: string;
  completed_encounters_count: number;
  gross_consultation_revenue: number;
  commission_rate_percent: number;
  clinic_share_amount: number;
  doctor_net_payout: number;
  currency: string;
  status: "Draft" | "PendingApproval" | "Approved" | "Transferred" | "Failed";
  approved_at: string | null;
  transferred_at: string | null;
  bank_transfer_reference: string | null;
}

export interface DoctorPayoutListResponseDto {
  data: DoctorPayoutDto[];
  meta: HybridPageMetaDto;
}

export interface DoctorOwnPayoutsResponseDto {
  compensation_model: "Salaried" | "Commission" | "Hybrid";
  salaried_excluded: boolean;
  data: DoctorPayoutDto[];
}

export interface DoctorActivitySummaryDto {
  month: string;
  compensation_model: "Salaried" | "Commission" | "Hybrid";
  completed_encounters_count: number;
  video_count: number;
  in_person_count: number;
  async_count: number;
  average_rating: number;
}

export function currentMonthRange(): { month: string; start: string; end: string } {
  const now = new Date();
  const y = now.getUTCFullYear();
  const m = String(now.getUTCMonth() + 1).padStart(2, "0");
  const lastDay = new Date(Date.UTC(y, now.getUTCMonth() + 1, 0)).getUTCDate();
  return {
    month: `${y}-${m}`,
    start: `${y}-${m}-01`,
    end: `${y}-${m}-${String(lastDay).padStart(2, "0")}`,
  };
}
