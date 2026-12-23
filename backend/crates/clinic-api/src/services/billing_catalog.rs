//! Application Services for Clinic Service Pricings, Promo Codes & Subscription Plans (`SCR-054`).

use crate::{middleware::guards::require_roles, state::AppState};
use clinic_domain::{
    billing_insurance::catalog::{
        PromoCodeInput, PromoCodeView, ServicePricingInput, ServicePricingView,
        SubscriptionPlanInput, SubscriptionPlanView,
    },
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
    },
};
use clinic_infra::{
    db::emit_audit_log,
    repos::{appointment_repo, billing_catalog_repo, billing_subscription_repo},
};
use serde_json::json;
use uuid::Uuid;

pub async fn list_service_pricings(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<Vec<ServicePricingView>, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::BillingSpecialist,
            ActorRole::Admin,
            ActorRole::Receptionist,
            ActorRole::Doctor,
        ],
    )?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let rows = billing_catalog_repo::list_service_pricings(&mut tx, clinic_id).await?;
    let _ = tx.rollback().await;
    Ok(rows)
}

pub async fn create_service_pricing(
    state: &AppState,
    ctx: &RequestContext,
    input: ServicePricingInput,
) -> Result<ServicePricingView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    input.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    billing_catalog_repo::verify_pricing_scope_belongs_to_clinic(
        &mut tx,
        clinic_id,
        input.branch_id,
        input.department_id,
        input.doctor_id,
    )
    .await?;
    let (_, currency) = appointment_repo::resolve_clinic_policy(&mut tx, clinic_id).await?;
    let created =
        billing_catalog_repo::create_service_pricing(&mut tx, clinic_id, &currency, &input).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "ServicePricing",
        Some(created.id),
        None,
        "Success",
        json!({ "action": "created", "service_code": created.service_code, "unit_price": created.unit_price }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(created)
}

pub async fn update_service_pricing(
    state: &AppState,
    ctx: &RequestContext,
    id: Uuid,
    input: ServicePricingInput,
) -> Result<ServicePricingView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    input.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    billing_catalog_repo::verify_pricing_scope_belongs_to_clinic(
        &mut tx,
        clinic_id,
        input.branch_id,
        input.department_id,
        input.doctor_id,
    )
    .await?;
    let updated = billing_catalog_repo::update_service_pricing(&mut tx, clinic_id, id, &input)
        .await?
        .ok_or_else(|| DomainError::NotFound("Service pricing rule not found".to_string()))?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "ServicePricing",
        Some(updated.id),
        None,
        "Success",
        json!({ "action": "updated", "service_code": updated.service_code, "unit_price": updated.unit_price }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(updated)
}

pub async fn delete_service_pricing(
    state: &AppState,
    ctx: &RequestContext,
    id: Uuid,
) -> Result<(), DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let deleted = billing_catalog_repo::soft_delete_service_pricing(&mut tx, clinic_id, id).await?;
    if !deleted {
        let _ = tx.rollback().await;
        return Err(DomainError::NotFound(
            "Service pricing rule not found".to_string(),
        ));
    }
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "ServicePricing",
        Some(id),
        None,
        "Success",
        json!({ "action": "deleted" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(())
}

pub async fn list_promo_codes(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<Vec<PromoCodeView>, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let rows = billing_catalog_repo::list_promo_codes(&mut tx, clinic_id).await?;
    let _ = tx.rollback().await;
    Ok(rows)
}

pub async fn create_promo_code(
    state: &AppState,
    ctx: &RequestContext,
    input: PromoCodeInput,
) -> Result<PromoCodeView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    input.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let created = billing_catalog_repo::create_promo_code(&mut tx, clinic_id, &input).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "PromoCode",
        Some(created.id),
        None,
        "Success",
        json!({ "action": "created", "code": created.code }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(created)
}

pub async fn update_promo_code(
    state: &AppState,
    ctx: &RequestContext,
    id: Uuid,
    input: PromoCodeInput,
) -> Result<PromoCodeView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    input.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let updated = billing_catalog_repo::update_promo_code(&mut tx, clinic_id, id, &input)
        .await?
        .ok_or_else(|| DomainError::NotFound("Promo code not found".to_string()))?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "PromoCode",
        Some(updated.id),
        None,
        "Success",
        json!({ "action": "updated", "code": updated.code }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(updated)
}

pub async fn delete_promo_code(
    state: &AppState,
    ctx: &RequestContext,
    id: Uuid,
) -> Result<(), DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let deleted = billing_catalog_repo::soft_delete_promo_code(&mut tx, clinic_id, id).await?;
    if !deleted {
        let _ = tx.rollback().await;
        return Err(DomainError::NotFound("Promo code not found".to_string()));
    }
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "PromoCode",
        Some(id),
        None,
        "Success",
        json!({ "action": "deleted" }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(())
}

pub async fn list_clinic_subscription_plans(
    state: &AppState,
    ctx: &RequestContext,
) -> Result<Vec<SubscriptionPlanView>, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::BillingSpecialist,
            ActorRole::Admin,
            ActorRole::Receptionist,
        ],
    )?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let rows =
        billing_subscription_repo::list_clinic_subscription_plans(&mut tx, clinic_id).await?;
    let _ = tx.rollback().await;
    Ok(rows)
}

pub async fn list_public_subscription_plans(
    state: &AppState,
    clinic_id: Option<Uuid>,
) -> Result<Vec<SubscriptionPlanView>, DomainError> {
    let mut tx = state.db.begin_public_read_only_tx().await?;
    let rows =
        billing_subscription_repo::list_public_subscription_plans(&mut tx, clinic_id).await?;
    let _ = tx.rollback().await;
    Ok(rows)
}

pub async fn create_subscription_plan(
    state: &AppState,
    ctx: &RequestContext,
    input: SubscriptionPlanInput,
) -> Result<SubscriptionPlanView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    input.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let (_, currency) = appointment_repo::resolve_clinic_policy(&mut tx, clinic_id).await?;
    let created =
        billing_subscription_repo::create_subscription_plan(&mut tx, clinic_id, &currency, &input)
            .await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "SubscriptionPlan",
        Some(created.id),
        None,
        "Success",
        json!({ "action": "created", "code": created.code }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(created)
}

pub async fn update_subscription_plan(
    state: &AppState,
    ctx: &RequestContext,
    id: Uuid,
    input: SubscriptionPlanInput,
) -> Result<SubscriptionPlanView, DomainError> {
    require_roles(ctx, &[ActorRole::BillingSpecialist, ActorRole::Admin])?;
    input.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let updated =
        billing_subscription_repo::update_subscription_plan(&mut tx, clinic_id, id, &input)
            .await?
            .ok_or_else(|| DomainError::NotFound("Subscription plan not found".to_string()))?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "SubscriptionPlan",
        Some(updated.id),
        None,
        "Success",
        json!({ "action": "updated", "code": updated.code }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(updated)
}
