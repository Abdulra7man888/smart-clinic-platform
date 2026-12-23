//! Application services for Clinical Decision Support (CDS), Draft E-Prescriptions,
//! Medication Items, Cryptographic Signing & Revocation (`FR-4.5`, `FR-5.1..5.2`, `SCR-033`).

use crate::{
    middleware::guards::{enforce_patient_rebac, require_roles},
    state::AppState,
};
use chrono::{Duration, Utc};
use clinic_domain::{
    ehr_clinical::{
        chart::{PrescriptionItemView, PrescriptionView},
        notes_encounters::EncounterStatus,
    },
    prescriptions_labs::{
        cds::{evaluate_cds, CdsCheckRequest, CdsCheckResponse},
        prescriptions::{
            build_canonical_rx_payload, CreateDraftPrescriptionInput, PrescriptionItemInput,
            RevokePrescriptionInput, RevokePrescriptionResponse, SignPrescriptionInput,
            DEFAULT_PRESCRIPTION_VALIDITY_DAYS,
        },
    },
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
        outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
    },
};
use clinic_infra::{
    db::{emit_audit_log, enqueue_outbox},
    repos::{encounter_notes_repo, prescription_repo},
};
use serde_json::json;
use std::collections::HashMap;
use uuid::Uuid;

pub async fn run_cds_check(
    state: &AppState,
    ctx: &RequestContext,
    input: CdsCheckRequest,
) -> Result<CdsCheckResponse, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor, ActorRole::Nurse])?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    enforce_patient_rebac(state, &mut tx, ctx, input.patient_id, true).await?;

    let loaded =
        prescription_repo::load_cds_context(&mut tx, input.patient_id, &input.formulary_drug_ids)
            .await?;
    let _ = tx.rollback().await;

    Ok(evaluate_cds(
        &loaded.candidate_drugs,
        &loaded.active_allergies,
        &loaded.active_meds,
    ))
}

