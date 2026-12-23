import type { HybridPageMetaDto } from "./billing-api";
import type { PrivacyRequestDto } from "./engagement-privacy-api";

export interface AdminKpisDto {
  completed_visits: number;
  no_show_rate_percent: number;
  total_revenue: number;
  currency: string;
  average_wait_minutes: number;
  active_branches_count: number;
  pending_doctor_verifications: number;
  pending_break_glass_reviews: number;
}

export interface AuditLogDto {
  id: string;
  created_at: string;
  clinic_id: string | null;
  actor_user_id: string | null;
  actor_role: string;
  action: string;
  severity: "Info" | "Warning" | "High" | "Critical";
  target_entity_type: string;
  target_entity_id: string | null;
  patient_id: string | null;
  ip_address: string | null;
  request_id: string | null;
  http_method: string | null;
  http_path: string | null;
  outcome: "Success" | "Denied" | "Failure";
  metadata: Record<string, unknown>;
}

export interface AuditLogListResponseDto {
  data: AuditLogDto[];
  meta: HybridPageMetaDto;
}

export interface BreakGlassEventDto {
  id: string;
  clinic_id: string;
  clinician_user_id: string;
  patient_id: string;
  audit_log_id: string;
  audit_log_created_at: string;
  clinical_justification: string;
  granted_at: string;
  expires_at: string;
  revoked_early_at: string | null;
  admin_review_status: "PendingReview" | "ReviewedApproved" | "FlaggedViolation";
  reviewed_by_admin_user_id: string | null;
  reviewed_at: string | null;
  admin_review_notes: string | null;
  access_scope: "ReadOnlyEHR";
}

export interface BreakGlassEventListResponseDto {
  data: BreakGlassEventDto[];
  meta: {
    limit: number;
    has_more: boolean;
    next_cursor: string | null;
  };
}

export interface BreakGlassEventDetailDto {
  event: BreakGlassEventDto;
  trigger_audit_log: AuditLogDto;
  session_phi_reads: AuditLogDto[];
}

export interface AdminPrivacyRequestListResponseDto {
  data: PrivacyRequestDto[];
  meta: HybridPageMetaDto;
}
