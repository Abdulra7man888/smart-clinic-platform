use crate::{middleware::guards::require_roles, state::AppState};
use chrono::{Duration, Utc};
use clinic_domain::identity_tenancy::doctor_staff_models::{
    AssignClinicDoctorRequest, ClinicDoctorAssignmentView, CreateStaffMemberRequest,
    DoctorDashboardView, DoctorDetailView, RejectDoctorRequest, StaffMemberView,
    SubmitDoctorCredentialsRequest, UpdateDoctorProfileRequest, UpdateStaffMemberRequest,
};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
    outbox::{topics, NewOutboxEvent},
    pagination::HybridPageMeta,
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::{doctor_repo, staff_repo, verification_repo},
    security::cipher::{generate_random_token_hex, sha256_hex},
};
use serde_json::json;
use uuid::Uuid;

pub async fn get_doctor_self(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<DoctorDetailView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = require_doctor_id(ctx)?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let doc = doctor_repo::get_doctor_detail_by_id(&mut tx, doctor_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Doctor profile not found".to_string()))?;
    let _ = tx.rollback().await;
    Ok(doc)
}

pub async fn update_doctor_self(
    state: &AppState,
    ctx: &RequestContext,
    req: UpdateDoctorProfileRequest,
) -> Result<DoctorDetailView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = require_doctor_id(ctx)?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let doc = doctor_repo::update_doctor_self(&mut tx, doctor_id, &req).await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(doc)
}

pub async fn submit_doctor_credentials(
    state: &AppState,
    ctx: &RequestContext,
    req: SubmitDoctorCredentialsRequest,
) -> Result<DoctorDetailView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    req.validate()?;
    let doctor_id = require_doctor_id(ctx)?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let doc = doctor_repo::submit_doctor_credentials(&mut tx, doctor_id, &req).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "Doctor",
        Some(doctor_id),
        None,
        "Success",
        json!({ "action": "submit_credentials", "license_number": doc.license_number }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(doc)
}

pub async fn get_doctor_dashboard(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<DoctorDashboardView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = require_doctor_id(ctx)?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let view = doctor_repo::get_doctor_dashboard(&mut tx, doctor_id, ctx.clinic_id).await?;
    let _ = tx.rollback().await;
    Ok(view)
}

pub async fn list_verification_queue(
    state: &AppState,
    ctx: &RequestContext,
    status_filter: Option<String>,
    page: i64,
    per_page: i64,
) -> Result<(Vec<DoctorDetailView>, HybridPageMeta), DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let res = doctor_repo::list_verification_queue(
        &mut tx,
        clinic_id,
        status_filter.as_deref(),
        page,
        per_page,
    )
    .await?;
    let _ = tx.rollback().await;
    Ok(res)
}

pub async fn approve_doctor(
    state: &AppState,
    ctx: &RequestContext,
    doctor_id: Uuid,
) -> Result<DoctorDetailView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let clinic_id = ctx.require_clinic_id()?;
    let admin_user_id = ctx.require_user_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    ensure_doctor_in_clinic(&mut tx, ctx, clinic_id, doctor_id).await?;
    let doc = doctor_repo::approve_doctor(&mut tx, doctor_id, admin_user_id).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "DoctorVerified",
        "Info",
        "Doctor",
        Some(doctor_id),
        None,
        "Success",
        json!({ "decision": "Approved", "license_number": doc.license_number }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(doc)
}

pub async fn reject_doctor(
    state: &AppState,
    ctx: &RequestContext,
    doctor_id: Uuid,
    req: RejectDoctorRequest,
) -> Result<DoctorDetailView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    req.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let admin_user_id = ctx.require_user_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    ensure_doctor_in_clinic(&mut tx, ctx, clinic_id, doctor_id).await?;
    let doc = doctor_repo::reject_doctor(
        &mut tx,
        doctor_id,
        admin_user_id,
        &req.verification_rejection_reason,
    )
    .await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "DoctorVerified",
        "Warning",
        "Doctor",
        Some(doctor_id),
        None,
        "Success",
        json!({
            "decision": "Rejected",
            "reason": req.verification_rejection_reason.trim(),
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(doc)
}

pub async fn list_staff_members(
    state: &AppState,
    ctx: &RequestContext,
    page: i64,
    per_page: i64,
) -> Result<(Vec<StaffMemberView>, HybridPageMeta), DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let res = staff_repo::list_staff_members(&mut tx, clinic_id, page, per_page).await?;
    let _ = tx.rollback().await;
    Ok(res)
}

