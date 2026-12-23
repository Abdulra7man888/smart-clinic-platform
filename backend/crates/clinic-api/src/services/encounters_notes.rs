//! Application services for Encounters, Immutable Signed Clinical Notes,
//! Append-Only Note Amendments, Diagnoses & Encounter Finalization (`SCR-031`, `SCR-032`).

use crate::{
    middleware::guards::{enforce_patient_rebac, require_mandatory_consents, require_roles},
    state::AppState,
};
use clinic_domain::{
    ehr_clinical::{
        chart::{ClinicalNoteView, DiagnosisView, EncounterDetailView, NoteAmendmentView},
        notes_encounters::{
            build_canonical_note_payload, has_signable_note_content, ClinicalNoteInput,
            DiagnosisInput, EncounterStatus, FinalizeEncounterInput, NoteAmendmentInput,
        },
    },
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
        etag::{format_weak_etag, matches_if_match},
        outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
    },
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::{ehr_chart_repo, encounter_notes_repo},
};
use serde_json::json;
use uuid::Uuid;

pub async fn get_encounter(
    state: &AppState,
    ctx: &RequestContext,
    encounter_id: Uuid,
) -> Result<EncounterDetailView, DomainError> {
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

    let header = encounter_notes_repo::get_encounter_header(&mut tx, encounter_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Encounter not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, header.patient_id, true).await?;

    let detail = ehr_chart_repo::get_encounter_detail(&mut tx, encounter_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Encounter not found".to_string()))?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIRead",
        "Info",
        "Encounter",
        Some(encounter_id),
        Some(header.patient_id),
        "Success",
        json!({ "via_break_glass": ctx.break_glass_patient_id == Some(header.patient_id) }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(detail)
}

pub async fn create_clinical_note_draft(
    state: &AppState,
    ctx: &RequestContext,
    encounter_id: Uuid,
    input: ClinicalNoteInput,
) -> Result<(ClinicalNoteView, String), DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| {
        DomainError::Validation("Doctor profile context is required to author notes".to_string())
    })?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let header = encounter_notes_repo::lock_encounter_for_update(&mut tx, encounter_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Encounter not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, header.patient_id, false).await?;
    header.status.require_open_for_authoring()?;
    encounter_notes_repo::verify_template_accessible(&mut tx, header.clinic_id, input.template_id)
        .await?;
    encounter_notes_repo::verify_ai_transcript_accessible(
        &mut tx,
        header.clinic_id,
        input.ai_transcript_id,
    )
    .await?;

    let (note, updated_at) = encounter_notes_repo::insert_clinical_note_draft(
        &mut tx,
        header.clinic_id,
        encounter_id,
        header.patient_id,
        doctor_id,
        &input,
    )
    .await?;
    let etag = format_weak_etag(updated_at);

    emit_audit_log(
        &mut tx,
        ctx,
        "PHICreate",
        "Info",
        "ClinicalNote",
        Some(note.id),
        Some(header.patient_id),
        "Success",
        json!({ "encounter_id": encounter_id, "note_type": note.note_type }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok((note, etag))
}

pub async fn update_clinical_note_draft(
    state: &AppState,
    ctx: &RequestContext,
    note_id: Uuid,
    input: ClinicalNoteInput,
) -> Result<(ClinicalNoteView, String), DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let locked = encounter_notes_repo::lock_clinical_note_for_update(&mut tx, note_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Clinical note not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, locked.patient_id, false).await?;
    if locked.encounter_status == EncounterStatus::Cancelled {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Cannot edit clinical notes on a cancelled encounter".to_string(),
            internal_detail: format!(
                "draft update blocked on Cancelled encounter {}",
                locked.encounter_id
            ),
        });
    }

    if locked.signed_at.is_some() {
        return Err(DomainError::StateMachineViolation {
            public_detail:
                "Signed clinical notes are immutable; append a versioned amendment instead"
                    .to_string(),
            internal_detail: format!("blocked draft update on signed clinical_note {note_id}"),
        });
    }

    if !matches_if_match(ctx.if_match.as_deref(), locked.updated_at) {
        return Err(DomainError::ConcurrentModification {
            current_etag: Some(format_weak_etag(locked.updated_at)),
        });
    }

    encounter_notes_repo::verify_template_accessible(&mut tx, locked.clinic_id, input.template_id)
        .await?;
    encounter_notes_repo::verify_ai_transcript_accessible(
        &mut tx,
        locked.clinic_id,
        input.ai_transcript_id,
    )
    .await?;
    let (note, updated_at) =
        encounter_notes_repo::update_clinical_note_draft(&mut tx, note_id, &input).await?;
    let etag = format_weak_etag(updated_at);

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "ClinicalNote",
        Some(note.id),
        Some(locked.patient_id),
        "Success",
        json!({ "encounter_id": locked.encounter_id }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok((note, etag))
}

