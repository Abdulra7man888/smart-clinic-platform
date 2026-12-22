//! Store-and-Forward Asynchronous E-Visit Application Service (`SCR-018`, `SCR-035`, `FR-7.1`).
//! Orchestrates RBAC/ReBAC, severity-based SLA strategy, idempotent submission, batched
//! attachment linking, atomic encounter creation on doctor response, outbox notifications,
//! and immutable audit logging.

use crate::{
    middleware::guards::{require_mandatory_consents, require_roles},
    state::AppState,
};
use chrono::Utc;
use clinic_domain::consultations_media::{
    async_visits::{
        compute_sla_due_at, generate_consultation_number, AsyncConsultationStatus,
        AsyncConsultationView, CreateAsyncConsultationRequest, RespondAsyncConsultationRequest,
    },
    follow_up::DEFAULT_FOLLOW_UP_WINDOW_DAYS,
};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
    outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
    pagination::CursorPageMeta,
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::{
        async_consultation_repo::{self, ListAsyncConsultationsFilter, NewAsyncConsultationParams},
        rebac_repo,
    },
};
use serde_json::json;
use uuid::Uuid;

const ASYNC_IDEM_TTL_SECONDS: u64 = 86_400;

/// `GET /async-consultations` — List E-Visits scoped to Patient, Doctor (`assigned_to=me`), or Admin.
pub async fn list_async_consultations(
    state: &AppState,
    ctx: &RequestContext,
    assigned_to: Option<&str>,
    status: Option<AsyncConsultationStatus>,
    cursor: Option<Uuid>,
    limit: Option<i64>,
) -> Result<(Vec<AsyncConsultationView>, CursorPageMeta), DomainError> {
    let role = require_roles(
        ctx,
        &[ActorRole::Patient, ActorRole::Doctor, ActorRole::Admin],
    )?;

    if let Some(raw_assigned) = assigned_to {
        if raw_assigned != "me" {
            return Err(DomainError::validation_field(
                "assigned_to",
                "INVALID_ASSIGNED_TO",
                "assigned_to only accepts 'me'",
            ));
        }
    }

    let filter = match role {
        ActorRole::Patient => {
            let pid = ctx.patient_id.ok_or_else(|| {
                DomainError::Validation("Active patient profile required".to_string())
            })?;
            ListAsyncConsultationsFilter {
                clinic_id: None,
                patient_id: Some(pid),
                doctor_id: None,
                status,
                cursor,
                limit: limit.unwrap_or(20),
            }
        }
        ActorRole::Doctor => {
            let clinic_id = ctx.require_clinic_id()?;
            let doctor_id = ctx.doctor_id.ok_or_else(|| DomainError::RebacForbidden {
                detail: "Doctor profile required to list E-Visit queue".to_string(),
                break_glass_eligible: false,
                target_patient_id: None,
            })?;
            // Doctors always view E-Visits assigned to them (whether assigned_to=me or omitted).
            let _ = assigned_to;
            ListAsyncConsultationsFilter {
                clinic_id: Some(clinic_id),
                patient_id: None,
                doctor_id: Some(doctor_id),
                status,
                cursor,
                limit: limit.unwrap_or(20),
            }
        }
        ActorRole::Admin => {
            let clinic_id = ctx.require_clinic_id()?;
            ListAsyncConsultationsFilter {
                clinic_id: Some(clinic_id),
                patient_id: None,
                doctor_id: None,
                status,
                cursor,
                limit: limit.unwrap_or(20),
            }
        }
        _ => unreachable!(),
    };

    let mut tx = state.db.begin_tx(ctx).await?;
    let res = async_consultation_repo::list_async_consultations_keyset(&mut tx, &filter).await?;
    let _ = tx.rollback().await;
    Ok(res)
}

