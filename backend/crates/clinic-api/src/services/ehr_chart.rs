//! Application services for Unified Longitudinal Patient Chart (`SCR-037B`)
//! and Chronological Patient Timeline (`SCR-020`).

use crate::{
    middleware::guards::{enforce_patient_rebac, require_mandatory_consents, require_roles},
    state::AppState,
};
use clinic_domain::{
    ehr_clinical::chart::{
        PatientLongitudinalChartView, PatientTimelineResponse, TimelineCursor, TimelineItemType,
    },
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
    },
};
use clinic_infra::{
    db::emit_audit_log,
    repos::{
        allergy_repo, attachment_repo, break_glass_repo, ehr_chart_repo, ehr_timeline_repo,
        patient_repo,
    },
};
use serde_json::json;
use uuid::Uuid;

pub async fn get_patient_longitudinal_chart(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
) -> Result<PatientLongitudinalChartView, DomainError> {
    require_roles(
        ctx,
        &[ActorRole::Doctor, ActorRole::Nurse, ActorRole::Admin],
    )?;

    let mut tx = state.db.begin_tx(ctx).await?;
    enforce_patient_rebac(state, &mut tx, ctx, patient_id, true).await?;

    let patient =
        patient_repo::get_patient_profile(&mut tx, state.adapters.cipher.as_ref(), patient_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Patient not found".to_string()))?;

    let allergies = allergy_repo::list_patient_allergies(&mut tx, patient_id).await?;
    let bundle = ehr_chart_repo::load_patient_clinical_bundle(&mut tx, patient_id).await?;
    let attachments = attachment_repo::list_patient_attachments(&mut tx, patient_id, 50).await?;

    let via_break_glass = ctx.break_glass_patient_id == Some(patient_id);
    let break_glass_banner = if via_break_glass {
        if let Some(bg_id) = ctx.break_glass_event_id {
            break_glass_repo::get_break_glass_banner(&mut tx, bg_id, patient_id).await?
        } else {
            None
        }
    } else {
        None
    };

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIRead",
        if via_break_glass { "Warning" } else { "Info" },
        "PatientChart",
        Some(patient_id),
        Some(patient_id),
        "Success",
        json!({
            "via_break_glass": via_break_glass,
            "break_glass_event_id": ctx.break_glass_event_id,
            "encounter_count": bundle.encounters.len(),
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(PatientLongitudinalChartView {
        patient,
        allergies,
        encounters: bundle.encounters,
        active_prescriptions: bundle.active_prescriptions,
        recent_lab_orders: bundle.recent_lab_orders,
        attachments,
        is_read_only: via_break_glass,
        break_glass_banner,
    })
}

pub async fn get_patient_timeline(
    state: &AppState,
    ctx: &RequestContext,
    patient_id: Uuid,
    item_type_raw: Option<&str>,
    cursor_raw: Option<&str>,
    limit: i64,
) -> Result<PatientTimelineResponse, DomainError> {
    require_roles(
        ctx,
        &[
            ActorRole::Patient,
            ActorRole::Doctor,
            ActorRole::Nurse,
            ActorRole::Admin,
        ],
    )?;

    let item_type = item_type_raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(TimelineItemType::parse_filter)
        .transpose()?;

    let cursor = cursor_raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(TimelineCursor::decode)
        .transpose()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    require_mandatory_consents(&mut tx, ctx).await?;
    enforce_patient_rebac(state, &mut tx, ctx, patient_id, true).await?;

    let response =
        ehr_timeline_repo::get_patient_timeline(&mut tx, patient_id, item_type, cursor, limit)
            .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIRead",
        "Info",
        "PatientTimeline",
        Some(patient_id),
        Some(patient_id),
        "Success",
        json!({
            "item_type": item_type.map(TimelineItemType::as_str),
            "returned_count": response.data.len(),
            "via_break_glass": ctx.break_glass_patient_id == Some(patient_id),
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    Ok(response)
}
