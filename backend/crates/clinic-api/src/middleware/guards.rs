use crate::state::AppState;
use axum::http::{HeaderName, HeaderValue};
use axum::response::Response;
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
};
use clinic_infra::{
    db::emit_audit_log,
    repos::{consent_repo, rebac_repo},
};
use serde_json::json;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

pub static X_BREAK_GLASS_EXPIRES_AT: HeaderName =
    HeaderName::from_static("x-break-glass-expires-at");

/// Static RBAC guard verifying caller's role is in `allowed_roles`.
pub fn require_roles(
    ctx: &RequestContext,
    allowed_roles: &[ActorRole],
) -> Result<ActorRole, DomainError> {
    let role = ctx
        .role
        .ok_or_else(|| DomainError::Unauthorized("Authentication required".to_string()))?;
    if allowed_roles.contains(&role) || ctx.is_platform_admin {
        return Ok(role);
    }
    Err(DomainError::RebacForbidden {
        detail: "Your role is not authorized to perform this action".to_string(),
        break_glass_eligible: false,
        target_patient_id: None,
    })
}

/// Strictly enforces `PlatformAdmin` separation from Clinic `Admin` (Decision D1).
pub fn require_platform_admin(ctx: &RequestContext) -> Result<(), DomainError> {
    if ctx.is_platform_admin {
        return Ok(());
    }
    Err(DomainError::RebacForbidden {
        detail: "This action is restricted to PlatformAdmin operators".to_string(),
        break_glass_eligible: false,
        target_patient_id: None,
    })
}

/// Mandatory Digital Consent Gate (SCR-004): returns `428 CONSENT_UPDATE_REQUIRED` with
/// `pending_templates[]` whenever a Patient has unsigned active mandatory `ConsentTemplate`s.
pub async fn require_mandatory_consents(
    tx: &mut Transaction<'_, Postgres>,
    ctx: &RequestContext,
) -> Result<(), DomainError> {
    if ctx.role != Some(ActorRole::Patient) {
        return Ok(());
    }
    let Some(patient_id) = ctx.patient_id else {
        return Ok(());
    };
    let pending =
        consent_repo::get_pending_mandatory_consents(tx, patient_id, ctx.clinic_id).await?;
    if !pending.is_empty() {
        let templates_json = pending
            .into_iter()
            .filter_map(|t| serde_json::to_value(t).ok())
            .collect();
        return Err(DomainError::ConsentUpdateRequired {
            pending_templates: templates_json,
        });
    }
    Ok(())
}

/// ReBAC & Break-Glass Policy Evaluator (Section 4 step [8] + Section 5.2):
/// Verifies Patient (self/depth-1), Doctor/Nurse (care relationship or active Break-Glass),
/// Staff (clinic care relationship), or PlatformAdmin.
/// On denial, writes `ReBACDenied403` (`Warning`, `Denied`) AuditLog and returns `403 REBAC_FORBIDDEN`.
pub async fn enforce_patient_rebac(
    state: &AppState,
    tx: &mut Transaction<'_, Postgres>,
    ctx: &RequestContext,
    target_patient_id: Uuid,
    allow_break_glass: bool,
) -> Result<(), DomainError> {
    if ctx.is_platform_admin {
        return Ok(());
    }
    let role = ctx
        .role
        .ok_or_else(|| DomainError::Unauthorized("Authentication required".to_string()))?;

    let allowed = match role {
        ActorRole::Patient => {
            if let Some(pid) = ctx.patient_id {
                rebac_repo::patient_can_access_target(tx, pid, target_patient_id).await?
            } else {
                false
            }
        }
        ActorRole::Doctor | ActorRole::Nurse => {
            if allow_break_glass && ctx.break_glass_patient_id == Some(target_patient_id) {
                true
            } else if let Some(clinic_id) = ctx.clinic_id {
                rebac_repo::staff_has_patient_care_relationship(
                    tx,
                    role,
                    clinic_id,
                    ctx.doctor_id,
                    target_patient_id,
                )
                .await?
            } else {
                false
            }
        }
        ActorRole::Receptionist | ActorRole::BillingSpecialist | ActorRole::Admin => {
            if let Some(clinic_id) = ctx.clinic_id {
                rebac_repo::staff_has_patient_care_relationship(
                    tx,
                    role,
                    clinic_id,
                    None,
                    target_patient_id,
                )
                .await?
            } else {
                false
            }
        }
        ActorRole::Guest => false,
    };

    if allowed {
        return Ok(());
    }

    // Write ReBACDenied403 in an independent committed tx so the denial audit persists even when caller rolls back.
    if let Ok(mut audit_tx) = state.db.begin_tx(ctx).await {
        let _ = emit_audit_log(
            &mut audit_tx,
            ctx,
            "ReBACDenied403",
            "Warning",
            "Patient",
            Some(target_patient_id),
            Some(target_patient_id),
            "Denied",
            json!({ "break_glass_eligible": allow_break_glass && role.is_clinician() }),
        )
        .await;
        let _ = audit_tx.commit().await;
    }

    Err(DomainError::RebacForbidden {
        detail: "No authorized care relationship with the requested patient".to_string(),
        break_glass_eligible: allow_break_glass && role.is_clinician(),
        target_patient_id: if allow_break_glass && role.is_clinician() {
            Some(target_patient_id)
        } else {
            None
        },
    })
}

/// Attaches `X-Break-Glass-Expires-At` header when the response was served under Break-Glass.
pub fn attach_break_glass_header(ctx: &RequestContext, resp: &mut Response) {
    if let Some(expires_at) = ctx.break_glass_expires_at {
        if let Ok(hv) = HeaderValue::from_str(&expires_at.to_rfc3339()) {
            resp.headers_mut()
                .insert(X_BREAK_GLASS_EXPIRES_AT.clone(), hv);
        }
    }
}
