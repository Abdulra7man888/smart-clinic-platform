use crate::db::{emit_audit_log, enqueue_outbox, map_sqlx_error};
use chrono::{DateTime, Duration, Utc};
use clinic_domain::ehr_clinical::chart::BreakGlassBannerView;
use clinic_domain::engagement_compliance::break_glass::{
    BreakGlassEventView, BreakGlassLookupResponse,
};
use clinic_domain::shared::{
    auth::RequestContext,
    error::DomainError,
    outbox::{topics, NewOutboxEvent, OutboxPayloadEnvelope},
};
use serde_json::json;
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ActiveBreakGlassGrant {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub clinician_user_id: Uuid,
    pub patient_id: Uuid,
    pub expires_at: DateTime<Utc>,
}

/// Calls `0012` SECURITY DEFINER `break_glass_lookup_patient()` (Doctor/Nurse only).
pub async fn lookup_patient_for_break_glass(
    tx: &mut Transaction<'_, Postgres>,
    mrn: Option<&str>,
    national_id_hash: Option<&str>,
) -> Result<Option<BreakGlassLookupResponse>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT patient_id, mrn, patient_initials, has_care_relationship
        FROM break_glass_lookup_patient($1, $2)
        "#,
    )
    .bind(mrn.map(str::trim).filter(|s| !s.is_empty()))
    .bind(national_id_hash)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(row.map(|r| BreakGlassLookupResponse {
        patient_id: r.get("patient_id"),
        mrn: r.get("mrn"),
        patient_initials: r.get("patient_initials"),
        has_care_relationship: r.get("has_care_relationship"),
    }))
}

/// Atomically activates Break-Glass in one ACID transaction:
/// 1. Reads `clinics.break_glass_ttl_minutes` (default 30m, 15..=60).
/// 2. Emits `1:1` Critical `BreakGlassOverride` `audit_logs` row via `emit_audit_log()`.
/// 3. Inserts `break_glass_events` (verified by `trg_01_break_glass_invariants`).
/// 4. Enqueues `compliance.break_glass.triggered` into `outbox_events` (`LISTEN/NOTIFY`).
pub async fn activate_break_glass(
    tx: &mut Transaction<'_, Postgres>,
    ctx: &RequestContext,
    clinic_id: Uuid,
    clinician_user_id: Uuid,
    patient_id: Uuid,
    clinical_justification: &str,
) -> Result<BreakGlassEventView, DomainError> {
    let ttl_minutes: i16 =
        sqlx::query_scalar("SELECT break_glass_ttl_minutes FROM clinics WHERE id = $1")
            .bind(clinic_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(map_sqlx_error)?
            .ok_or_else(|| DomainError::NotFound("Clinic not found".to_string()))?;

    let granted_at = Utc::now();
    let expires_at = granted_at + Duration::minutes(i64::from(ttl_minutes));

    let (audit_log_id, audit_log_created_at) = emit_audit_log(
        tx,
        ctx,
        "BreakGlassOverride",
        "Critical",
        "Patient",
        Some(patient_id),
        Some(patient_id),
        "Success",
        json!({
            "ttl_minutes": ttl_minutes,
            "access_scope": "ReadOnlyEHR",
            "expires_at": expires_at.to_rfc3339(),
        }),
    )
    .await?;

    let row = sqlx::query(
        r#"
        INSERT INTO break_glass_events (
            clinic_id, clinician_user_id, patient_id,
            audit_log_id, audit_log_created_at,
            clinical_justification, granted_at, expires_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id, clinic_id, clinician_user_id, patient_id,
                  audit_log_id, audit_log_created_at, clinical_justification,
                  granted_at, expires_at, revoked_early_at,
                  admin_review_status::TEXT AS admin_review_status,
                  reviewed_by_admin_user_id, reviewed_at, admin_review_notes
        "#,
    )
    .bind(clinic_id)
    .bind(clinician_user_id)
    .bind(patient_id)
    .bind(audit_log_id)
    .bind(audit_log_created_at)
    .bind(clinical_justification.trim())
    .bind(granted_at)
    .bind(expires_at)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let view = row_to_break_glass(row);

    let outbox_payload = OutboxPayloadEnvelope::v1(
        Some(ctx.request_id),
        json!({
            "break_glass_event_id": view.id,
            "clinic_id": view.clinic_id,
            "clinician_user_id": view.clinician_user_id,
            "patient_id": view.patient_id,
            "audit_log_id": view.audit_log_id,
            "expires_at": view.expires_at,
        }),
    );

    enqueue_outbox(
        tx,
        &NewOutboxEvent {
            clinic_id: Some(clinic_id),
            topic: topics::COMPLIANCE_BREAK_GLASS_TRIGGERED.to_string(),
            payload: serde_json::to_value(outbox_payload)
                .map_err(|e| DomainError::Internal(e.to_string()))?,
            idempotency_key: Some(format!("break_glass:{}", view.id)),
        },
    )
    .await?;

    Ok(view)
}

pub async fn get_active_break_glass_grant(
    tx: &mut Transaction<'_, Postgres>,
    break_glass_id: Uuid,
    clinician_user_id: Uuid,
) -> Result<Option<ActiveBreakGlassGrant>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT id, clinic_id, clinician_user_id, patient_id, expires_at
        FROM break_glass_events
        WHERE id = $1
          AND clinician_user_id = $2
          AND revoked_early_at IS NULL
          AND expires_at > now()
        "#,
    )
    .bind(break_glass_id)
    .bind(clinician_user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(row.map(|r| ActiveBreakGlassGrant {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        clinician_user_id: r.get("clinician_user_id"),
        patient_id: r.get("patient_id"),
        expires_at: r.get("expires_at"),
    }))
}

pub async fn get_break_glass_banner(
    tx: &mut Transaction<'_, Postgres>,
    break_glass_id: Uuid,
    patient_id: Uuid,
) -> Result<Option<BreakGlassBannerView>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT id, granted_at, expires_at, clinical_justification
        FROM break_glass_events
        WHERE id = $1 AND patient_id = $2
        "#,
    )
    .bind(break_glass_id)
    .bind(patient_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(row.map(|r| BreakGlassBannerView {
        break_glass_event_id: r.get("id"),
        granted_at: r.get("granted_at"),
        expires_at: r.get("expires_at"),
        clinical_justification: r.get("clinical_justification"),
    }))
}

