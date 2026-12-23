//! Application Services for Admin KPIs, Immutable AuditLog Explorer, Break-Glass Oversight,
//! GDPR/PDPL Processing & Real-Time `clinic.{clinicId}.compliance_alerts` WS (`SCR-055`, `060`, `061`).

use crate::{middleware::guards::require_roles, state::AppState};
use chrono::{Duration, Utc};
use clinic_domain::{
    consultations_media::realtime::{event_types, WsChannel, WsEventEnvelope},
    ehr_clinical::attachments::PresignedDownloadResponse,
    engagement_compliance::{
        admin_governance::{
            AdminKpisQuery, AdminKpisResponse, AdminPrivacyRequestListResponse,
            AuditLogListResponse, BreakGlassEventDetailResponse, BreakGlassEventListResponse,
            ExportAuditLogsQuery, ListAdminPrivacyRequestsQuery, ListBreakGlassQuery,
            ProcessPrivacyRequestInput, SearchAuditLogsQuery,
        },
        break_glass::BreakGlassEventView,
        privacy::PrivacyRequestView,
    },
    shared::{
        auth::{ActorRole, RequestContext},
        error::DomainError,
    },
};
use clinic_infra::{
    db::emit_audit_log,
    repos::{admin_governance_repo, vat_payout_repo},
};
use serde_json::json;
use uuid::Uuid;

const AUDIT_EXPORT_PRESIGN_TTL_SECS: u64 = 300;

pub async fn get_admin_kpis(
    state: &AppState,
    ctx: &RequestContext,
    query: AdminKpisQuery,
) -> Result<AdminKpisResponse, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    query.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let (tz, currency) =
        vat_payout_repo::resolve_clinic_tz_and_currency(&mut tx, clinic_id).await?;
    let kpis =
        admin_governance_repo::compute_admin_kpis(&mut tx, clinic_id, &tz, &currency, &query)
            .await?;
    let _ = tx.rollback().await;
    Ok(kpis)
}

pub async fn search_audit_logs(
    state: &AppState,
    ctx: &RequestContext,
    query: SearchAuditLogsQuery,
) -> Result<AuditLogListResponse, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let cursor_id = query.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let (data, meta) =
        admin_governance_repo::search_audit_logs(&mut tx, clinic_id, &query, cursor_id).await?;
    let _ = tx.rollback().await;
    Ok(AuditLogListResponse { data, meta })
}

pub async fn export_audit_logs(
    state: &AppState,
    ctx: &RequestContext,
    query: ExportAuditLogsQuery,
) -> Result<PresignedDownloadResponse, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let fmt = query.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let storage_key = format!(
        "clinics/{clinic_id}/audit-exports/audit-logs-{}-{}.{fmt}",
        query.from.format("%Y%m%dT%H%M%SZ"),
        query.to.format("%Y%m%dT%H%M%SZ")
    );
    let download_url = state
        .adapters
        .storage
        .presign_get(&storage_key, AUDIT_EXPORT_PRESIGN_TTL_SECS)
        .await?;

    let mut tx = state.db.begin_tx(ctx).await?;
    emit_audit_log(
        &mut tx,
        ctx,
        "PHIExport",
        "High",
        "AuditLogExport",
        None,
        None,
        "Success",
        json!({
            "from": query.from.to_rfc3339(),
            "to": query.to.to_rfc3339(),
            "format": fmt,
        }),
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;

    let content_type = if fmt == "json" {
        "application/json"
    } else {
        "text/csv"
    };
    Ok(PresignedDownloadResponse {
        download_url,
        expires_at: Utc::now() + Duration::seconds(AUDIT_EXPORT_PRESIGN_TTL_SECS as i64),
        content_type: Some(content_type.to_string()),
    })
}

pub async fn list_break_glass_events(
    state: &AppState,
    ctx: &RequestContext,
    query: ListBreakGlassQuery,
) -> Result<BreakGlassEventListResponse, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let (cursor_id, limit) = query.validate()?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let (data, meta) = admin_governance_repo::list_break_glass_events(
        &mut tx, clinic_id, &query, cursor_id, limit,
    )
    .await?;
    let _ = tx.rollback().await;
    Ok(BreakGlassEventListResponse { data, meta })
}