pub async fn create_draft_prescription(
    state: &AppState,
    ctx: &RequestContext,
    encounter_id: Uuid,
    input: CreateDraftPrescriptionInput,
) -> Result<PrescriptionView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| {
        DomainError::Validation("Doctor profile context is required to prescribe".to_string())
    })?;
    input.validate()?;
    if let Some(exp) = input.expires_at {
        if exp < Utc::now().date_naive() {
            return Err(DomainError::validation_field(
                "expires_at",
                "PAST_EXPIRY_DATE",
                "Prescription expiry date cannot be in the past",
            ));
        }
    }

    let mut tx = state.db.begin_tx(ctx).await?;
    let header = encounter_notes_repo::lock_encounter_for_update(&mut tx, encounter_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Encounter not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, header.patient_id, false).await?;
    if header.status == EncounterStatus::Cancelled {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Cannot author a prescription on a cancelled encounter".to_string(),
            internal_detail: format!("prescription blocked on Cancelled encounter {encounter_id}"),
        });
    }

    prescription_repo::verify_replaces_prescription(
        &mut tx,
        header.clinic_id,
        header.patient_id,
        input.replaces_prescription_id,
    )
    .await?;

    let rx_number = generate_rx_number();
    let mut rx = prescription_repo::insert_draft_prescription(
        &mut tx,
        header.clinic_id,
        encounter_id,
        header.patient_id,
        doctor_id,
        input.replaces_prescription_id,
        &rx_number,
        input.expires_at,
    )
    .await?;

    if !input.items.is_empty() {
        let drug_ids: Vec<Uuid> = input.items.iter().map(|i| i.formulary_drug_id).collect();
        let loaded =
            prescription_repo::load_cds_context(&mut tx, header.patient_id, &drug_ids).await?;
        let cds = evaluate_cds(
            &loaded.candidate_drugs,
            &loaded.active_allergies,
            &loaded.active_meds,
        );
        let drug_by_id: HashMap<Uuid, _> = loaded
            .candidate_drugs
            .into_iter()
            .map(|d| (d.id, d))
            .collect();

        let mut inserted_items = Vec::with_capacity(input.items.len());
        for item_in in &input.items {
            let drug = drug_by_id.get(&item_in.formulary_drug_id).ok_or_else(|| {
                DomainError::Internal("missing loaded formulary drug".to_string())
            })?;
            let item_alerts: Vec<_> = cds
                .alerts
                .iter()
                .filter(|a| a.formulary_drug_id == item_in.formulary_drug_id)
                .cloned()
                .collect();
            let inserted = prescription_repo::insert_prescription_item(
                &mut tx,
                header.clinic_id,
                rx.id,
                drug,
                item_in,
                &item_alerts,
            )
            .await?;
            inserted_items.push(inserted);
        }
        rx.items = inserted_items;
    }

    emit_audit_log(
        &mut tx,
        ctx,
        "PHICreate",
        "Info",
        "Prescription",
        Some(rx.id),
        Some(header.patient_id),
        "Success",
        json!({
            "encounter_id": encounter_id,
            "prescription_number": rx.prescription_number,
            "item_count": rx.items.len(),
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(rx)
}

pub async fn add_prescription_item(
    state: &AppState,
    ctx: &RequestContext,
    rx_id: Uuid,
    input: PrescriptionItemInput,
) -> Result<PrescriptionItemView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let locked = prescription_repo::lock_prescription_for_update(&mut tx, rx_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Prescription not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, locked.patient_id, false).await?;
    if locked.encounter_status == EncounterStatus::Cancelled {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Cannot modify a prescription on a cancelled encounter".to_string(),
            internal_detail: format!(
                "add item blocked on Cancelled encounter {}",
                locked.encounter_id
            ),
        });
    }
    locked.status.require_draft_for_items()?;

    let mut existing_items = prescription_repo::fetch_items_for_prescriptions(&mut tx, &[rx_id])
        .await?
        .remove(&rx_id)
        .unwrap_or_default();
    if existing_items.len() >= 25 {
        return Err(DomainError::validation_field(
            "items",
            "TOO_MANY_ITEMS",
            "A single prescription cannot exceed 25 medication items",
        ));
    }

    let mut all_drug_ids: Vec<Uuid> = existing_items
        .drain(..)
        .map(|it| it.formulary_drug_id)
        .collect();
    all_drug_ids.push(input.formulary_drug_id);

    let loaded =
        prescription_repo::load_cds_context(&mut tx, locked.patient_id, &all_drug_ids).await?;
    let cds = evaluate_cds(
        &loaded.candidate_drugs,
        &loaded.active_allergies,
        &loaded.active_meds,
    );
    let target_drug = loaded
        .candidate_drugs
        .iter()
        .find(|d| d.id == input.formulary_drug_id)
        .ok_or_else(|| {
            DomainError::validation_field(
                "formulary_drug_id",
                "INVALID_FORMULARY_DRUG",
                "Formulary drug does not exist or is inactive",
            )
        })?;
    let item_alerts: Vec<_> = cds
        .alerts
        .into_iter()
        .filter(|a| a.formulary_drug_id == input.formulary_drug_id)
        .collect();

    let item = prescription_repo::insert_prescription_item(
        &mut tx,
        locked.clinic_id,
        rx_id,
        target_drug,
        &input,
        &item_alerts,
    )
    .await?;

    emit_audit_log(
        &mut tx,
        ctx,
        "PHIUpdate",
        "Info",
        "PrescriptionItem",
        Some(item.id),
        Some(locked.patient_id),
        "Success",
        json!({ "prescription_id": rx_id, "formulary_drug_id": item.formulary_drug_id }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(item)
}

pub async fn sign_prescription(
    state: &AppState,
    ctx: &RequestContext,
    rx_id: Uuid,
    input: SignPrescriptionInput,
) -> Result<PrescriptionView, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| {
        DomainError::Validation("Doctor profile context is required to sign prescriptions".into())
    })?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let locked = prescription_repo::lock_prescription_for_update(&mut tx, rx_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Prescription not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, locked.patient_id, false).await?;
    if locked.encounter_status == EncounterStatus::Cancelled {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Cannot sign a prescription on a cancelled encounter".to_string(),
            internal_detail: format!(
                "sign Rx blocked on Cancelled encounter {}",
                locked.encounter_id
            ),
        });
    }
    locked.status.require_signable()?;

    let items = prescription_repo::fetch_items_for_prescriptions(&mut tx, &[rx_id])
        .await?
        .remove(&rx_id)
        .unwrap_or_default();
    if items.is_empty() {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Cannot sign an empty prescription; add at least one medication first"
                .to_string(),
            internal_detail: format!("empty prescription {rx_id} sign rejected"),
        });
    }

    // Re-evaluate live CDS right before permanent digital signature
    let drug_ids: Vec<Uuid> = items.iter().map(|i| i.formulary_drug_id).collect();
    let loaded = prescription_repo::load_cds_context(&mut tx, locked.patient_id, &drug_ids).await?;
    let cds = evaluate_cds(
        &loaded.candidate_drugs,
        &loaded.active_allergies,
        &loaded.active_meds,
    );

    let clean_override_reason = input
        .cds_override_reason
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if cds.has_high_severity_alerts {
        let valid_reason = clean_override_reason
            .map(|r| r.chars().count() >= 5)
            .unwrap_or(false);
        if !input.cds_override_logged || !valid_reason {
            return Err(DomainError::StateMachineViolation {
                public_detail:
                    "High-severity drug-allergy or drug-drug interaction alert requires cds_override_logged=true and a clinical justification (min. 5 chars)"
                        .to_string(),
                internal_detail: format!("CDS override required for prescription {rx_id}"),
            });
        }
    }

    let canonical = build_canonical_rx_payload(
        rx_id,
        &locked.prescription_number,
        locked.patient_id,
        doctor_id,
        &items,
    );
    let content_sha = encounter_notes_repo::sha256_hex(canonical.as_bytes());
    let sig_input = format!("rx:{rx_id}:doc:{doctor_id}:sha256:{content_sha}");
    let digital_sig = state.adapters.cipher.blind_index_hmac(&sig_input)?;
    let qr_input = format!(
        "qr:rx:{rx_id}:num:{}:sig:{digital_sig}",
        locked.prescription_number
    );
    let qr_hash = state.adapters.cipher.blind_index_hmac(&qr_input)?;
    let pdf_key = format!("clinical/{}/prescriptions/{}.pdf", locked.clinic_id, rx_id);
    let default_exp =
        (Utc::now() + Duration::days(DEFAULT_PRESCRIPTION_VALIDITY_DAYS)).date_naive();
    let effective_exp = locked.expires_at.unwrap_or(default_exp);
    if effective_exp < Utc::now().date_naive() {
        return Err(DomainError::validation_field(
            "expires_at",
            "PAST_EXPIRY_DATE",
            "Cannot sign a prescription whose expiry date is in the past",
        ));
    }

    let override_logged = cds.has_high_severity_alerts
        || (input.cds_override_logged && clean_override_reason.is_some());
    let signed = prescription_repo::sign_prescription(
        &mut tx,
        rx_id,
        &qr_hash,
        &digital_sig,
        &pdf_key,
        effective_exp,
        override_logged,
        if override_logged {
            clean_override_reason
        } else {
            None
        },
    )
    .await?;

    if override_logged {
        emit_audit_log(
            &mut tx,
            ctx,
            "AllergyAlertOverride",
            "Critical",
            "Prescription",
            Some(signed.id),
            Some(locked.patient_id),
            "Success",
            json!({
                "prescription_number": signed.prescription_number,
                "cds_override_reason": signed.cds_override_reason,
                "alert_count": cds.alerts.len(),
            }),
        )
        .await?;
    }

    emit_audit_log(
        &mut tx,
        ctx,
        "PrescriptionSigned",
        "High",
        "Prescription",
        Some(signed.id),
        Some(locked.patient_id),
        "Success",
        json!({
            "prescription_number": signed.prescription_number,
            "item_count": signed.items.len(),
        }),
    )
    .await?;

    let payload = OutboxPayloadEnvelope::v1(
        Some(ctx.request_id),
        json!({
            "prescription_id": signed.id,
            "prescription_number": signed.prescription_number,
            "patient_id": locked.patient_id,
            "category": "Clinical",
        }),
    );
    enqueue_outbox(
        &mut tx,
        &NewOutboxEvent {
            clinic_id: Some(locked.clinic_id),
            topic: topics::NOTIFICATION_DISPATCH.to_string(),
            payload: serde_json::to_value(payload)
                .map_err(|e| DomainError::Internal(e.to_string()))?,
            idempotency_key: Some(format!("rx_signed:{rx_id}")),
        },
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(signed)
}

