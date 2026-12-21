use crate::identity_tenancy::org_models::{BranchView, DepartmentView};
use crate::shared::error::DomainError;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorDetailView {
    pub id: Uuid,
    pub full_name: String,
    pub full_name_ar: Option<String>,
    pub avatar_url: Option<String>,
    pub license_number: String,
    pub verification_status: String,
    pub years_of_experience: i16,
    pub languages: Vec<String>,
    pub average_rating: f64,
    pub review_count: i32,
    pub starting_fee: Option<f64>,
    pub currency: String,
    pub departments: Vec<DepartmentView>,
    pub branches: Vec<BranchView>,
    pub primary_clinic_id: Uuid,
    pub license_issuing_authority: String,
    pub license_expires_at: NaiveDate,
    pub verification_rejection_reason: Option<String>,
    pub bio: Option<String>,
    pub bio_ar: Option<String>,
    pub compensation_model: String,
    pub commission_rate_percent: Option<f64>,
    pub is_accepting_patients: bool,
    pub is_available_now: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateDoctorProfileRequest {
    pub bio: Option<String>,
    pub bio_ar: Option<String>,
    pub languages: Option<Vec<String>>,
    pub digital_signature_storage_key: Option<String>,
    pub is_accepting_patients: Option<bool>,
    pub is_available_now: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SubmitDoctorCredentialsRequest {
    pub license_number: String,
    #[serde(default = "default_authority")]
    pub license_issuing_authority: String,
    pub license_expires_at: NaiveDate,
    pub license_document_storage_key: String,
    #[serde(default)]
    pub specialty_certificates: Vec<Value>,
}

fn default_authority() -> String {
    "SCFHS".to_string()
}

impl SubmitDoctorCredentialsRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.license_number.trim().is_empty() || self.license_number.len() > 64 {
            return Err(DomainError::validation_field(
                "license_number",
                "INVALID_LICENSE",
                "license_number is required (max 64 chars)",
            ));
        }
        if self.license_document_storage_key.trim().is_empty() {
            return Err(DomainError::validation_field(
                "license_document_storage_key",
                "DOCUMENT_REQUIRED",
                "license_document_storage_key is required",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RejectDoctorRequest {
    pub verification_rejection_reason: String,
}

impl RejectDoctorRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.verification_rejection_reason.trim().len() < 5 {
            return Err(DomainError::validation_field(
                "verification_rejection_reason",
                "REASON_TOO_SHORT",
                "Rejection reason must be at least 5 characters",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StaffMemberView {
    pub id: Uuid,
    pub user_id: Uuid,
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    pub staff_role: String,
    pub employee_code: String,
    pub job_title: Option<String>,
    pub full_name: String,
    pub email: Option<String>,
    pub permissions_override: Value,
    pub is_active: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateStaffMemberRequest {
    pub email: String,
    pub phone: Option<String>,
    pub full_name: String,
    pub full_name_ar: Option<String>,
    pub branch_id: Uuid,
    pub staff_role: String,
    pub employee_code: String,
    pub job_title: Option<String>,
    pub nursing_license_number: Option<String>,
}

impl CreateStaffMemberRequest {
    pub fn validate(&self) -> Result<(), DomainError> {
        if !self.email.trim().contains('@') {
            return Err(DomainError::validation_field(
                "email",
                "INVALID_EMAIL",
                "Provide a valid staff email",
            ));
        }
        if !matches!(
            self.staff_role.as_str(),
            "Nurse" | "Receptionist" | "BillingSpecialist" | "Admin"
        ) {
            return Err(DomainError::validation_field(
                "staff_role",
                "INVALID_STAFF_ROLE",
                "staff_role must be Nurse, Receptionist, BillingSpecialist, or Admin",
            ));
        }
        if self.employee_code.trim().is_empty() || self.full_name.trim().is_empty() {
            return Err(DomainError::validation_field(
                "employee_code",
                "REQUIRED",
                "full_name and employee_code are required",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateStaffMemberRequest {
    pub branch_id: Option<Uuid>,
    pub staff_role: Option<String>,
    pub job_title: Option<String>,
    pub permissions_override: Option<Value>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssignClinicDoctorRequest {
    pub doctor_id: Uuid,
    pub branch_id: Option<Uuid>,
    #[serde(default)]
    pub department_ids: Vec<Uuid>,
    #[serde(default)]
    pub is_primary_branch: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClinicDoctorAssignmentView {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub branch_id: Option<Uuid>,
    pub doctor_id: Uuid,
    pub department_ids: Vec<Uuid>,
    pub is_primary_branch: bool,
    pub is_active: bool,
    pub assigned_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DoctorDashboardView {
    pub today_appointments_count: i64,
    pub waiting_room_count: i64,
    pub urgent_abnormal_labs_count: i64,
    pub async_evisits_pending_count: i64,
    pub license_expires_at: NaiveDate,
    pub license_expiry_warning: bool,
    pub verification_status: String,
}
