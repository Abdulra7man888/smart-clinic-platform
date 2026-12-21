use crate::{
    middleware::guards::{enforce_patient_rebac, require_roles},
    state::AppState,
};
use clinic_domain::identity_tenancy::patient_models::{
    CreateDependentRequest, PatientDashboardView, PatientProfileView, PatientSummaryView,
    UpdatePatientRequest, WalkInPatientRequest,
};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
    etag::format_weak_etag,
    pagination::CursorPageMeta,
};
use clinic_infra::{db::emit_audit_log, repos::patient_repo};
use serde_json::json;
use uuid::Uuid;

pub async fn get_patient_dashboard(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<PatientDashboardView, DomainError> {
    require_roles(ctx, &[ActorRole::Patient])?;
    let user_id = ctx.require_user_id()?;
    let patient_id = ctx.patient_id.ok_or_else(|| {
        DomainError::Validation("Active patient profile context is required".to_string())
    })?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let view = patient_repo::get_patient_dashboard(&mut tx, user_id, patient_id).await?;
    let _ = tx.rollback().await;
    Ok(view)
}

pub async fn get_patient_profile(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
) -> Result<(PatientProfileView, String), DomainError> {
    let mut tx = state.db.begin_tx(ctx).await?;
    enforce_patient_rebac(state, &mut tx, ctx, patient_id, true).await?;

    let profile =
        patient_repo::get_patient_profile(&mut tx, state.adapters.cipher.as_ref(), patient_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Patient not found".to_string()))?;

    let etag = format_weak_etag(profile.updated_at);
    emit_audit_log(
        &mut tx,
        ctx,
        "PHIRead",
        "Info",
        "Patient",
        Some(patient_id),
        Some(patient_id),
        "Success",
        json!({ "via_break_glass": ctx.break_glass_patient_id == Some(patient_id) }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok((profile, etag))
}

pub async fn update_patient_profile(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
    if_match: Option<&str>,
    req: UpdatePatientRequest,
) -> Result<(PatientProfileView, String), DomainError> {
    req.validate()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    // Strictly disallow writes via Read-Only Break-Glass override (AD-12)
    enforce_patient_rebac(state, &mut tx, ctx, patient_id, false).await?;

    let profile = patient_repo::update_patient_profile(
        &mut tx,
        state.adapters.cipher.as_ref(),
        patient_id,
        if_match,
        &req,
    )
    .await?;

    let etag = format_weak_etag(profile.updated_at);
    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "Patient",
        Some(patient_id),
        Some(patient_id),
        "Success",
        json!({ "updated_fields": true }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok((profile, etag))
}

pub async fn list_dependents(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<Vec<PatientProfileView>, DomainError> {
    require_roles(ctx, &[ActorRole::Patient])?;
    let user_id = ctx.require_user_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let guardian_id = patient_repo::find_primary_patient_id_for_user(&mut tx, user_id)
        .await?
        .or(ctx.patient_id)
        .ok_or_else(|| DomainError::NotFound("Guardian patient profile not found".to_string()))?;

    // Re-bind app.current_patient_id to the verified guardian profile so RLS permits
    // listing dependents even when X-Patient-Profile-Id is currently switched to a dependent.
    sqlx::query("SELECT set_config('app.current_patient_id', $1, true)")
        .bind(guardian_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(clinic_infra::db::map_sqlx_error)?;

    let items =
        patient_repo::list_dependents(&mut tx, state.adapters.cipher.as_ref(), guardian_id).await?;
    let _ = tx.rollback().await;
    Ok(items)
}

pub async fn create_dependent(
    state: &AppState,
    ctx: &RequestContext,
    req: CreateDependentRequest,
) -> Result<PatientProfileView, DomainError> {
    require_roles(ctx, &[ActorRole::Patient])?;
    req.validate()?;
    let user_id = ctx.require_user_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let guardian_id = patient_repo::find_primary_patient_id_for_user(&mut tx, user_id)
        .await?
        .or(ctx.patient_id)
        .ok_or_else(|| DomainError::NotFound("Guardian patient profile not found".to_string()))?;

    // Re-bind app.current_patient_id to the verified guardian profile so rls_patients_insert
    // (guardian_patient_id = app_current_patient_id()) passes even when a dependent is active.
    sqlx::query("SELECT set_config('app.current_patient_id', $1, true)")
        .bind(guardian_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(clinic_infra::db::map_sqlx_error)?;

    let dependent =
        patient_repo::create_dependent(&mut tx, state.adapters.cipher.as_ref(), guardian_id, &req)
            .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHICreate",
        "Info",
        "Patient",
        Some(dependent.summary.id),
        Some(dependent.summary.id),
        "Success",
        json!({ "guardian_patient_id": guardian_id, "relationship": dependent.summary.guardian_relationship }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(dependent)
}

pub async fn register_walk_in_patient(
    state: &AppState,
    ctx: &RequestContext,
    req: WalkInPatientRequest,
) -> Result<PatientProfileView, DomainError> {
    require_roles(ctx, &[ActorRole::Receptionist, ActorRole::Admin])?;
    req.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let patient = patient_repo::create_walk_in_patient(
        &mut tx,
        state.adapters.cipher.as_ref(),
        clinic_id,
        &req,
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHICreate",
        "Info",
        "Patient",
        Some(patient.summary.id),
        Some(patient.summary.id),
        "Success",
        json!({ "channel": "WalkIn", "registered_clinic_id": clinic_id }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(patient)
}

pub async fn search_clinic_patients(
    state: &AppState,
    ctx: &RequestContext,
    q: Option<String>,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<PatientSummaryView>, CursorPageMeta), DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Receptionist,
            ActorRole::Admin,
            ActorRole::Nurse,
            ActorRole::BillingSpecialist,
        ],
    )?;
    let _clinic_id = ctx.require_clinic_id()?;
    let nid_hash = q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| state.adapters.cipher.blind_index_hmac(s).ok());

    let mut tx = state.db.begin_tx(ctx).await?;
    let res = patient_repo::search_clinic_patients(
        &mut tx,
        q.as_deref(),
        nid_hash.as_deref(),
        cursor,
        limit,
    )
    .await?;
    let _ = tx.rollback().await;
    Ok(res)
}

pub async fn list_doctor_rebac_patients(
    state: &AppState,
    ctx: &RequestContext,
    q: Option<String>,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<PatientSummaryView>, CursorPageMeta), DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let clinic_id = ctx.require_clinic_id()?;
    let doctor_id = ctx
        .doctor_id
        .ok_or_else(|| DomainError::Validation("Doctor profile context is required".to_string()))?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let res = patient_repo::list_doctor_rebac_patients(
        &mut tx,
        clinic_id,
        doctor_id,
        q.as_deref(),
        cursor,
        limit,
    )
    .await?;
    let _ = tx.rollback().await;
    Ok(res)
}
