//! Application services for Longitudinal Patient Allergies
//! (`SCR-026`, `SCR-027`, `SCR-031`, `SCR-037B`, `SCR-042`).

use crate::{
    middleware::guards::{enforce_patient_rebac, require_mandatory_consents, require_roles},
    state::AppState,
};
use clinic_domain::{
    ehr_clinical::allergies::{compute_collection_etag, AllergyInput, AllergyView},
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
        etag::format_weak_etag,
    },
};
use clinic_infra::{db::emit_audit_log, repos::allergy_repo};
use serde_json::json;
use uuid::Uuid;

pub async fn list_patient_allergies(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
) -> Result<(Vec<AllergyView>, String), DomainError> {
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
    enforce_patient_rebac(state, &mut tx, ctx, patient_id, true).await?;

    let allergies = allergy_repo::list_patient_allergies(&mut tx, patient_id).await?;
    let etag = compute_collection_etag(&allergies);

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIRead",
        "Info",
        "Allergy",
        Some(patient_id),
        Some(patient_id),
        "Success",
        json!({
            "count": allergies.len(),
            "via_break_glass": ctx.break_glass_patient_id == Some(patient_id),
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok((allergies, etag))
}

pub async fn create_patient_allergy(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
    input: AllergyInput,
) -> Result<(AllergyView, String), DomainError> {
    let role = require_roles(
        ctx,
        &[ActorRole::Patient, ActorRole::Doctor, ActorRole::Nurse],
    )?;
    let user_id = ctx.require_user_id()?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    require_mandatory_consents(&mut tx, ctx).await?;
    // Strictly disallow writes under Read-Only Break-Glass override (AD-12)
    enforce_patient_rebac(state, &mut tx, ctx, patient_id, false).await?;

    let verified_by_doctor = if role == ActorRole::Doctor {
        ctx.doctor_id
    } else {
        None
    };

    let allergy = allergy_repo::create_patient_allergy(
        &mut tx,
        patient_id,
        user_id,
        verified_by_doctor,
        &input,
    )
    .await?;
    let etag = format_weak_etag(allergy.updated_at);

    emit_audit_log(
        &mut tx,
        ctx,
        "PHICreate",
        "Info",
        "Allergy",
        Some(allergy.id),
        Some(patient_id),
        "Success",
        json!({
            "allergen_name": allergy.allergen_name,
            "severity": allergy.severity.as_pg_str(),
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok((allergy, etag))
}

pub async fn update_patient_allergy(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
    allergy_id: Uuid,
    input: AllergyInput,
) -> Result<(AllergyView, String), DomainError> {
    let role = require_roles(
        ctx,
        &[ActorRole::Patient, ActorRole::Doctor, ActorRole::Nurse],
    )?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    require_mandatory_consents(&mut tx, ctx).await?;
    enforce_patient_rebac(state, &mut tx, ctx, patient_id, false).await?;

    let verified_by_doctor = if role == ActorRole::Doctor {
        ctx.doctor_id
    } else {
        None
    };

    let allergy = allergy_repo::update_patient_allergy(
        &mut tx,
        patient_id,
        allergy_id,
        ctx.if_match.as_deref(),
        verified_by_doctor,
        &input,
    )
    .await?;
    let etag = format_weak_etag(allergy.updated_at);

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "Allergy",
        Some(allergy.id),
        Some(patient_id),
        "Success",
        json!({
            "allergen_name": allergy.allergen_name,
            "severity": allergy.severity.as_pg_str(),
            "status": allergy.status.as_pg_str(),
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok((allergy, etag))
}

pub async fn refute_patient_allergy(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
    allergy_id: Uuid,
) -> Result<(), DomainError> {
    require_roles(
        ctx,
        &[ActorRole::Patient, ActorRole::Doctor, ActorRole::Nurse],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    require_mandatory_consents(&mut tx, ctx).await?;
    enforce_patient_rebac(state, &mut tx, ctx, patient_id, false).await?;

    allergy_repo::refute_patient_allergy(&mut tx, patient_id, allergy_id).await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Warning",
        "Allergy",
        Some(allergy_id),
        Some(patient_id),
        "Success",
        json!({ "status": "Refuted" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(())
}
