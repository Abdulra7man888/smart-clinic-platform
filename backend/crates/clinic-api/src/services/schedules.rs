//! Doctor Schedule Templates, Overrides, Physical Rooms, Room Board & Master Calendar Service
//! (`SCR-029`, `SCR-044`, `SCR-046`).

use crate::{middleware::guards::require_roles, services::realtime_events, state::AppState};
use chrono::{DateTime, NaiveDate, Utc};
use clinic_domain::identity_tenancy::org_models::RoomView;
use clinic_domain::scheduling::{
    fsm::RoomStatus,
    models::{
        MasterCalendarResponse, RoomBoardResponse, ScheduleOverrideInput, ScheduleOverrideView,
        ScheduleTemplateInput, ScheduleTemplateView,
    },
};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
};
use clinic_infra::{
    db::emit_audit_log,
    repos::{room_board_repo, schedule_template_repo, slot_cache},
};
use serde_json::json;
use uuid::Uuid;

fn resolve_target_doctor_id(
    ctx: &RequestContext,
    raw_doctor_id: &str,
    write_action: bool,
) -> Result<Uuid, DomainError> {
    let role = require_roles(
        ctx,
        if write_action {
            &[ActorRole::Doctor, ActorRole::Admin]
        } else {
            &[
                ActorRole::Doctor,
                ActorRole::Receptionist,
                ActorRole::Nurse,
                ActorRole::Admin,
            ]
        },
    )?;

    if raw_doctor_id.eq_ignore_ascii_case("me") {
        return ctx.doctor_id.ok_or_else(|| DomainError::RebacForbidden {
            detail: "Active doctor profile required for `me` schedule endpoint".to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }

    let parsed = Uuid::parse_str(raw_doctor_id).map_err(|_| {
        DomainError::validation_field(
            "doctorId",
            "INVALID_DOCTOR_ID",
            "doctorId must be a valid UUID or `me`",
        )
    })?;

    if role == ActorRole::Doctor && !ctx.is_platform_admin && ctx.doctor_id != Some(parsed) {
        return Err(DomainError::RebacForbidden {
            detail: "Doctors may only manage their own schedule templates".to_string(),
            break_glass_eligible: false,
            target_patient_id: None,
        });
    }

    Ok(parsed)
}

pub async fn list_schedule_templates(
    state: &AppState,
    ctx: &RequestContext,
    raw_doctor_id: &str,
) -> Result<Vec<ScheduleTemplateView>, DomainError> {
    let doctor_id = resolve_target_doctor_id(ctx, raw_doctor_id, false)?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let items =
        schedule_template_repo::list_schedule_templates(&mut tx, doctor_id, ctx.clinic_id).await?;
    let _ = tx.rollback().await;
    Ok(items)
}

pub async fn create_schedule_template(
    state: &AppState,
    ctx: &RequestContext,
    raw_doctor_id: &str,
    input: ScheduleTemplateInput,
) -> Result<ScheduleTemplateView, DomainError> {
    let doctor_id = resolve_target_doctor_id(ctx, raw_doctor_id, true)?;
    let clinic_id = ctx.require_clinic_id()?;
    let (start_time, end_time) = input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let tmpl = schedule_template_repo::create_schedule_template(
        &mut tx, clinic_id, doctor_id, &input, start_time, end_time,
    )
    .await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "ScheduleTemplate",
        Some(tmpl.id),
        None,
        "Success",
        json!({ "action": "create_schedule_template", "doctor_id": doctor_id, "day_of_week": tmpl.day_of_week }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    slot_cache::invalidate_doctor_slots_cache(state.cache.as_ref(), doctor_id).await;
    Ok(tmpl)
}

pub async fn update_schedule_template(
    state: &AppState,
    ctx: &RequestContext,
    raw_doctor_id: &str,
    template_id: Uuid,
    input: ScheduleTemplateInput,
) -> Result<ScheduleTemplateView, DomainError> {
    let doctor_id = resolve_target_doctor_id(ctx, raw_doctor_id, true)?;
    let clinic_id = ctx.require_clinic_id()?;
    let (start_time, end_time) = input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let tmpl = schedule_template_repo::update_schedule_template(
        &mut tx,
        clinic_id,
        doctor_id,
        template_id,
        &input,
        start_time,
        end_time,
    )
    .await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "ScheduleTemplate",
        Some(tmpl.id),
        None,
        "Success",
        json!({ "action": "update_schedule_template", "doctor_id": doctor_id }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    slot_cache::invalidate_doctor_slots_cache(state.cache.as_ref(), doctor_id).await;
    Ok(tmpl)
}

pub async fn delete_schedule_template(
    state: &AppState,
    ctx: &RequestContext,
    raw_doctor_id: &str,
    template_id: Uuid,
) -> Result<(), DomainError> {
    let doctor_id = resolve_target_doctor_id(ctx, raw_doctor_id, true)?;
    let clinic_id = ctx.require_clinic_id()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let deleted = schedule_template_repo::soft_delete_schedule_template(
        &mut tx,
        clinic_id,
        doctor_id,
        template_id,
    )
    .await?;
    if !deleted {
        let _ = tx.rollback().await;
        return Err(DomainError::NotFound(
            "Schedule template not found".to_string(),
        ));
    }
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "ScheduleTemplate",
        Some(template_id),
        None,
        "Success",
        json!({ "action": "delete_schedule_template", "doctor_id": doctor_id }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    slot_cache::invalidate_doctor_slots_cache(state.cache.as_ref(), doctor_id).await;
    Ok(())
}

pub async fn list_schedule_overrides(
    state: &AppState,
    ctx: &RequestContext,
    date_from: Option<NaiveDate>,
    date_to: Option<NaiveDate>,
) -> Result<Vec<ScheduleOverrideView>, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| DomainError::RebacForbidden {
        detail: "Doctor profile required".to_string(),
        break_glass_eligible: false,
        target_patient_id: None,
    })?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let items =
        schedule_template_repo::list_schedule_overrides(&mut tx, doctor_id, date_from, date_to)
            .await?;
    let _ = tx.rollback().await;
    Ok(items)
}

pub async fn create_schedule_override(
    state: &AppState,
    ctx: &RequestContext,
    input: ScheduleOverrideInput,
) -> Result<ScheduleOverrideView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| DomainError::RebacForbidden {
        detail: "Doctor profile required".to_string(),
        break_glass_eligible: false,
        target_patient_id: None,
    })?;
    let clinic_id = ctx.require_clinic_id()?;
    let (start_time, end_time) = input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let ov = schedule_template_repo::create_schedule_override(
        &mut tx, clinic_id, doctor_id, &input, start_time, end_time,
    )
    .await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "SystemConfigChanged",
        "Info",
        "ScheduleOverride",
        Some(ov.id),
        None,
        "Success",
        json!({ "action": "create_schedule_override", "override_date": ov.override_date.to_string(), "is_available": ov.is_available }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    slot_cache::invalidate_doctor_slots_cache(state.cache.as_ref(), doctor_id).await;
    Ok(ov)
}

pub async fn delete_schedule_override(
    state: &AppState,
    ctx: &RequestContext,
    override_id: Uuid,
) -> Result<(), DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| DomainError::RebacForbidden {
        detail: "Doctor profile required".to_string(),
        break_glass_eligible: false,
        target_patient_id: None,
    })?;
    let clinic_id = ctx.require_clinic_id()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let deleted = schedule_template_repo::delete_schedule_override(
        &mut tx,
        clinic_id,
        doctor_id,
        override_id,
    )
    .await?;
    if !deleted {
        let _ = tx.rollback().await;
        return Err(DomainError::NotFound(
            "Schedule override not found".to_string(),
        ));
    }
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    slot_cache::invalidate_doctor_slots_cache(state.cache.as_ref(), doctor_id).await;
    Ok(())
}

