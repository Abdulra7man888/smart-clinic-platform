//! Pre-Visit Triage Questionnaire & Nurse Vitals Orchestration Service
//! (`SCR-015`, `SCR-041`, `SCR-042`).

use crate::{
    middleware::guards::{enforce_patient_rebac, require_mandatory_consents, require_roles},
    services::realtime_events,
    state::AppState,
};
use clinic_domain::{
    ehr_clinical::triage::{
        build_deterministic_intake_summary, NurseTriageUpdateInput, TriageIntakeInput,
        TriageIntakeView, TriageQuestionnaireView,
    },
    scheduling::fsm::AppointmentStatus,
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
        etag::{format_weak_etag, matches_if_match},
    },
};
use clinic_infra::{
    db::emit_audit_log,
    repos::{appointment_repo, triage_repo, waiting_room_repo},
};
use serde_json::json;
use uuid::Uuid;

pub async fn list_active_questionnaires(
    state: &AppState,
    ctx: &RequestContext,
    department_id: Option<Uuid>,
) -> Result<Vec<TriageQuestionnaireView>, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Doctor,
            ActorRole::Nurse,
            ActorRole::Receptionist,
            ActorRole::Admin,
        ],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let items =
        triage_repo::list_active_questionnaires(&mut tx, ctx.clinic_id, department_id).await?;
    let _ = tx.rollback().await;
    Ok(items)
}

pub async fn get_appointment_triage(
    state: &AppState,
    ctx: &RequestContext,
    appointment_id: Uuid,
) -> Result<(TriageIntakeView, String), DomainError> {
    let role = require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Doctor,
            ActorRole::Nurse,
            ActorRole::Receptionist,
            ActorRole::Admin,
        ],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let appt = appointment_repo::get_appointment_raw(&mut tx, appointment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Appointment not found".to_string()))?;

    enforce_appointment_triage_read_access(
        state,
        &mut tx,
        ctx,
        role,
        appt.clinic_id,
        appt.patient_id,
    )
    .await?;

    let triage = triage_repo::get_triage_by_appointment(&mut tx, appointment_id)
        .await?
        .ok_or_else(|| {
            DomainError::NotFound("Triage intake not found for this appointment".to_string())
        })?;

    if ctx.break_glass_event_id.is_some() {
        emit_audit_log(
            &mut tx,
            ctx,
            "PHIRead",
            "High",
            "TriageIntake",
            Some(triage.id),
            Some(triage.patient_id),
            "Success",
            json!({
                "appointment_id": appointment_id,
                "break_glass_event_id": ctx.break_glass_event_id,
            }),
        )
        .await?;
        tx.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
    } else {
        let _ = tx.rollback().await;
    }

    let etag = format_weak_etag(triage.updated_at);
    Ok((triage, etag))
}

pub async fn submit_patient_triage(
    state: &AppState,
    ctx: &RequestContext,
    appointment_id: Uuid,
    input: TriageIntakeInput,
) -> Result<(TriageIntakeView, String), DomainError> {
    require_roles(ctx, &[ActorRole::Patient])?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    require_mandatory_consents(&mut tx, ctx).await?;

    let appt = appointment_repo::lock_appointment_for_update(&mut tx, appointment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Appointment not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, appt.patient_id, false).await?;

    if matches!(
        appt.status,
        AppointmentStatus::Cancelled | AppointmentStatus::Completed | AppointmentStatus::NoShow
    ) {
        let _ = tx.rollback().await;
        return Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Cannot submit pre-visit triage for an appointment in {} status",
                appt.status.as_pg_str()
            ),
            internal_detail: "triage submit blocked for terminal appointment status".to_string(),
        });
    }

    if let Some(qid) = input.questionnaire_id {
        let mut q_tx = state
            .db
            .begin_tx(&RequestContext {
                clinic_id: Some(appt.clinic_id),
                ..Default::default()
            })
            .await?;
        let exists = triage_repo::verify_questionnaire_exists(&mut q_tx, qid).await?;
        let _ = q_tx.rollback().await;
        if !exists {
            let _ = tx.rollback().await;
            return Err(DomainError::validation_field(
                "questionnaire_id",
                "INVALID_QUESTIONNAIRE",
                "Referenced triage questionnaire does not exist or is inactive",
            ));
        }
    }

    if triage_repo::get_triage_by_appointment(&mut tx, appointment_id)
        .await?
        .is_some()
    {
        let _ = tx.rollback().await;
        return Err(DomainError::IdempotencyConflict(
            "Pre-visit triage intake has already been submitted for this appointment".to_string(),
        ));
    }

    let red_flags = input.assess_red_flags();
    let ai_summary = build_deterministic_intake_summary(&input, &red_flags);
    let urgent_notes = if red_flags.is_urgent {
        Some(red_flags.reasons.join("; "))
    } else {
        None
    };

    let created = triage_repo::insert_patient_triage(
        &mut tx,
        appt.clinic_id,
        appt.id,
        appt.patient_id,
        &input,
        &ai_summary,
        red_flags.is_urgent,
        urgent_notes.as_deref(),
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHICreate",
        if created.urgent_flag { "High" } else { "Info" },
        "TriageIntake",
        Some(created.id),
        Some(appt.patient_id),
        "Success",
        json!({
            "appointment_id": appt.id,
            "symptom_severity": created.symptom_severity.as_pg_str(),
            "urgent_flag": created.urgent_flag,
        }),
    )
    .await?;

    let wr_entry = waiting_room_repo::get_entry_by_appointment(&mut tx, appt.id).await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    if let Some(entry) = wr_entry {
        let corr = Some(ctx.request_id);
        realtime_events::publish_triage_board_card_updated(
            &state.realtime,
            &entry,
            &entry.status,
            created.urgent_flag,
            corr,
        )
        .await;
    }

    let etag = format_weak_etag(created.updated_at);
    Ok((created, etag))
}

