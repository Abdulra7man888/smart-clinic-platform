use crate::{
    middleware::guards::{require_platform_admin, require_roles},
    state::AppState,
};
use clinic_domain::identity_tenancy::{
    consent_models::ConsentTemplateView,
    org_models::{
        BranchInput, BranchView, ClinicInput, ClinicSettingsUpdate, ClinicView,
        ConsentTemplateInput, DepartmentInput, DepartmentView, RoomInput, RoomView,
    },
};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
};
use clinic_infra::{
    db::emit_audit_log,
    repos::{org_repo, user_repo},
};
use serde_json::json;
use uuid::Uuid;

pub async fn list_clinics(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<Vec<ClinicView>, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let user_id = ctx.require_user_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let allowed_ids: Vec<Uuid> = if ctx.is_platform_admin {
        Vec::new()
    } else {
        let login_ctx =
            user_repo::resolve_login_context(&mut tx, user_id, ActorRole::Admin).await?;
        login_ctx.clinic_ids
    };
    let clinics = org_repo::list_clinics(&mut tx, ctx.is_platform_admin, &allowed_ids).await?;
    let _ = tx.rollback().await;
    Ok(clinics)
}

pub async fn create_clinic(
    state: &AppState,
    ctx: &RequestContext,
    input: ClinicInput,
) -> Result<ClinicView, DomainError> {
    require_platform_admin(ctx)?;
    input.validate()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let clinic = org_repo::create_clinic(&mut tx, &input).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "Clinic",
        Some(clinic.id),
        None,
        "Success",
        json!({ "action": "create_clinic", "slug": clinic.slug }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(clinic)
}

pub async fn get_clinic_settings(
    state: &AppState,
    ctx: &RequestContext,
    clinic_id: Uuid,
) -> Result<ClinicView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    ensure_clinic_access(ctx, clinic_id)?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let clinic = org_repo::get_clinic_by_id(&mut tx, clinic_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Clinic not found".to_string()))?;
    let _ = tx.rollback().await;
    Ok(clinic)
}

pub async fn update_clinic_settings(
    state: &AppState,
    ctx: &RequestContext,
    clinic_id: Uuid,
    req: ClinicSettingsUpdate,
) -> Result<ClinicView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    ensure_clinic_access(ctx, clinic_id)?;
    req.validate()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let clinic = org_repo::update_clinic_settings(&mut tx, clinic_id, &req).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Warning",
        "Clinic",
        Some(clinic.id),
        None,
        "Success",
        json!({
            "action": "update_clinic_settings",
            "break_glass_ttl_minutes": clinic.break_glass_ttl_minutes,
            "cancellation_free_window_hours": clinic.cancellation_free_window_hours,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(clinic)
}

pub async fn list_branches(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<Vec<BranchView>, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let items = org_repo::list_branches(&mut tx, clinic_id).await?;
    let _ = tx.rollback().await;
    Ok(items)
}

pub async fn create_branch(
    state: &AppState,
    ctx: &RequestContext,
    input: BranchInput,
) -> Result<BranchView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    input.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let branch = org_repo::create_branch(&mut tx, clinic_id, &input).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "Branch",
        Some(branch.id),
        None,
        "Success",
        json!({ "action": "create_branch", "code": branch.code }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(branch)
}

pub async fn update_branch(
    state: &AppState,
    ctx: &RequestContext,
    branch_id: Uuid,
    input: BranchInput,
) -> Result<BranchView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    input.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let branch = org_repo::update_branch(&mut tx, clinic_id, branch_id, &input).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "Branch",
        Some(branch.id),
        None,
        "Success",
        json!({ "action": "update_branch" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(branch)
}

pub async fn list_departments(
    state: &AppState,
    ctx: &RequestContext,
    branch_id: Option<Uuid>,
) -> Result<Vec<DepartmentView>, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let items = org_repo::list_departments(&mut tx, clinic_id, branch_id).await?;
    let _ = tx.rollback().await;
    Ok(items)
}

pub async fn create_department(
    state: &AppState,
    ctx: &RequestContext,
    input: DepartmentInput,
) -> Result<DepartmentView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    input.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let dept = org_repo::create_department(&mut tx, clinic_id, &input).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "Department",
        Some(dept.id),
        None,
        "Success",
        json!({ "action": "create_department", "specialty_code": dept.specialty_code }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(dept)
}

pub async fn update_department(
    state: &AppState,
    ctx: &RequestContext,
    dept_id: Uuid,
    input: DepartmentInput,
) -> Result<DepartmentView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    input.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let dept = org_repo::update_department(&mut tx, clinic_id, dept_id, &input).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "Department",
        Some(dept.id),
        None,
        "Success",
        json!({ "action": "update_department" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(dept)
}

pub async fn list_rooms(
    state: &AppState,
    ctx: &RequestContext,
    branch_id: Option<Uuid>,
) -> Result<Vec<RoomView>, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let items = org_repo::list_rooms(&mut tx, clinic_id, branch_id).await?;
    let _ = tx.rollback().await;
    Ok(items)
}

pub async fn create_room(
    state: &AppState,
    ctx: &RequestContext,
    input: RoomInput,
) -> Result<RoomView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    input.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let room = org_repo::create_room(&mut tx, clinic_id, &input).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "Room",
        Some(room.id),
        None,
        "Success",
        json!({ "action": "create_room", "room_number": room.room_number }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(room)
}

pub async fn update_room(
    state: &AppState,
    ctx: &RequestContext,
    room_id: Uuid,
    input: RoomInput,
) -> Result<RoomView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    input.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let room = org_repo::update_room(&mut tx, clinic_id, room_id, &input).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "Room",
        Some(room.id),
        None,
        "Success",
        json!({ "action": "update_room" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(room)
}

pub async fn delete_room(
    state: &AppState,
    ctx: &RequestContext,
    room_id: Uuid,
) -> Result<(), DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let deleted = org_repo::soft_delete_room(&mut tx, clinic_id, room_id).await?;
    if !deleted {
        let _ = tx.rollback().await;
        return Err(DomainError::NotFound("Room not found".to_string()));
    }
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Warning",
        "Room",
        Some(room_id),
        None,
        "Success",
        json!({ "action": "soft_delete_room" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(())
}

pub async fn list_consent_templates(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<Vec<ConsentTemplateView>, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let items = org_repo::list_consent_templates(&mut tx, ctx.clinic_id).await?;
    let _ = tx.rollback().await;
    Ok(items)
}

pub async fn publish_consent_template(
    state: &AppState,
    ctx: &RequestContext,
    input: ConsentTemplateInput,
) -> Result<ConsentTemplateView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    input.validate()?;
    let user_id = ctx.require_user_id()?;
    let clinic_scope = if ctx.is_platform_admin {
        ctx.clinic_id
    } else {
        Some(ctx.require_clinic_id()?)
    };
    let mut tx = state.db.begin_tx(ctx).await?;
    let tmpl = org_repo::publish_consent_template(&mut tx, clinic_scope, user_id, &input).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Warning",
        "ConsentTemplate",
        Some(tmpl.id),
        None,
        "Success",
        json!({ "action": "publish_consent_template", "consent_type": tmpl.consent_type, "version": tmpl.version }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(tmpl)
}

fn ensure_clinic_access(ctx: &RequestContext, clinic_id: Uuid) -> Result<(), DomainError> {
    if ctx.is_platform_admin || ctx.clinic_id == Some(clinic_id) {
        return Ok(());
    }
    Err(DomainError::RebacForbidden {
        detail: "Clinic settings access is restricted to your active clinic".to_string(),
        break_glass_eligible: false,
        target_patient_id: None,
    })
}