pub async fn sign_clinical_note(
    state: &AppState,
    ctx: &RequestContext,
    note_id: Uuid,
) -> Result<(ClinicalNoteView, String), DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| {
        DomainError::Validation("Doctor profile context is required to sign notes".to_string())
    })?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let locked = encounter_notes_repo::lock_clinical_note_for_update(&mut tx, note_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Clinical note not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, locked.patient_id, false).await?;
    if locked.encounter_status == EncounterStatus::Cancelled {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Cannot sign a clinical note on a cancelled encounter".to_string(),
            internal_detail: format!(
                "sign blocked on Cancelled encounter {}",
                locked.encounter_id
            ),
        });
    }

    if locked.signed_at.is_some() {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Clinical note has already been signed and locked".to_string(),
            internal_detail: format!("duplicate sign attempt on clinical_note {note_id}"),
        });
    }

    if !has_signable_note_content(
        locked.subjective.as_deref(),
        locked.objective.as_deref(),
        locked.assessment.as_deref(),
        locked.plan.as_deref(),
        &locked.structured_fields,
    ) {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Cannot sign an empty clinical note; add clinical findings first"
                .to_string(),
            internal_detail: format!("empty clinical_note {note_id} sign blocked"),
        });
    }

    let canonical = build_canonical_note_payload(
        locked.encounter_id,
        locked.patient_id,
        &locked.note_type,
        locked.subjective.as_deref(),
        locked.objective.as_deref(),
        locked.assessment.as_deref(),
        locked.plan.as_deref(),
        &locked.structured_fields,
    );
    let content_sha256 = encounter_notes_repo::sha256_hex(canonical.as_bytes());
    let sig_input = format!("note:{note_id}:doctor:{doctor_id}:sha256:{content_sha256}");
    let signature_hash = state.adapters.cipher.blind_index_hmac(&sig_input)?;

    let (note, updated_at) = encounter_notes_repo::sign_clinical_note(
        &mut tx,
        note_id,
        doctor_id,
        &content_sha256,
        &signature_hash,
    )
    .await?;
    let etag = format_weak_etag(updated_at);

    emit_audit_log(
        &mut tx,
        ctx,
        "NoteSigned",
        "High",
        "ClinicalNote",
        Some(note.id),
        Some(locked.patient_id),
        "Success",
        json!({
            "encounter_id": locked.encounter_id,
            "content_sha256": content_sha256,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok((note, etag))
}

pub async fn list_note_amendments(
    state: &AppState,
    ctx: &RequestContext,
    note_id: Uuid,
) -> Result<Vec<NoteAmendmentView>, DomainError> {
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

    let meta = encounter_notes_repo::get_clinical_note_meta(&mut tx, note_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Clinical note not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, meta.patient_id, true).await?;

    let amendments = encounter_notes_repo::list_note_amendments(&mut tx, note_id).await?;
    let _ = tx.rollback().await;
    Ok(amendments)
}

pub async fn append_note_amendment(
    state: &AppState,
    ctx: &RequestContext,
    note_id: Uuid,
    input: NoteAmendmentInput,
) -> Result<NoteAmendmentView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| {
        DomainError::Validation("Doctor profile context is required to append addenda".to_string())
    })?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let locked = encounter_notes_repo::lock_clinical_note_for_update(&mut tx, note_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Clinical note not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, locked.patient_id, false).await?;

    if locked.signed_at.is_none() {
        return Err(DomainError::StateMachineViolation {
            public_detail:
                "Amendments can only be appended to signed notes; edit the draft note directly"
                    .to_string(),
            internal_detail: format!("amendment rejected for unsigned clinical_note {note_id}"),
        });
    }

    let sig_input = format!(
        "amend:{note_id}:doctor:{doctor_id}:sec:{}:reason:{}:text:{}",
        input.section_amended.as_pg_str(),
        input.reason.trim(),
        input.amendment_text.trim()
    );
    let signature_hash = state.adapters.cipher.blind_index_hmac(&sig_input)?;

    let amendment = encounter_notes_repo::insert_note_amendment(
        &mut tx,
        locked.clinic_id,
        note_id,
        doctor_id,
        &input,
        &signature_hash,
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "NoteAmended",
        "High",
        "NoteAmendment",
        Some(amendment.id),
        Some(locked.patient_id),
        "Success",
        json!({
            "clinical_note_id": note_id,
            "amendment_sequence": amendment.amendment_sequence,
            "section_amended": amendment.section_amended,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(amendment)
}

pub async fn add_encounter_diagnosis(
    state: &AppState,
    ctx: &RequestContext,
    encounter_id: Uuid,
    input: DiagnosisInput,
) -> Result<DiagnosisView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| {
        DomainError::Validation(
            "Doctor profile context is required to record diagnoses".to_string(),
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
            public_detail: "Cannot add diagnoses to a cancelled encounter".to_string(),
            internal_detail: format!("diagnosis rejected on Cancelled encounter {encounter_id}"),
        });
    }

    let diagnosis = encounter_notes_repo::insert_diagnosis(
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
        "Diagnosis",
        Some(diagnosis.id),
        Some(header.patient_id),
        "Success",
        json!({
            "encounter_id": encounter_id,
            "icd10_code": diagnosis.icd10_code,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(diagnosis)
}

pub async fn finalize_encounter(
    state: &AppState,
    ctx: &RequestContext,
    encounter_id: Uuid,
    input: FinalizeEncounterInput,
) -> Result<EncounterDetailView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let header = encounter_notes_repo::lock_encounter_for_update(&mut tx, encounter_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Encounter not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, header.patient_id, false).await?;
    header.status.require_finalizable()?;

    encounter_notes_repo::mark_encounter_finalized(
        &mut tx,
        &header,
        input.follow_up_window_days,
        input.follow_up_message_limit,
    )
    .await?;

    let detail = ehr_chart_repo::get_encounter_detail(&mut tx, encounter_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Encounter not found".to_string()))?;

    let payload = OutboxPayloadEnvelope::v1(
        Some(ctx.request_id),
        json!({
            "encounter_id": encounter_id,
            "patient_id": header.patient_id,
            "doctor_id": header.doctor_id,
            "appointment_id": header.appointment_id,
            "category": "System",
        }),
    );
    enqueue_outbox(
        &mut tx,
        &NewOutboxEvent {
            clinic_id: Some(header.clinic_id),
            topic: topics::NOTIFICATION_DISPATCH.to_string(),
            payload: serde_json::to_value(payload)
                .map_err(|e| DomainError::Internal(e.to_string()))?,
            idempotency_key: Some(format!("encounter_finalized:{encounter_id}")),
        },
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "Encounter",
        Some(encounter_id),
        Some(header.patient_id),
        "Success",
        json!({
            "action": "finalize_encounter",
            "follow_up_window_days": input.follow_up_window_days,
            "follow_up_message_limit": input.follow_up_message_limit,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(detail)
}
