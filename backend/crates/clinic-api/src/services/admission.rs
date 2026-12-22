//! Atomic Patient Admission Service (`POST /appointments/{id}/admit`, `SCR-030`).
//! Transitions `Appointment: CheckedIn -> InProgress`, marks `WaitingRoomEntry -> Admitted`,
//! spawns `Encounter` + optional `VideoSession` + short-lived (`<= 15m`) LiveKit credentials,
//! recomputes remaining doctor queue positions, and broadcasts post-commit `/ws/v1` events.

use crate::{middleware::guards::require_roles, services::realtime_events, state::AppState};
use chrono::{Duration, Utc};
use clinic_domain::consultations_media::waiting_room::{
    AdmissionResponseView, LiveKitJoinCredentialsView,
};
use clinic_domain::scheduling::fsm::{AppointmentStatus, VisitType};
use clinic_domain::shared::{
    auth::{ActorRole, RequestContext},
    error::DomainError,
};
use clinic_infra::{
    db::emit_audit_log,
    repos::{admission_repo, appointment_repo, waiting_room_repo},
};
use serde_json::json;
use uuid::Uuid;

const LIVEKIT_TOKEN_TTL_SECONDS: u64 = 900; // <= 15 minutes per FR-3.2 / AD-14

/// `POST /appointments/{id}/admit` — Doctor atomically admits a `CheckedIn` patient.
pub async fn admit_appointment(
    state: &AppState,
    ctx: &RequestContext,
    appointment_id: Uuid,
) -> Result<AdmissionResponseView, DomainError> {
    let role = require_roles(ctx, &[ActorRole::Doctor, ActorRole::Admin])?;
    let user_id = ctx.require_user_id()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    // Canonical lock order: appointments -> waiting_room_entries -> encounters -> video_sessions
    let existing = appointment_repo::lock_appointment_for_update(&mut tx, appointment_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Appointment not found".to_string()))?;

    if !ctx.is_platform_admin {
        if ctx.clinic_id != Some(existing.clinic_id) {
            let _ = tx.rollback().await;
            return Err(DomainError::RebacForbidden {
                detail: "Appointment does not belong to the active clinic workspace".to_string(),
                break_glass_eligible: false,
                target_patient_id: None,
            });
        }
        if role == ActorRole::Doctor && ctx.doctor_id != Some(existing.doctor_id) {
            let _ = tx.rollback().await;
            return Err(DomainError::RebacForbidden {
                detail: "Only the assigned attending doctor can admit this patient".to_string(),
                break_glass_eligible: false,
                target_patient_id: None,
            });
        }
    }

    if existing.status != AppointmentStatus::CheckedIn {
        let _ = tx.rollback().await;
        return Err(DomainError::StateMachineViolation {
            public_detail: format!(
                "Only CheckedIn appointments can be admitted (current status: {})",
                existing.status.as_pg_str()
            ),
            internal_detail: format!(
                "admit_appointment rejected status {}",
                existing.status.as_pg_str()
            ),
        });
    }

    let prev_entry =
        waiting_room_repo::lock_entry_by_appointment_for_update(&mut tx, existing.id).await?;
    let prev_wr_status = prev_entry
        .as_ref()
        .map(|e| e.status.clone())
        .unwrap_or_else(|| "Waiting".to_string());

    let admitted_appt = admission_repo::mark_appointment_in_progress(&mut tx, existing.id).await?;
    let admitted_entry = waiting_room_repo::mark_entry_admitted(&mut tx, existing.id).await?;
    let encounter = admission_repo::create_or_get_encounter(&mut tx, &admitted_appt).await?;

    let (video_session, livekit) = if matches!(
        admitted_appt.visit_type,
        VisitType::Video | VisitType::AudioOnly
    ) {
        let doc_name = admission_repo::lookup_user_display_name(&mut tx, user_id).await?;
        let (vs, participant_id) = admission_repo::create_or_get_video_session(
            &mut tx,
            &admitted_appt,
            user_id,
            &doc_name,
        )
        .await?;
        let identity = format!("doctor:{user_id}");
        let token = state.adapters.livekit.mint_room_token(
            &vs.livekit_room_name,
            &identity,
            &doc_name,
            true,
            LIVEKIT_TOKEN_TTL_SECONDS,
        )?;
        let creds = LiveKitJoinCredentialsView {
            video_session_id: vs.id,
            livekit_url: state.config.livekit_url.clone(),
            livekit_room_name: vs.livekit_room_name.clone(),
            livekit_token: token,
            guest_ws_token: None,
            token_expires_at: Utc::now() + Duration::seconds(LIVEKIT_TOKEN_TTL_SECONDS as i64),
            participant_id,
        };
        (Some(vs), Some(creds))
    } else {
        (None, None)
    };

    let room_number = match admitted_appt.room_id {
        Some(rid) => admission_repo::lookup_room_number(&mut tx, rid).await?,
        None => None,
    };

    let remaining =
        waiting_room_repo::recompute_doctor_queue_positions(&mut tx, admitted_appt.doctor_id)
            .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHICreate",
        "Info",
        "Encounter",
        Some(encounter.id),
        Some(admitted_appt.patient_id),
        "Success",
        json!({
            "action": "admit_appointment",
            "appointment_id": admitted_appt.id,
            "encounter_id": encounter.id,
            "video_session_id": video_session.as_ref().map(|v| v.id),
        }),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    let corr = Some(ctx.request_id);
    let admitted_at = admitted_appt.admitted_at.unwrap_or_else(Utc::now);
    realtime_events::publish_patient_admitted(
        &state.realtime,
        admitted_appt.id,
        encounter.id,
        video_session.as_ref().map(|v| v.id),
        admitted_appt.visit_type.as_pg_str(),
        room_number.as_deref(),
        admitted_at,
        corr,
    )
    .await;

    if let Some(entry) = &admitted_entry {
        let urgent = encounter.triage.as_ref().is_some_and(|t| t.urgent_flag);
        realtime_events::publish_triage_board_card_updated(
            &state.realtime,
            entry,
            &prev_wr_status,
            urgent,
            corr,
        )
        .await;
    }

    realtime_events::publish_doctor_queue_reordered(
        &state.realtime,
        admitted_appt.doctor_id,
        &remaining,
        corr,
    )
    .await;

    Ok(AdmissionResponseView {
        appointment: admitted_appt,
        encounter,
        video_session,
        livekit,
    })
}
