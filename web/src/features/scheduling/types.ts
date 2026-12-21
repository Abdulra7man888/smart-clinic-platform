import type { BranchDto, DepartmentDto, RoomDto } from "@/features/identity-tenancy/types";

export type VisitType = "Video" | "AudioOnly" | "InPerson";
export type RoomStatus = "Available" | "Occupied" | "Cleaning" | "Maintenance";
export type AppointmentStatus =
  | "PendingPayment"
  | "Scheduled"
  | "CheckedIn"
  | "InProgress"
  | "Completed"
  | "Cancelled"
  | "NoShow";
export type BookingChannel =
  | "PatientPortal"
  | "ReceptionistPhone"
  | "WalkIn"
  | "DoctorFollowUp"
  | "WaitlistAutoFill";
export type WaitlistStatus = "Active" | "Notified" | "Booked" | "Expired" | "Cancelled";

export interface CursorPageMetaDto {
  limit: number;
  has_more: boolean;
  next_cursor: string | null;
}

export interface DoctorDiscoveryCardDto {
  id: string;
  full_name: string;
  full_name_ar: string | null;
  avatar_url: string | null;
  license_number: string;
  verification_status: string;
  years_of_experience: number;
  languages: string[];
  average_rating: number;
  review_count: number;
  starting_fee: number | null;
  currency: string;
  departments: DepartmentDto[];
  branches: BranchDto[];
}

export interface DoctorDetailDiscoveryDto extends DoctorDiscoveryCardDto {
  primary_clinic_id: string;
  license_issuing_authority: string;
  license_expires_at: string;
  bio: string | null;
  bio_ar: string | null;
  is_accepting_patients: boolean;
  is_available_now: boolean;
}

export interface ReviewDto {
  id: string;
  encounter_id: string;
  doctor_id: string;
  rating: number;
  comment: string | null;
  is_anonymous: boolean;
  is_published: boolean;
  patient_display_name: string | null;
  created_at: string;
}

export interface AvailableSlotDto {
  start_at: string;
  end_at: string;
  buffer_end_at: string;
  visit_types: VisitType[];
}

export interface AvailableSlotsResponseDto {
  doctor_id: string;
  branch_timezone: string;
  slots: AvailableSlotDto[];
}

export interface ScheduleTemplateDto {
  id: string;
  clinic_id: string;
  branch_id: string;
  doctor_id: string;
  day_of_week: number;
  start_time_local: string;
  end_time_local: string;
  slot_duration_minutes: number;
  buffer_minutes: number;
  allowed_visit_types: VisitType[];
  is_active: boolean;
  effective_from: string;
  effective_until: string | null;
}

export interface ScheduleOverrideDto {
  id: string;
  clinic_id: string;
  branch_id: string | null;
  doctor_id: string;
  override_date: string;
  start_time_local: string | null;
  end_time_local: string | null;
  is_available: boolean;
  reason: string | null;
}

export interface CancellationPolicyPreviewDto {
  is_free_cancellation: boolean;
  free_cancel_deadline_at: string;
  late_cancel_fee_percent: number;
  estimated_late_fee: number;
  estimated_refund: number;
  currency: string;
}

export interface AppointmentDto {
  id: string;
  clinic_id: string;
  branch_id: string;
  department_id: string | null;
  patient_id: string;
  doctor_id: string;
  room_id: string | null;
  parent_appointment_id: string | null;
  appointment_number: string;
  visit_type: VisitType;
  status: AppointmentStatus;
  scheduled_start_at: string;
  scheduled_end_at: string;
  buffer_end_at: string;
  payment_hold_expires_at: string | null;
  checked_in_at: string | null;
  checked_out_room_at: string | null;
  admitted_at: string | null;
  completed_at: string | null;
  cancelled_at: string | null;
  cancellation_reason: string | null;
  is_late_cancellation: boolean;
  no_show_marked_at: string | null;
  booking_channel: BookingChannel;
  patient_notes: string | null;
  cancellation_policy_preview: CancellationPolicyPreviewDto | null;
}

export interface InvoiceItemDto {
  id: string;
  service_pricing_id: string | null;
  item_type: string;
  cpt_code: string | null;
  description: string;
  description_ar: string | null;
  quantity: number;
  unit_price: number;
  vat_rate: number;
  vat_amount: number;
  line_total: number;
}