/// Provisions a new staff account: hashes a cryptographically random temporary password
/// BEFORE opening the DB transaction (avoiding connection pool starvation during Argon2id)
/// and dispatches a 72h password-setup token via the transactional outbox.
pub async fn provision_staff_member(
    state: &AppState,
    ctx: &RequestContext,
    req: CreateStaffMemberRequest,
) -> Result<StaffMemberView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    req.validate()?;
    let clinic_id = ctx.require_clinic_id()?;

    let temp_secret = generate_random_token_hex();
    let invite_token = generate_random_token_hex();
    let initial_hash = state.passwords.hash_password(&temp_secret).await?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let staff = staff_repo::provision_staff_member(&mut tx, clinic_id, &req, &initial_hash).await?;

    let email_norm = req.email.trim().to_ascii_lowercase();
    let _ = verification_repo::create_verification_token(
        &mut tx,
        Some(staff.user_id),
        &sha256_hex(&email_norm),
        "Email",
        "PasswordReset",
        &sha256_hex(&invite_token),
        5,
        Utc::now() + Duration::hours(72),
    )
    .await?;

    enqueue_outbox(
        &mut tx,
        &NewOutboxEvent {
            clinic_id: Some(clinic_id),
            topic: topics::AUTH_OTP_DISPATCH.to_string(),
            payload: json!({
                "data": {
                    "channel": "Email",
                    "recipient": email_norm,
                    "otp_code": invite_token,
                    "purpose": "StaffInvitePasswordSetup",
                    "locale": "en",
                }
            }),
            idempotency_key: Some(format!("staff-invite:{}", staff.id)),
        },
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "StaffMember",
        Some(staff.id),
        None,
        "Success",
        json!({ "action": "provision_staff", "staff_role": staff.staff_role }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(staff)
}

pub async fn update_staff_member(
    state: &AppState,
    ctx: &RequestContext,
    staff_id: Uuid,
    req: UpdateStaffMemberRequest,
) -> Result<StaffMemberView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    if let Some(role) = req.staff_role.as_deref() {
        if !matches!(
            role,
            "Nurse" | "Receptionist" | "BillingSpecialist" | "Admin"
        ) {
            return Err(DomainError::validation_field(
                "staff_role",
                "INVALID_STAFF_ROLE",
                "staff_role must be Nurse, Receptionist, BillingSpecialist, or Admin",
            ));
        }
    }
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let staff = staff_repo::update_staff_member(&mut tx, clinic_id, staff_id, &req).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Warning",
        "StaffMember",
        Some(staff.id),
        None,
        "Success",
        json!({ "action": "update_staff", "staff_role": staff.staff_role, "is_active": staff.is_active }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(staff)
}

pub async fn list_clinic_doctors(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<Vec<ClinicDoctorAssignmentView>, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let items = doctor_repo::list_clinic_doctors(&mut tx, clinic_id).await?;
    let _ = tx.rollback().await;
    Ok(items)
}

pub async fn assign_clinic_doctor(
    state: &AppState,
    ctx: &RequestContext,
    req: AssignClinicDoctorRequest,
) -> Result<ClinicDoctorAssignmentView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let assignment = doctor_repo::assign_clinic_doctor(&mut tx, clinic_id, &req).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "ClinicDoctor",
        Some(assignment.id),
        None,
        "Success",
        json!({ "action": "assign_clinic_doctor", "doctor_id": assignment.doctor_id }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(assignment)
}

pub async fn unassign_clinic_doctor(
    state: &AppState,
    ctx: &RequestContext,
    assignment_id: Uuid,
) -> Result<(), DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let removed = doctor_repo::unassign_clinic_doctor(&mut tx, clinic_id, assignment_id).await?;
    if !removed {
        let _ = tx.rollback().await;
        return Err(DomainError::NotFound(
            "Clinic-doctor assignment not found".to_string(),
        ));
    }
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Warning",
        "ClinicDoctor",
        Some(assignment_id),
        None,
        "Success",
        json!({ "action": "unassign_clinic_doctor" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(())
}

fn require_doctor_id(ctx: &RequestContext) -> Result<Uuid, DomainError> {
    ctx.doctor_id.ok_or_else(|| {
        DomainError::Validation("Doctor profile context is required for this endpoint".to_string())
    })
}

async fn ensure_doctor_in_clinic(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ctx: &RequestContext,
    clinic_id: Uuid,
    doctor_id: Uuid,
) -> Result<(), DomainError> {
    if ctx.is_platform_admin
        || doctor_repo::doctor_belongs_to_clinic(tx, clinic_id, doctor_id).await?
    {
        return Ok(());
    }
    Err(DomainError::RebacForbidden {
        detail: "Doctor does not belong to your active clinic".to_string(),
        break_glass_eligible: false,
        target_patient_id: None,
    })
}
