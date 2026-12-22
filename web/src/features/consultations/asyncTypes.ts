import type { PatientSummaryDto } from "./types";

export type TriageSeverity = "Mild" | "Moderate" | "Severe" | "Critical";

export type AsyncConsultationStatus =
  | "Submitted"
  | "UnderReview"
  | "AwaitingPatientInfo"
  | "Responded"
  | "Completed"
  | "Cancelled";

export type AsyncRespondStatus = "AwaitingPatientInfo" | "Responded" | "Completed";

export interface AsyncConsultationDto {
  id: string;
  clinic_id: string;
  branch_id: string;
  department_id: string | null;
  patient_id: string;
  doctor_id: string;
  consultation_number: string;
  status: AsyncConsultationStatus;
  chief_complaint: string;
  symptom_description: string;
  symptom_duration: string | null;
  severity: TriageSeverity;
  doctor_response: string | null;
  responded_at: string | null;
  sla_due_at: string | null;
  submitted_at: string;
  completed_at: string | null;
}

export interface CursorPageMetaDto {
  limit: number;
  has_more: boolean;
  next_cursor: string | null;
}

export interface FollowUpThreadSummaryDto {
  encounter_id: string;
  patient: PatientSummaryDto;
  unread_count: number;
  remaining_patient_messages: number;
  expires_at: string | null;
  last_message_at: string | null;
}

export interface FollowUpMessageDto {
  id: string;
  encounter_id: string;
  sender_user_id: string;
  sender_role: "Patient" | "Doctor" | "Nurse" | "Receptionist" | "BillingSpecialist" | "Admin";
  body: string;
  attachment_download_url: string | null;
  read_at: string | null;
  sent_at: string;
}

export interface FollowUpMessagesResponseDto {
  data: FollowUpMessageDto[];
  remaining_patient_messages: number;
  expires_at: string | null;
  meta: CursorPageMetaDto;
}

export function asyncStatusLabel(
  status: AsyncConsultationStatus,
  locale: "en" | "ar",
): string {
  const map: Record<AsyncConsultationStatus, [string, string]> = {
    Submitted: ["Submitted", "تم الإرسال"],
    UnderReview: ["Under Review", "قيد المراجعة"],
    AwaitingPatientInfo: ["Needs Details", "بانتظار توضيح"],
    Responded: ["Doctor Replied", "تم رد الطبيب"],
    Completed: ["Completed", "مكتملة"],
    Cancelled: ["Cancelled", "ملغاة"],
  };
  const pair = map[status] ?? [status, status];
  return locale === "ar" ? pair[1] : pair[0];
}

export function asyncStatusBadgeTone(
  status: AsyncConsultationStatus,
): "primary" | "success" | "warning" | "error" | "neutral" {
  switch (status) {
    case "Completed":
      return "success";
    case "Responded":
      return "primary";
    case "AwaitingPatientInfo":
    case "Submitted":
    case "UnderReview":
      return "warning";
    case "Cancelled":
      return "error";
  }
}

export function severityLabel(severity: TriageSeverity, locale: "en" | "ar"): string {
  const map: Record<TriageSeverity, [string, string]> = {
    Mild: ["Mild", "خفيفة"],
    Moderate: ["Moderate", "متوسطة"],
    Severe: ["Severe", "شديدة"],
    Critical: ["Urgent", "عاجلة"],
  };
  const pair = map[severity] ?? [severity, severity];
  return locale === "ar" ? pair[1] : pair[0];
}

export function formatRelativeDeadline(
  iso: string | null,
  locale: "en" | "ar",
): string {
  if (!iso) return locale === "ar" ? "غير محدد" : "Not set";
  const diffMs = new Date(iso).getTime() - Date.now();
  if (Number.isNaN(diffMs)) return iso;
  if (diffMs <= 0) {
    return locale === "ar" ? "منتهي" : "Expired";
  }
  const mins = Math.round(diffMs / 60_000);
  if (mins < 60) {
    return locale === "ar" ? `خلال ${mins} دقيقة` : `in ${mins}m`;
  }
  const hours = Math.round(mins / 60);
  if (hours < 48) {
    return locale === "ar" ? `خلال ${hours} ساعة` : `in ${hours}h`;
  }
  const days = Math.round(hours / 24);
  return locale === "ar" ? `خلال ${days} أيام` : `in ${days}d`;
}

export function canCancelAsyncConsultation(status: AsyncConsultationStatus): boolean {
  return (
    status === "Submitted" ||
    status === "UnderReview" ||
    status === "AwaitingPatientInfo"
  );
}