export interface InvoiceDto {
  id: string;
  clinic_id: string;
  branch_id: string | null;
  patient_id: string;
  appointment_id: string | null;
  invoice_type: string;
  invoice_number: string;
  idempotency_key: string;
  status: string;
  currency: string;
  subtotal_amount: number;
  discount_amount: number;
  taxable_amount: number;
  vat_rate_applied: number | null;
  vat_amount: number;
  total_amount: number;
  insurance_covered_amount: number;
  patient_responsibility_amount: number;
  amount_paid: number;
  amount_refunded: number;
  zatca_clearance_status: string;
  issued_at: string | null;
  paid_at: string | null;
  items: InvoiceItemDto[];
}

export interface AppointmentCheckoutResponseDto {
  appointment: AppointmentDto;
  invoice: InvoiceDto;
}

export interface AppointmentCancellationResultDto {
  appointment: AppointmentDto;
  is_late_cancellation: boolean;
  late_fee_amount: number;
  refund_amount: number;
}

export interface PaymentDto {
  id: string;
  clinic_id: string;
  invoice_id: string;
  patient_id: string;
  idempotency_key: string;
  payment_type: string;
  payment_method: string;
  gateway_provider: string | null;
  gateway_transaction_id: string | null;
  amount: number;
  currency: string;
  status: string;
  processed_at: string | null;
}

export interface ValidatePromoCodeResponseDto {
  valid: boolean;
  promo_code_id: string | null;
  discount_type: string | null;
  discount_amount: number;
  reason: string | null;
}

export interface WaitingRoomEntryDto {
  id: string;
  appointment_id: string;
  status: string;
  queue_position: number | null;
  estimated_wait_minutes: number | null;
  device_check_passed: boolean;
  joined_at: string;
}

export interface RoomBoardCardDto {
  room: RoomDto;
  current_appointment: AppointmentDto | null;
}

export interface RoomBoardResponseDto {
  rooms: RoomBoardCardDto[];
  checked_in_appointments: AppointmentDto[];
}

export interface MasterCalendarResponseDto {
  appointments: AppointmentDto[];
  rooms: RoomDto[];
}

export interface WaitlistEntryDto {
  id: string;
  clinic_id: string;
  branch_id: string;
  patient_id: string;
  doctor_id: string;
  preferred_visit_type: VisitType;
  preferred_date_from: string;
  preferred_date_to: string;
  preferred_time_window: string;
  status: WaitlistStatus;
  priority: number;
  notified_at: string | null;
  offer_expires_at: string | null;
  offered_slot_start_at: string | null;
  booked_appointment_id: string | null;
}

export const DAY_OF_WEEK_LABELS = [
  "Sunday",
  "Monday",
  "Tuesday",
  "Wednesday",
  "Thursday",
  "Friday",
  "Saturday",
] as const;

export function appointmentStatusTone(
  status: AppointmentStatus,
): "neutral" | "success" | "warning" | "critical" {
  switch (status) {
    case "Scheduled":
    case "Completed":
      return "success";
    case "PendingPayment":
    case "CheckedIn":
    case "InProgress":
      return "warning";
    case "Cancelled":
    case "NoShow":
      return "critical";
  }
}

export function roomStatusTone(
  status: string,
): "neutral" | "success" | "warning" | "critical" {
  switch (status) {
    case "Available":
      return "success";
    case "Occupied":
    case "Cleaning":
      return "warning";
    case "Maintenance":
      return "critical";
    default:
      return "neutral";
  }
}

export function waitlistStatusTone(
  status: WaitlistStatus,
): "neutral" | "success" | "warning" | "critical" {
  switch (status) {
    case "Booked":
      return "success";
    case "Notified":
    case "Active":
      return "warning";
    case "Expired":
    case "Cancelled":
      return "critical";
  }
}

export function toIsoDate(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

export function addDaysIso(baseDate: string, days: number): string {
  const dt = new Date(`${baseDate}T00:00:00Z`);
  dt.setUTCDate(dt.getUTCDate() + days);
  return dt.toISOString().slice(0, 10);
}

export function formatLocalDateTime(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString(undefined, {
    weekday: "short",
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function formatLocalTime(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
}

export function newIdempotencyKey(prefix: string): string {
  const rand =
    typeof crypto !== "undefined" && "randomUUID" in crypto
      ? crypto.randomUUID()
      : `${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
  return `${prefix}-${rand}`;
}
