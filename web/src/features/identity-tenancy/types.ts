export interface ClinicDto {
  id: string;
  name: string;
  name_ar: string;
  slug: string;
  logo_url: string | null;
  primary_color: string;
  tax_registration_number: string | null;
  commercial_registration_number: string | null;
  default_currency: string;
  default_timezone: string;
  default_locale: "en" | "ar";
  cancellation_free_window_hours: number;
  no_show_grace_minutes: number;
  late_cancel_fee_percent: number;
  break_glass_ttl_minutes: number;
  retention_years_clinical: number;
  retention_years_financial: number;
  notification_channels_config: Record<string, unknown>;
  status: string;
}

export interface BranchDto {
  id: string;
  clinic_id: string;
  name: string;
  name_ar: string;
  code: string;
  branch_type: "Physical" | "Virtual" | "Hybrid";
  address_line1: string | null;
  city: string | null;
  country_code: string;
  timezone: string;
  phone: string | null;
  operating_hours: Record<string, unknown>;
  is_active: boolean;
}

export interface DepartmentDto {
  id: string;
  clinic_id: string;
  branch_id: string;
  name: string;
  name_ar: string;
  specialty_code: string;
  description: string | null;
  description_ar: string | null;
  icon_name: string | null;
  is_active: boolean;
}

export interface RoomDto {
  id: string;
  clinic_id: string;
  branch_id: string;
  department_id: string | null;
  room_number: string;
  name: string;
  name_ar: string | null;
  floor: string | null;
  room_type: string;
  equipment_tags: string[];
  operational_status: string;
  is_active: boolean;
}

export interface DoctorDetailDto {
  id: string;
  full_name: string;
  full_name_ar: string | null;
  avatar_url: string | null;
  license_number: string;
  verification_status: "Pending" | "Approved" | "Rejected" | "Expired";
  years_of_experience: number;
  languages: string[];
  average_rating: number;
  review_count: number;
  starting_fee: number | null;
  currency: string;
  departments: DepartmentDto[];
  branches: BranchDto[];
  primary_clinic_id: string;
  license_issuing_authority: string;
  license_expires_at: string;
  verification_rejection_reason: string | null;
  bio: string | null;
  bio_ar: string | null;
  compensation_model: string;
  commission_rate_percent: number | null;
  is_accepting_patients: boolean;
  is_available_now: boolean;
}

export interface DoctorDashboardDto {
  today_appointments_count: number;
  waiting_room_count: number;
  urgent_abnormal_labs_count: number;
  async_evisits_pending_count: number;
  license_expires_at: string;
  license_expiry_warning: boolean;
  verification_status: string;
}

export interface StaffMemberDto {
  id: string;
  user_id: string;
  clinic_id: string;
  branch_id: string;
  staff_role: "Nurse" | "Receptionist" | "BillingSpecialist" | "Admin";
  employee_code: string;
  job_title: string | null;
  full_name: string;
  email: string | null;
  permissions_override: Record<string, unknown>;
  is_active: boolean;
}

export interface ClinicDoctorAssignmentDto {
  id: string;
  clinic_id: string;
  branch_id: string | null;
  doctor_id: string;
  department_ids: string[];
  is_primary_branch: boolean;
  is_active: boolean;
  assigned_at: string;
}

export interface PatientSummaryDto {
  id: string;
  mrn: string;
  first_name: string;
  last_name: string;
  full_name_ar: string | null;
  date_of_birth: string;
  biological_sex: string;
  guardian_patient_id: string | null;
  guardian_relationship: string;
}

export interface PatientProfileDto extends PatientSummaryDto {
  registered_clinic_id: string | null;
  blood_type: string | null;
  nationality_code: string;
  is_vat_exempt_citizen: boolean;
  national_id_type: string | null;
  national_id_masked: string | null;
  contact_email: string | null;
  contact_phone: string | null;
  address: string | null;
  emergency_contact_name: string | null;
  emergency_contact_phone: string | null;
  emergency_contact_relation: string | null;
  chronic_conditions: Array<Record<string, unknown>>;
  surgical_history: Array<Record<string, unknown>>;
  family_history: Array<Record<string, unknown>>;
  immunizations: Array<Record<string, unknown>>;
  preferred_pharmacy_name: string | null;
  preferred_pharmacy_id: string | null;
}

export interface PatientDashboardDto {
  next_appointment: {
    id: string;
    appointment_number: string;
    visit_type: string;
    status: string;
    scheduled_start_at: string;
  } | null;
  pending_triage_count: number;
  unpaid_invoices_count: number;
  active_prescriptions_count: number;
  unread_notifications_count: number;
}

export interface OffsetPageMeta {
  page?: number;
  per_page?: number;
  total_items?: number;
  total_pages?: number;
  has_more: boolean;
}

export interface CursorPageMeta {
  next_cursor: string | null;
  has_more: boolean;
}