/// `POST /async-consultations` — Patient submits an async E-Visit with optional attachments.
pub async fn submit_async_consultation(
    state: &AppState,
    ctx: &RequestContext,
    req: CreateAsyncConsultationRequest,
) -> Result<AsyncConsultationView, DomainError> {
    require_roles(ctx, &[ActorRole::Patient])?;
    req.validate()?;
    let patient_id = ctx.patient_id.ok_or_else(|| {
        DomainError::Validation("Active patient profile required to submit an E-Visit".to_string())
    })?;

    // Optional Idempotency-Key deduplication via Redis/in-memory cache.
    let idem_cache_key = ctx
        .idempotency_key
        .as_deref()
        .map(str::trim)
        .filter(|s| s.len() >= 8)
        .map(|k| format!("idem:async_consult:{patient_id}:{k}"));

    if let Some(ref cache_key) = idem_cache_key {
        if let Some(raw_id) = state.cache.get_string(cache_key).await {
            if let Ok(existing_id) = Uuid::parse_str(&raw_id) {
                let mut tx = state.db.begin_tx(ctx).await?;
                if let Some(existing) =
                    async_consultation_repo::get_async_consultation_by_id(&mut tx, existing_id)
                        .await?
                {
                    let _ = tx.rollback().await;
                    if existing.patient_id == patient_id && existing.doctor_id == req.doctor_id {
                        return Ok(existing);
                    }
                    return Err(DomainError::IdempotencyConflict(
                        "Idempotency-Key was already used for a different E-Visit".to_string(),
                    ));
                }
                let _ = tx.rollback().await;
            }
        }
    }

    // Verify clinic, branch, optional department, and verified doctor in read-only discovery tx.
    let mut ro_tx = state.db.begin_public_read_only_tx().await?;
    async_consultation_repo::verify_async_targets(
        &mut ro_tx,
        req.clinic_id,
        req.branch_id,
        req.department_id,
        req.doctor_id,
    )
    .await?;
    let _ = ro_tx.rollback().await;

    // Bind target clinic_id in tx context so outbox/audit records carry the clinic scope.
    let mut write_ctx = ctx.clone();
    write_ctx.clinic_id = Some(req.clinic_id);
    let mut tx = state.db.begin_tx(&write_ctx).await?;

    require_mandatory_consents(&mut tx, &write_ctx).await?;

    let submitted_at = Utc::now();
    let sla_due_at = compute_sla_due_at(req.severity, submitted_at);
    let id = Uuid::now_v7();
    let consultation_number = generate_consultation_number(id);

    let created = async_consultation_repo::insert_async_consultation(
        &mut tx,
        &NewAsyncConsultationParams {
            id,
            clinic_id: req.clinic_id,
            branch_id: req.branch_id,
            department_id: req.department_id,
            patient_id,
            doctor_id: req.doctor_id,
            consultation_number,
            chief_complaint: req.chief_complaint.trim().to_string(),
            symptom_description: req.symptom_description.trim().to_string(),
            symptom_duration: req
                .symptom_duration
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string),
            severity: req.severity,
            sla_due_at,
            submitted_at,
        },
    )
    .await?;

    if !req.attachment_ids.is_empty() {
        let mut unique_ids = req.attachment_ids.clone();
        unique_ids.sort_unstable();
        unique_ids.dedup();
        let linked = async_consultation_repo::link_attachments_to_async_consultation(
            &mut tx,
            created.id,
            req.clinic_id,
            patient_id,
            &unique_ids,
        )
        .await?;
        if linked != unique_ids.len() as u64 {
            return Err(DomainError::validation_field(
                "attachment_ids",
                "INVALID_ATTACHMENTS",
                "One or more attachments were not found, belong to another patient, or are already linked",
            ));
        }
    }

    enqueue_outbox(
        &mut tx,
        &NewOutboxEvent {
            clinic_id: Some(req.clinic_id),
            topic: topics::NOTIFICATION_DISPATCH.to_string(),
            payload: serde_json::to_value(OutboxPayloadEnvelope::v1(
                Some(ctx.request_id),
                json!({
                    "kind": "async_consultation_submitted",
                    "async_consultation_id": created.id,
                    "doctor_id": created.doctor_id,
                    "patient_id": created.patient_id,
                    "severity": created.severity.as_pg_str(),
                    "sla_due_at": created.sla_due_at,
                }),
            ))
            .unwrap_or_else(|_| json!({})),
            idempotency_key: Some(format!("async-submitted:{}", created.id)),
        },
    )
    .await?;

    emit_audit_log(
        &mut tx,
        &write_ctx,
        "PHICreate",
        "Info",
        "AsyncConsultation",
        Some(created.id),
        Some(patient_id),
        "Success",
        json!({
            "consultation_number": created.consultation_number,
            "doctor_id": created.doctor_id,
            "severity": created.severity.as_pg_str(),
            "attachment_count": req.attachment_ids.len(),
        }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    if let Some(cache_key) = idem_cache_key {
        state
            .cache
            .set_string(&cache_key, created.id.to_string(), ASYNC_IDEM_TTL_SECONDS)
            .await;
    }

    Ok(created)
}

/// `GET /async-consultations/{id}` — View E-Visit details, enforcing strict RBAC/ReBAC.
pub async fn get_async_consultation(
    state: &AppState,
    ctx: &RequestContext,
    id: Uuid,
) -> Result<AsyncConsultationView, DomainError> {
    let role = require_roles(
        ctx,
        &[ActorRole::Patient, ActorRole::Doctor, ActorRole::Admin],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let item = async_consultation_repo::get_async_consultation_by_id(&mut tx, id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Async consultation not found".to_string()))?;

    authorize_async_read(&mut tx, ctx, role, &item).await?;
    let _ = tx.rollback().await;
    Ok(item)
}

/// `POST /async-consultations/{id}/respond` — Assigned Doctor responds & links an `AsyncEVisit` Encounter.
pub async fn respond_async_consultation(
    state: &AppState,
    ctx: &RequestContext,
    id: Uuid,
    req: RespondAsyncConsultationRequest,
) -> Result<AsyncConsultationView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let clean_response = req.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| DomainError::RebacForbidden {
        detail: "Doctor profile required to respond to async consultations".to_string(),
        break_glass_eligible: false,
        target_patient_id: None,
    })?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let existing = async_consultation_repo::lock_async_consultation_for_update(&mut tx, id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Async consultation not found".to_string()))?;

    if existing.clinic_id != clinic_id || existing.doctor_id != doctor_id {
        return Err(DomainError::RebacForbidden {
            detail: "Only the assigned doctor at the active clinic may respond to this E-Visit"
                .to_string(),
            break_glass_eligible: false,
            target_patient_id: Some(existing.patient_id),
        });
    }

    existing
        .status
        .transition_on_doctor_respond(req.next_status)?;

    let (updated, encounter_id) = async_consultation_repo::respond_and_link_encounter(
        &mut tx,
        &existing,
        &clean_response,
        req.next_status,
        DEFAULT_FOLLOW_UP_WINDOW_DAYS,
    )
    .await?;

    enqueue_outbox(
        &mut tx,
        &NewOutboxEvent {
            clinic_id: Some(updated.clinic_id),
            topic: topics::NOTIFICATION_DISPATCH.to_string(),
            payload: serde_json::to_value(OutboxPayloadEnvelope::v1(
                Some(ctx.request_id),
                json!({
                    "kind": "async_consultation_responded",
                    "async_consultation_id": updated.id,
                    "encounter_id": encounter_id,
                    "patient_id": updated.patient_id,
                    "status": updated.status.as_pg_str(),
                }),
            ))
            .unwrap_or_else(|_| json!({})),
            idempotency_key: Some(format!(
                "async-responded:{}:{}:{}",
                updated.id,
                updated.status.as_pg_str(),
                ctx.request_id
            )),
        },
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "AsyncConsultation",
        Some(updated.id),
        Some(updated.patient_id),
        "Success",
        json!({
            "action": "respond_async_consultation",
            "next_status": updated.status.as_pg_str(),
            "linked_encounter_id": encounter_id,
        }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(updated)
}

/// `POST /async-consultations/{id}/cancel` — Patient or Clinic Admin cancels a pending E-Visit.
pub async fn cancel_async_consultation(
    state: &AppState,
    ctx: &RequestContext,
    id: Uuid,
) -> Result<AsyncConsultationView, DomainError> {
    let role = require_roles(ctx, &[ActorRole::Patient, ActorRole::Admin])?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let existing = async_consultation_repo::lock_async_consultation_for_update(&mut tx, id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Async consultation not found".to_string()))?;

    authorize_async_read(&mut tx, ctx, role, &existing).await?;
    existing.status.transition_on_cancel()?;

    let cancelled = async_consultation_repo::mark_async_cancelled(&mut tx, id).await?;

    let mut audit_ctx = ctx.clone();
    if audit_ctx.clinic_id.is_none() {
        audit_ctx.clinic_id = Some(cancelled.clinic_id);
    }
    emit_audit_log(
        &mut tx,
        &audit_ctx,
        "PHIUpdate",
        "Info",
        "AsyncConsultation",
        Some(cancelled.id),
        Some(cancelled.patient_id),
        "Success",
        json!({ "action": "cancel_async_consultation" }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(cancelled)
}

async fn authorize_async_read(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ctx: &RequestContext,
    role: ActorRole,
    item: &AsyncConsultationView,
) -> Result<(), DomainError> {
    if ctx.is_platform_admin {
        return Ok(());
    }
    let allowed = match role {
        ActorRole::Patient => match ctx.patient_id {
            Some(pid) if pid == item.patient_id => true,
            Some(pid) => rebac_repo::patient_can_access_target(tx, pid, item.patient_id)
                .await
                .unwrap_or(false),
            None => false,
        },
        ActorRole::Doctor => {
            ctx.clinic_ids.contains(&item.clinic_id)
                && ctx.clinic_id.is_none_or(|cid| cid == item.clinic_id)
                && ctx.doctor_id == Some(item.doctor_id)
        }
        ActorRole::Admin => {
            ctx.clinic_ids.contains(&item.clinic_id)
                && ctx.clinic_id.is_none_or(|cid| cid == item.clinic_id)
        }
        _ => false,
    };
    if allowed {
        Ok(())
    } else {
        Err(DomainError::RebacForbidden {
            detail: "Not authorized to access this async consultation".to_string(),
            break_glass_eligible: false,
            target_patient_id: Some(item.patient_id),
        })
    }
}