pub async fn nurse_update_triage_vitals(
    state: &AppState,
    ctx: &RequestContext,
    appointment_id: Uuid,
    req: NurseTriageUpdateInput,
) -> Result<(TriageIntakeView, String), DomainError> {
    let role = require_roles(
        ctx,
        &[ActorRole::Nurse, ActorRole::Doctor, ActorRole::Admin],
    )?;
    req.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let user_id = ctx.require_user_id()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let appt = appointment_repo::lock_appointment_for_update(&mut tx, appointment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Appointment not found".to_string()))?;

    if !ctx.is_platform_admin && appt.clinic_id != clinic_id {
        let _ = tx.rollback().await;
        return Err(DomainError::RebacForbidden {
            detail: "Appointment does not belong to the active clinic workspace".to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }
    if role == ActorRole::Doctor && !ctx.is_platform_admin {
        enforce_patient_rebac(state, &mut tx, ctx, appt.patient_id, false).await?;
    }

    if let Some(qid) = req.intake.questionnaire_id {
        let mut q_tx = state
            .db
            .begin_tx(&RequestContext {
                clinic_id: Some(appt.clinic_id),
                ..Default::default()
            })
            .await?;
        let exists = triage_repo::verify_questionnaire_exists(&mut q_tx, qid).await?;
        let _ = q_tx.rollback().await;
        if !exists {
            let _ = tx.rollback().await;
            return Err(DomainError::validation_field(
                "questionnaire_id",
                "INVALID_QUESTIONNAIRE",
                "Referenced triage questionnaire does not exist or is inactive",
            ));
        }
    }

    if matches!(
        appt.status,
        AppointmentStatus::Cancelled | AppointmentStatus::NoShow
    ) {
        let _ = tx.rollback().await;
        return Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Cannot record vitals for an appointment in {} status",
                appt.status.as_pg_str()
            ),
            internal_detail: "nurse triage blocked on cancelled/no-show appointment".to_string(),
        });
    }

    let staff_id = triage_repo::resolve_staff_member_id(&mut tx, appt.clinic_id, user_id).await?;
    let red_flags = req.intake.assess_red_flags();
    let effective_urgent = req.urgent_flag.unwrap_or(red_flags.is_urgent);
    let ai_summary = build_deterministic_intake_summary(&req.intake, &red_flags);

    let existing = triage_repo::lock_triage_by_appointment_for_update(&mut tx, appt.id).await?;
    let updated = match existing {
        Some(cur) => {
            if !matches_if_match(ctx.if_match.as_deref(), cur.updated_at) {
                let current_etag = format_weak_etag(cur.updated_at);
                let _ = tx.rollback().await;
                return Err(DomainError::ConcurrentModification {
                    current_etag: Some(current_etag),
                });
            }
            triage_repo::update_nurse_triage(
                &mut tx,
                cur.id,
                staff_id,
                &req,
                &ai_summary,
                effective_urgent,
            )
            .await?
        }
        None => {
            if let Some(raw_if_match) = ctx.if_match.as_deref() {
                if raw_if_match.trim() != "*" {
                    let _ = tx.rollback().await;
                    return Err(DomainError::NotFound(
                        "Triage intake not found for this appointment".to_string(),
                    ));
                }
            }
            triage_repo::insert_nurse_triage(
                &mut tx,
                appt.clinic_id,
                appt.id,
                appt.patient_id,
                staff_id,
                &req,
                &ai_summary,
                effective_urgent,
            )
            .await?
        }
    };

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        if updated.urgent_flag { "High" } else { "Info" },
        "TriageIntake",
        Some(updated.id),
        Some(appt.patient_id),
        "Success",
        json!({
            "appointment_id": appt.id,
            "vitals_source": updated.vitals_source.as_pg_str(),
            "reviewed_by_staff_id": updated.reviewed_by_staff_id,
            "urgent_flag": updated.urgent_flag,
        }),
    )
    .await?;

    let wr_entry = waiting_room_repo::get_entry_by_appointment(&mut tx, appt.id).await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    if let Some(entry) = wr_entry {
        let corr = Some(ctx.request_id);
        realtime_events::publish_triage_readiness_updated(
            &state.realtime,
            &entry,
            updated.urgent_flag,
            updated.ai_intake_summary.is_some(),
            corr,
        )
        .await;
        realtime_events::publish_triage_board_card_updated(
            &state.realtime,
            &entry,
            &entry.status,
            updated.urgent_flag,
            corr,
        )
        .await;
    }

    let etag = format_weak_etag(updated.updated_at);
    Ok((updated, etag))
}

async fn enforce_appointment_triage_read_access(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ctx: &RequestContext,
    role: ActorRole,
    appt_clinic_id: Uuid,
    appt_patient_id: Uuid,
) -> Result<(), DomainError> {
    if ctx.is_platform_admin {
        return Ok(());
    }
    if role != ActorRole::Patient
        && ctx.break_glass_patient_id != Some(appt_patient_id)
        && ctx.clinic_id != Some(appt_clinic_id)
    {
        return Err(DomainError::RebacForbidden {
            detail: "Appointment does not belong to the active clinic workspace".to_string(),
            break_glass_eligible: role.is_clinician(),
            target_patient_id: if role.is_clinician() {
                Some(appt_patient_id)
            } else {
                None
            },
        });
    }
    enforce_patient_rebac(state, tx, ctx, appt_patient_id, true).await
}