// =============================================================================
// Physical Rooms, Room Board & Master Calendar
// =============================================================================

pub async fn list_rooms(
    state: &AppState,
    ctx: &RequestContext,
    branch_id: Uuid,
) -> Result<Vec<RoomView>, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Receptionist,
            ActorRole::Nurse,
            ActorRole::Doctor,
            ActorRole::Admin,
        ],
    )?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let rooms = room_board_repo::list_active_rooms(&mut tx, clinic_id, branch_id).await?;
    let _ = tx.rollback().await;
    Ok(rooms)
}

pub async fn update_room_status(
    state: &AppState,
    ctx: &RequestContext,
    room_id: Uuid,
    new_status: RoomStatus,
    if_match: Option<&str>,
) -> Result<(RoomView, String), DomainError> {
    require_roles(
        ctx,
        &[ActorRole::Receptionist, ActorRole::Nurse, ActorRole::Admin],
    )?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let room =
        room_board_repo::update_room_status(&mut tx, clinic_id, room_id, new_status, if_match)
            .await?;
    let etag = room_board_repo::room_etag(&room);
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    realtime_events::publish_room_status_changed(
        &state.realtime,
        room.branch_id,
        room.id,
        &room.room_number,
        &room.operational_status,
        None,
        Some(ctx.request_id),
    )
    .await;
    Ok((room, etag))
}

pub async fn get_room_board(
    state: &AppState,
    ctx: &RequestContext,
    branch_id: Uuid,
) -> Result<(RoomBoardResponse, String), DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Receptionist,
            ActorRole::Nurse,
            ActorRole::Doctor,
            ActorRole::Admin,
        ],
    )?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let res = room_board_repo::get_room_board(&mut tx, clinic_id, branch_id).await?;
    let _ = tx.rollback().await;
    Ok(res)
}

pub async fn get_master_calendar(
    state: &AppState,
    ctx: &RequestContext,
    branch_id: Uuid,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
    doctor_id: Option<Uuid>,
) -> Result<MasterCalendarResponse, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Receptionist,
            ActorRole::Nurse,
            ActorRole::Doctor,
            ActorRole::Admin,
        ],
    )?;
    if end_at <= start_at {
        return Err(DomainError::validation_field(
            "end_at",
            "INVALID_TIME_RANGE",
            "end_at must be strictly after start_at",
        ));
    }
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let res = room_board_repo::get_master_calendar(
        &mut tx, clinic_id, branch_id, start_at, end_at, doctor_id,
    )
    .await?;
    let _ = tx.rollback().await;
    Ok(res)
}
