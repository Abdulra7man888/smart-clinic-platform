//! Application services for Care Plans, Care Plan Tasks, and Specialist Referrals
//! (`SCR-021`, `SCR-036`, `SCR-043`).

use crate::{
    middleware::guards::{enforce_patient_rebac, require_mandatory_consents, require_roles},
    state::AppState,
};
use clinic_domain::{
    ehr_clinical::{
        care_plans_referrals::{
            CarePlanInput, CarePlanTaskStatus, CarePlanTaskUpdateInput, ReferralInput,
        },
        chart::{CarePlanTaskView, CarePlanView, ReferralView},
        notes_encounters::EncounterStatus,
    },
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
        pagination::CursorPageMeta,
    },
};
use clinic_infra::{
    db::emit_audit_log,
    repos::{care_plan_referral_repo, encounter_notes_repo, triage_repo},
};
use serde_json::json;
use uuid::Uuid;

pub async fn create_care_plan(
    state: &AppState,
    ctx: &RequestContext,
    encounter_id: Uuid,
    input: CarePlanInput,
) -> Result<CarePlanView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| {
        DomainError::Validation(
            "Doctor profile context is required to create care plans".to_string(),
        )
    })?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let header = encounter_notes_repo::lock_encounter_for_update(&mut tx, encounter_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Encounter not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, header.patient_id, false).await?;
    if header.status == EncounterStatus::Cancelled {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Cannot author a care plan on a cancelled encounter".to_string(),
            internal_detail: format!("care_plan rejected on Cancelled encounter {encounter_id}"),
        });
    }

    care_plan_referral_repo::verify_staff_in_clinic(
        &mut tx,
        header.clinic_id,
        input.assigned_nurse_staff_id,
    )
    .await?;

    let plan = care_plan_referral_repo::create_care_plan(
        &mut tx,
        header.clinic_id,
        encounter_id,
        header.patient_id,
        doctor_id,
        &input,
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHICreate",
        "Info",
        "CarePlan",
        Some(plan.id),
        Some(header.patient_id),
        "Success",
        json!({
            "encounter_id": encounter_id,
            "tasks_created": plan.tasks.len(),
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(plan)
}

pub async fn update_care_plan(
    state: &AppState,
    ctx: &RequestContext,
    encounter_id: Uuid,
    input: CarePlanInput,
) -> Result<CarePlanView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let header = encounter_notes_repo::lock_encounter_for_update(&mut tx, encounter_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Encounter not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, header.patient_id, false).await?;
    if header.status == EncounterStatus::Cancelled {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Cannot update a care plan on a cancelled encounter".to_string(),
            internal_detail: format!(
                "care_plan update rejected on Cancelled encounter {encounter_id}"
            ),
        });
    }
    care_plan_referral_repo::verify_staff_in_clinic(
        &mut tx,
        header.clinic_id,
        input.assigned_nurse_staff_id,
    )
    .await?;

    let plan = care_plan_referral_repo::update_care_plan(&mut tx, encounter_id, &input).await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "CarePlan",
        Some(plan.id),
        Some(header.patient_id),
        "Success",
        json!({ "encounter_id": encounter_id, "status": plan.status }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(plan)
}

pub async fn list_patient_care_plans(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
) -> Result<Vec<CarePlanView>, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Doctor,
            ActorRole::Nurse,
            ActorRole::Admin,
        ],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    require_mandatory_consents(&mut tx, ctx).await?;
    enforce_patient_rebac(state, &mut tx, ctx, patient_id, true).await?;

    let plans = care_plan_referral_repo::list_patient_care_plans(&mut tx, patient_id).await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIRead",
        "Info",
        "CarePlan",
        Some(patient_id),
        Some(patient_id),
        "Success",
        json!({ "count": plans.len() }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(plans)
}

pub async fn list_nurse_care_plan_tasks(
    state: &AppState,
    ctx: &RequestContext,
    status_raw: Option<&str>,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<CarePlanTaskView>, CursorPageMeta), DomainError> {
    let role = require_roles(
        ctx,
        &[ActorRole::Nurse, ActorRole::Doctor, ActorRole::Admin],
    )?;
    let clinic_id = ctx.require_clinic_id()?;
    let user_id = ctx.require_user_id()?;

    let status_filter = status_raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(CarePlanTaskStatus::parse_filter)
        .transpose()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let assigned_staff = if role == ActorRole::Nurse {
        triage_repo::resolve_staff_member_id(&mut tx, clinic_id, user_id).await?
    } else {
        None
    };

    let result = care_plan_referral_repo::list_nurse_care_plan_tasks(
        &mut tx,
        clinic_id,
        assigned_staff,
        status_filter,
        cursor,
        limit,
    )
    .await?;
    let _ = tx.rollback().await;
    Ok(result)
}

pub async fn update_care_plan_task(
    state: &AppState,
    ctx: &RequestContext,
    task_id: Uuid,
    input: CarePlanTaskUpdateInput,
) -> Result<CarePlanTaskView, DomainError> {
    require_roles(
        ctx,
        &[ActorRole::Patient, ActorRole::Nurse, ActorRole::Doctor],
    )?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    require_mandatory_consents(&mut tx, ctx).await?;

    let locked = care_plan_referral_repo::lock_care_plan_task_for_update(&mut tx, task_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Care plan task not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, locked.patient_id, false).await?;

    let task = care_plan_referral_repo::update_care_plan_task(&mut tx, task_id, &input).await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "CarePlanTask",
        Some(task.id),
        Some(locked.patient_id),
        "Success",
        json!({ "care_plan_id": locked.care_plan_id, "status": task.status }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(task)
}

pub async fn create_referral(
    state: &AppState,
    ctx: &RequestContext,
    encounter_id: Uuid,
    input: ReferralInput,
) -> Result<ReferralView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| {
        DomainError::Validation("Doctor profile context is required to issue referrals".to_string())
    })?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let header = encounter_notes_repo::lock_encounter_for_update(&mut tx, encounter_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Encounter not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, header.patient_id, false).await?;
    if header.status == EncounterStatus::Cancelled {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Cannot issue a referral on a cancelled encounter".to_string(),
            internal_detail: format!("referral rejected on Cancelled encounter {encounter_id}"),
        });
    }

    care_plan_referral_repo::verify_referral_targets(
        &mut tx,
        header.clinic_id,
        input.target_department_id,
        input.target_doctor_id,
    )
    .await?;

    let referral = care_plan_referral_repo::insert_referral(
        &mut tx,
        header.clinic_id,
        encounter_id,
        header.patient_id,
        doctor_id,
        &input,
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHICreate",
        "Info",
        "Referral",
        Some(referral.id),
        Some(header.patient_id),
        "Success",
        json!({
            "encounter_id": encounter_id,
            "referral_type": referral.referral_type,
            "urgency": referral.urgency,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(referral)
}