pub async fn get_break_glass_event_detail(
    state: &AppState,
    ctx: &RequestContext,
    event_id: Uuid,
) -> Result<BreakGlassEventDetailResponse, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    let clinic_id = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let detail = admin_governance_repo::get_break_glass_event_detail(&mut tx, clinic_id, event_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Break-Glass event not found".to_string()))?;
    let _ = tx.rollback().await;
    Ok(detail)
}

pub async fn list_admin_privacy_requests(
    state: &AppState,
    ctx: &RequestContext,
    query: ListAdminPrivacyRequestsQuery,
) -> Result<AdminPrivacyRequestListResponse, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    query.validate()?;
    let _ = ctx.require_clinic_id()?;
    let mut tx = state.db.begin_tx(ctx).await?;
    let (data, meta) = admin_governance_repo::list_admin_privacy_requests(&mut tx, &query).await?;
    let _ = tx.rollback().await;
    Ok(AdminPrivacyRequestListResponse { data, meta })
}

pub async fn process_admin_privacy_request(
    state: &AppState,
    ctx: &RequestContext,
    request_id: Uuid,
    req: ProcessPrivacyRequestInput,
) -> Result<PrivacyRequestView, DomainError> {
    require_roles(ctx, &[ActorRole::Admin])?;
    req.validate()?;
    let _ = ctx.require_clinic_id()?;
    let admin_user_id = ctx.require_user_id()?;

    let mut tx = state.db.begin_tx(ctx).await?;
    let updated = admin_governance_repo::process_admin_privacy_request(
        &mut tx,
        request_id,
        admin_user_id,
        &req,
    )
    .await?;

    // Note: patient_anonymize_pii already emits ErasureCompleted; emit audit for DataExport / Reject
    if updated.status != "PartiallyRetained" {
        emit_audit_log(
            &mut tx,
            ctx,
            "SystemConfigChanged",
            "High",
            "DataPrivacyRequest",
            Some(updated.id),
            updated.patient_id,
            "Success",
            json!({
                "request_type": updated.request_type,
                "decision": req.decision,
                "status": updated.status,
            }),
        )
        .await?;
    }
    tx.commit()
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    Ok(updated)
}

// -----------------------------------------------------------------------------
// Real-Time 9th AsyncAPI Channel: `clinic.{clinicId}.compliance_alerts`
// -----------------------------------------------------------------------------

pub async fn publish_break_glass_triggered(
    state: &AppState,
    event: &BreakGlassEventView,
    clinician_name: &str,
    clinician_role: &str,
    correlation_id: Option<Uuid>,
) {
    let ev = WsEventEnvelope::new(
        WsChannel::ClinicComplianceAlerts {
            clinic_id: event.clinic_id,
        },
        event_types::COMPLIANCE_BREAK_GLASS_TRIGGERED,
        correlation_id,
        json!({
            "break_glass_event_id": event.id,
            "audit_log_id": event.audit_log_id,
            "clinician_user_id": event.clinician_user_id,
            "clinician_name": clinician_name,
            "clinician_role": clinician_role,
            "patient_id": event.patient_id,
            "granted_at": event.granted_at,
            "expires_at": event.expires_at,
        }),
    );
    state.realtime.publish(ev).await;
}

pub async fn publish_break_glass_revoked(
    state: &AppState,
    event: &BreakGlassEventView,
    correlation_id: Option<Uuid>,
) {
    let ev = WsEventEnvelope::new(
        WsChannel::ClinicComplianceAlerts {
            clinic_id: event.clinic_id,
        },
        event_types::COMPLIANCE_BREAK_GLASS_REVOKED,
        correlation_id,
        json!({
            "break_glass_event_id": event.id,
            "revoked_early_at": event.revoked_early_at,
        }),
    );
    state.realtime.publish(ev).await;
}

pub async fn publish_break_glass_reviewed(
    state: &AppState,
    event: &BreakGlassEventView,
    correlation_id: Option<Uuid>,
) {
    let ev = WsEventEnvelope::new(
        WsChannel::ClinicComplianceAlerts {
            clinic_id: event.clinic_id,
        },
        event_types::COMPLIANCE_BREAK_GLASS_REVIEWED,
        correlation_id,
        json!({
            "break_glass_event_id": event.id,
            "admin_review_status": event.admin_review_status,
            "reviewed_by_admin_user_id": event.reviewed_by_admin_user_id,
        }),
    );
    state.realtime.publish(ev).await;
}