pub async fn revoke_prescription(
    state: &AppState,
    ctx: &RequestContext,
    rx_id: Uuid,
    input: RevokePrescriptionInput,
) -> Result<RevokePrescriptionResponse, DomainError> {
    require_roles(ctx, &[ActorRole::Doctor])?;
    let doctor_id = ctx.doctor_id.ok_or_else(|| {
        DomainError::Validation("Doctor profile context is required to revoke prescriptions".into())
    })?;
    input.validate()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let locked = prescription_repo::lock_prescription_for_update(&mut tx, rx_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Prescription not found".to_string()))?;

    enforce_patient_rebac(state, &mut tx, ctx, locked.patient_id, false).await?;
    locked.status.require_revokable()?;

    let revoked =
        prescription_repo::revoke_prescription(&mut tx, rx_id, doctor_id, &input.revocation_reason)
            .await?;

    let replacement_draft = if input.create_replacement_draft {
        let new_num = generate_rx_number();
        Some(
            prescription_repo::insert_draft_prescription(
                &mut tx,
                locked.clinic_id,
                locked.encounter_id,
                locked.patient_id,
                doctor_id,
                Some(rx_id),
                &new_num,
                locked.expires_at,
            )
            .await?,
        )
    } else {
        None
    };

    emit_audit_log(
        &mut tx,
        ctx,
        "PrescriptionRevoked",
        "High",
        "Prescription",
        Some(revoked.id),
        Some(locked.patient_id),
        "Success",
        json!({
            "prescription_number": revoked.prescription_number,
            "revocation_reason": revoked.revocation_reason,
            "replacement_draft_id": replacement_draft.as_ref().map(|r| r.id),
        }),
    )
    .await?;

    let payload = OutboxPayloadEnvelope::v1(
        Some(ctx.request_id),
        json!({
            "prescription_id": revoked.id,
            "prescription_number": revoked.prescription_number,
            "patient_id": locked.patient_id,
            "category": "Clinical",
        }),
    );
    enqueue_outbox(
        &mut tx,
        &NewOutboxEvent {
            clinic_id: Some(locked.clinic_id),
            topic: topics::NOTIFICATION_DISPATCH.to_string(),
            payload: serde_json::to_value(payload)
                .map_err(|e| DomainError::Internal(e.to_string()))?,
            idempotency_key: Some(format!("rx_revoked:{rx_id}")),
        },
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(RevokePrescriptionResponse {
        revoked_prescription: revoked,
        replacement_draft,
    })
}

fn generate_rx_number() -> String {
    let year = Utc::now().format("%Y");
    let raw = Uuid::now_v7().simple().to_string();
    format!("RX-{year}-{}", raw[raw.len() - 8..].to_ascii_uppercase())
}
