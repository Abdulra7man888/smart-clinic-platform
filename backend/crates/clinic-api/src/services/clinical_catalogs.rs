//! Application services for Clinical Catalogs (`SCR-059`, `SCR-033`):
//! Formulary Drugs, Clinical Note Templates, and Triage Questionnaires.

use crate::{middleware::guards::require_roles, state::AppState};
use clinic_domain::{
    ehr_clinical::{
        catalogs::{ClinicalNoteTemplateInput, ClinicalNoteTemplateView, TriageQuestionnaireInput},
        triage::TriageQuestionnaireView,
    },
    prescriptions_labs::formulary::{
        validate_formulary_search_query, FormularyDrugInput, FormularyDrugView,
    },
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
        pagination::CursorPageMeta,
    },
};
use clinic_infra::{db::emit_audit_log, repos::clinical_catalog_repo};
use serde_json::json;
use uuid::Uuid;

fn resolve_catalog_write_clinic_id(ctx: &RequestContext) -> Result<Option<Uuid>, DomainError> {
    if ctx.is_platform_admin {
        Ok(ctx.clinic_id)
    } else {
        Ok(Some(ctx.require_clinic_id()?))
    }
}

// -----------------------------------------------------------------------------
// 1. Formulary Drugs
// -----------------------------------------------------------------------------

pub async fn list_admin_formulary_drugs(
    state: &AppState,
    ctx: &RequestContext,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<FormularyDrugView>, CursorPageMeta), DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    if !ctx.is_platform_admin {
        ctx.require_clinic_id()?;
    }
    let mut tx = state.db.begin_tx(ctx).await?;
    let result = clinical_catalog_repo::list_admin_formulary_drugs(&mut tx, cursor, limit).await?;
    let _ = tx.rollback().await;
    Ok(result)
}

pub async fn search_formulary_drugs(
    state: &AppState,
    ctx: &RequestContext,
    raw_query: &str,
    limit: i64,
) -> Result<Vec<FormularyDrugView>, DomainError> {
    require_roles(
        ctx,
        &[ActorRole::Doctor, ActorRole::Nurse, ActorRole::Admin],
    )?;
    let query = validate_formulary_search_query(raw_query)?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let drugs = clinical_catalog_repo::search_formulary_drugs(&mut tx, &query, limit).await?;
    let _ = tx.rollback().await;
    Ok(drugs)
}