pub async fn revoke_break_glass_early(
    tx: &mut Transaction<'_, Postgres>,
    break_glass_id: Uuid,
    clinician_user_id: Uuid,
) -> Result<BreakGlassEventView, DomainError> {
    let row = sqlx::query(
        r#"
        UPDATE break_glass_events
        SET revoked_early_at = COALESCE(revoked_early_at, now())
        WHERE id = $1 AND clinician_user_id = $2
        RETURNING id, clinic_id, clinician_user_id, patient_id,
                  audit_log_id, audit_log_created_at, clinical_justification,
                  granted_at, expires_at, revoked_early_at,
                  admin_review_status::TEXT AS admin_review_status,
                  reviewed_by_admin_user_id, reviewed_at, admin_review_notes
        "#,
    )
    .bind(break_glass_id)
    .bind(clinician_user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Break-Glass session not found".to_string()))?;

    Ok(row_to_break_glass(row))
}

pub async fn review_break_glass_event(
    tx: &mut Transaction<'_, Postgres>,
    break_glass_id: Uuid,
    admin_user_id: Uuid,
    admin_review_status: &str,
    admin_review_notes: &str,
) -> Result<BreakGlassEventView, DomainError> {
    let row = sqlx::query(
        r#"
        UPDATE break_glass_events
        SET admin_review_status = $2::break_glass_review_status,
            reviewed_by_admin_user_id = $3,
            reviewed_at = now(),
            admin_review_notes = $4
        WHERE id = $1
        RETURNING id, clinic_id, clinician_user_id, patient_id,
                  audit_log_id, audit_log_created_at, clinical_justification,
                  granted_at, expires_at, revoked_early_at,
                  admin_review_status::TEXT AS admin_review_status,
                  reviewed_by_admin_user_id, reviewed_at, admin_review_notes
        "#,
    )
    .bind(break_glass_id)
    .bind(admin_review_status)
    .bind(admin_user_id)
    .bind(admin_review_notes.trim())
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Break-Glass event not found".to_string()))?;

    Ok(row_to_break_glass(row))
}

fn row_to_break_glass(r: sqlx::postgres::PgRow) -> BreakGlassEventView {
    BreakGlassEventView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        clinician_user_id: r.get("clinician_user_id"),
        patient_id: r.get("patient_id"),
        audit_log_id: r.get("audit_log_id"),
        audit_log_created_at: r.get("audit_log_created_at"),
        clinical_justification: r.get("clinical_justification"),
        granted_at: r.get("granted_at"),
        expires_at: r.get("expires_at"),
        revoked_early_at: r.get("revoked_early_at"),
        admin_review_status: r.get("admin_review_status"),
        reviewed_by_admin_user_id: r.get("reviewed_by_admin_user_id"),
        reviewed_at: r.get("reviewed_at"),
        admin_review_notes: r.get("admin_review_notes"),
        access_scope: "ReadOnlyEHR",
    }
}