pub async fn create_formulary_drug(
    state: &AppState,
    ctx: &RequestContext,
    input: FormularyDrugInput,
) -> Result<FormularyDrugView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let clinic_id = resolve_catalog_write_clinic_id(ctx)?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let drug = clinical_catalog_repo::create_formulary_drug(&mut tx, clinic_id, &input).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "FormularyDrug",
        Some(drug.id),
        None,
        "Success",
        json!({
            "action": "create_formulary_drug",
            "generic_name": drug.generic_name,
            "sfda_code": drug.sfda_code,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(drug)
}

pub async fn update_formulary_drug(
    state: &AppState,
    ctx: &RequestContext,
    drug_id: Uuid,
    input: FormularyDrugInput,
) -> Result<FormularyDrugView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    if !ctx.is_platform_admin {
        ctx.require_clinic_id()?;
    }
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let drug = clinical_catalog_repo::update_formulary_drug(&mut tx, drug_id, &input).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "FormularyDrug",
        Some(drug.id),
        None,
        "Success",
        json!({
            "action": "update_formulary_drug",
            "generic_name": drug.generic_name,
            "is_active": drug.is_active,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(drug)
}

// -----------------------------------------------------------------------------
// 2. Clinical Note Templates
// -----------------------------------------------------------------------------

pub async fn list_clinical_note_templates(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<Vec<ClinicalNoteTemplateView>, DomainError> {
    require_roles(
        ctx,
        &[ActorRole::Admin, ActorRole::Doctor, ActorRole::Nurse],
    )?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let templates = clinical_catalog_repo::list_clinical_note_templates(&mut tx).await?;
    let _ = tx.rollback().await;
    Ok(templates)
}

pub async fn create_clinical_note_template(
    state: &AppState,
    ctx: &RequestContext,
    input: ClinicalNoteTemplateInput,
) -> Result<ClinicalNoteTemplateView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let clinic_id = resolve_catalog_write_clinic_id(ctx)?;
    let user_id = ctx.require_user_id()?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    clinical_catalog_repo::verify_department_in_clinic(&mut tx, clinic_id, input.department_id)
        .await?;
    let tmpl =
        clinical_catalog_repo::create_clinical_note_template(&mut tx, clinic_id, user_id, &input)
            .await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "ClinicalNoteTemplate",
        Some(tmpl.id),
        None,
        "Success",
        json!({ "action": "create_clinical_note_template", "name": tmpl.name }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(tmpl)
}

pub async fn update_clinical_note_template(
    state: &AppState,
    ctx: &RequestContext,
    template_id: Uuid,
    input: ClinicalNoteTemplateInput,
) -> Result<ClinicalNoteTemplateView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    if !ctx.is_platform_admin {
        ctx.require_clinic_id()?;
    }
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    clinical_catalog_repo::verify_department_in_clinic(&mut tx, ctx.clinic_id, input.department_id)
        .await?;
    let tmpl =
        clinical_catalog_repo::update_clinical_note_template(&mut tx, template_id, &input).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "ClinicalNoteTemplate",
        Some(tmpl.id),
        None,
        "Success",
        json!({
            "action": "update_clinical_note_template",
            "name": tmpl.name,
            "is_active": tmpl.is_active,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(tmpl)
}

pub async fn delete_clinical_note_template(
    state: &AppState,
    ctx: &RequestContext,
    template_id: Uuid,
) -> Result<(), DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    if !ctx.is_platform_admin {
        ctx.require_clinic_id()?;
    }

    let mut tx = state.db.begin_tx(ctx).await?;
    clinical_catalog_repo::soft_delete_clinical_note_template(&mut tx, template_id).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Warning",
        "ClinicalNoteTemplate",
        Some(template_id),
        None,
        "Success",
        json!({ "action": "delete_clinical_note_template" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(())
}

// -----------------------------------------------------------------------------
// 3. Triage Questionnaires
// -----------------------------------------------------------------------------

pub async fn list_admin_triage_questionnaires(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<Vec<TriageQuestionnaireView>, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    if !ctx.is_platform_admin {
        ctx.require_clinic_id()?;
    }
    let mut tx = state.db.begin_tx(ctx).await?;
    let items = clinical_catalog_repo::list_admin_triage_questionnaires(&mut tx).await?;
    let _ = tx.rollback().await;
    Ok(items)
}

pub async fn create_triage_questionnaire(
    state: &AppState,
    ctx: &RequestContext,
    input: TriageQuestionnaireInput,
) -> Result<TriageQuestionnaireView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let clinic_id = resolve_catalog_write_clinic_id(ctx)?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    clinical_catalog_repo::verify_department_in_clinic(&mut tx, clinic_id, input.department_id)
        .await?;
    let q = clinical_catalog_repo::create_triage_questionnaire(&mut tx, clinic_id, &input).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "TriageQuestionnaire",
        Some(q.id),
        None,
        "Success",
        json!({ "action": "create_triage_questionnaire", "name": q.name, "version": q.version }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(q)
}

pub async fn update_triage_questionnaire(
    state: &AppState,
    ctx: &RequestContext,
    questionnaire_id: Uuid,
    input: TriageQuestionnaireInput,
) -> Result<TriageQuestionnaireView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    if !ctx.is_platform_admin {
        ctx.require_clinic_id()?;
    }
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    clinical_catalog_repo::verify_department_in_clinic(&mut tx, ctx.clinic_id, input.department_id)
        .await?;
    let q = clinical_catalog_repo::update_triage_questionnaire(&mut tx, questionnaire_id, &input)
        .await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "TriageQuestionnaire",
        Some(q.id),
        None,
        "Success",
        json!({
            "action": "update_triage_questionnaire",
            "name": q.name,
            "version": q.version,
            "is_active": q.is_active,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(q)
}

pub async fn delete_triage_questionnaire(
    state: &AppState,
    ctx: &RequestContext,
    questionnaire_id: Uuid,
) -> Result<(), DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    if !ctx.is_platform_admin {
        ctx.require_clinic_id()?;
    }

    let mut tx = state.db.begin_tx(ctx).await?;
    clinical_catalog_repo::soft_delete_triage_questionnaire(&mut tx, questionnaire_id).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Warning",
        "TriageQuestionnaire",
        Some(questionnaire_id),
        None,
        "Success",
        json!({ "action": "delete_triage_questionnaire" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(())
}
