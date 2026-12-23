//! SQL Repository for Clinic Admin Analytics KPIs, Partitioned AuditLog Explorer,
//! Break-Glass Forensics & GDPR/PDPL Privacy Processing (`SCR-055`, `060`, `061`).

use crate::db::map_sqlx_error;
use clinic_domain::{
    engagement_compliance::{
        admin_governance::{
            AdminKpisQuery, AdminKpisResponse, AuditLogView, BreakGlassEventDetailResponse,
            ListAdminPrivacyRequestsQuery, ListBreakGlassQuery, ProcessPrivacyRequestInput,
            SearchAuditLogsQuery,
        },
        break_glass::BreakGlassEventView,
        privacy::PrivacyRequestView,
    },
    shared::{
        error::DomainError,
        pagination::{CursorPageMeta, HybridPageMeta},
    },
};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

const AUDIT_COLS: &str = r#"
    id, created_at, clinic_id, actor_user_id, actor_role,
    action::TEXT AS action, severity::TEXT AS severity,
    target_entity_type, target_entity_id, patient_id,
    ip_address::TEXT AS ip_address, request_id, http_method, http_path,
    outcome, metadata
"#;

const BG_COLS: &str = r#"
    id, clinic_id, clinician_user_id, patient_id, audit_log_id, audit_log_created_at,
    clinical_justification, granted_at, expires_at, revoked_early_at,
    admin_review_status::TEXT AS admin_review_status, reviewed_by_admin_user_id,
    reviewed_at, admin_review_notes
"#;

const PRIVACY_COLS: &str = r#"
    id, user_id, patient_id, request_type::TEXT AS request_type,
    status::TEXT AS status, export_expires_at, statutory_retention_note,
    requested_at, completed_at
"#;

/// Single-pass clinic-timezone KPI aggregation for `SCR-055`.
pub async fn compute_admin_kpis(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    timezone: &str,
    currency: &str,
    query: &AdminKpisQuery,
) -> Result<AdminKpisResponse, DomainError> {
    let appt = sqlx::query(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE status = 'Completed'::appointment_status) AS completed_cnt,
            COUNT(*) FILTER (WHERE status = 'NoShow'::appointment_status) AS no_show_cnt
        FROM appointments
        WHERE clinic_id = $1
          AND ($2::uuid IS NULL OR branch_id = $2)
          AND (scheduled_start_at AT TIME ZONE $5)::DATE BETWEEN $3 AND $4
        "#,
    )
    .bind(clinic_id)
    .bind(query.branch_id)
    .bind(query.date_from)
    .bind(query.date_to)
    .bind(timezone)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let completed: i64 = appt.get("completed_cnt");
    let no_show: i64 = appt.get("no_show_cnt");
    let denom = completed + no_show;
    let no_show_rate = if denom > 0 {
        ((no_show as f64 / denom as f64) * 10000.0).round() / 100.0
    } else {
        0.0
    };

    let total_revenue: f64 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(amount_paid), 0.00)::FLOAT8
        FROM invoices
        WHERE clinic_id = $1
          AND ($2::uuid IS NULL OR branch_id = $2)
          AND status IN ('Paid'::invoice_status, 'PartiallyPaid'::invoice_status)
          AND (COALESCE(issued_at, created_at) AT TIME ZONE $5)::DATE BETWEEN $3 AND $4
        "#,
    )
    .bind(clinic_id)
    .bind(query.branch_id)
    .bind(query.date_from)
    .bind(query.date_to)
    .bind(timezone)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let avg_wait: f64 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(AVG(EXTRACT(EPOCH FROM (admitted_at - joined_at)) / 60.0), 0.0)::FLOAT8
        FROM waiting_room_entries
        WHERE clinic_id = $1
          AND ($2::uuid IS NULL OR branch_id = $2)
          AND admitted_at IS NOT NULL
          AND admitted_at >= joined_at
          AND (joined_at AT TIME ZONE $5)::DATE BETWEEN $3 AND $4
        "#,
    )
    .bind(clinic_id)
    .bind(query.branch_id)
    .bind(query.date_from)
    .bind(query.date_to)
    .bind(timezone)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let active_branches: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM branches WHERE clinic_id = $1 AND is_active = TRUE",
    )
    .bind(clinic_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let pending_docs: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM doctors WHERE primary_clinic_id = $1 AND verification_status = 'Pending'::doctor_verification_status",
    )
    .bind(clinic_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let pending_bg: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM break_glass_events WHERE clinic_id = $1 AND admin_review_status = 'PendingReview'::break_glass_review_status",
    )
    .bind(clinic_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(AdminKpisResponse {
        completed_visits: completed,
        no_show_rate_percent: no_show_rate,
        total_revenue: (total_revenue * 100.0).round() / 100.0,
        currency: currency.to_string(),
        average_wait_minutes: (avg_wait * 10.0).round() / 10.0,
        active_branches_count: active_branches,
        pending_doctor_verifications: pending_docs,
        pending_break_glass_reviews: pending_bg,
    })
}

/// Partition-pruned hybrid (keyset cursor or bounded offset) search over immutable `audit_logs` (`SCR-060`).
pub async fn search_audit_logs(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    query: &SearchAuditLogsQuery,
    cursor_id: Option<Uuid>,
) -> Result<(Vec<AuditLogView>, HybridPageMeta), DomainError> {
    if query.uses_cursor_mode() {
        let limit = query.limit.unwrap_or(25).clamp(1, 100);
        let sql = format!(
            r#"
            SELECT {AUDIT_COLS} FROM audit_logs
            WHERE clinic_id = $1
              AND ($2::text IS NULL OR action = $2::audit_action)
              AND ($3::text IS NULL OR severity = $3::audit_severity)
              AND ($4::uuid IS NULL OR actor_user_id = $4)
              AND ($5::uuid IS NULL OR patient_id = $5)
              AND ($6::timestamptz IS NULL OR created_at >= $6)
              AND ($7::timestamptz IS NULL OR created_at <= $7)
              AND ($8::uuid IS NULL OR id < $8)
            ORDER BY id DESC
            LIMIT $9
            "#
        );
        let rows = sqlx::query(&sql)
            .bind(clinic_id)
            .bind(query.action.as_deref())
            .bind(query.severity.as_deref())
            .bind(query.actor_user_id)
            .bind(query.patient_id)
            .bind(query.from)
            .bind(query.to)
            .bind(cursor_id)
            .bind(limit + 1)
            .fetch_all(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
        let mut data: Vec<AuditLogView> = rows.into_iter().map(row_to_audit_log).collect();
        let meta = HybridPageMeta::cursor(&mut data, limit, |a| a.id);
        return Ok((data, meta));
    }

    let page = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(25).clamp(1, 100);
    let offset = (page - 1) * per_page;

    let total: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*) FROM audit_logs
        WHERE clinic_id = $1
          AND ($2::text IS NULL OR action = $2::audit_action)
          AND ($3::text IS NULL OR severity = $3::audit_severity)
          AND ($4::uuid IS NULL OR actor_user_id = $4)
          AND ($5::uuid IS NULL OR patient_id = $5)
          AND ($6::timestamptz IS NULL OR created_at >= $6)
          AND ($7::timestamptz IS NULL OR created_at <= $7)
        "#,
    )
    .bind(clinic_id)
    .bind(query.action.as_deref())
    .bind(query.severity.as_deref())
    .bind(query.actor_user_id)
    .bind(query.patient_id)
    .bind(query.from)
    .bind(query.to)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let sql = format!(
        r#"
        SELECT {AUDIT_COLS} FROM audit_logs
        WHERE clinic_id = $1
          AND ($2::text IS NULL OR action = $2::audit_action)
          AND ($3::text IS NULL OR severity = $3::audit_severity)
          AND ($4::uuid IS NULL OR actor_user_id = $4)
          AND ($5::uuid IS NULL OR patient_id = $5)
          AND ($6::timestamptz IS NULL OR created_at >= $6)
          AND ($7::timestamptz IS NULL OR created_at <= $7)
        ORDER BY created_at DESC, id DESC
        LIMIT $8 OFFSET $9
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(query.action.as_deref())
        .bind(query.severity.as_deref())
        .bind(query.actor_user_id)
        .bind(query.patient_id)
        .bind(query.from)
        .bind(query.to)
        .bind(per_page)
        .bind(offset)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok((
        rows.into_iter().map(row_to_audit_log).collect(),
        HybridPageMeta::offset(page, per_page, total),
    ))
}

/// Keyset cursor listing of clinic Break-Glass events (`SCR-061`).
pub async fn list_break_glass_events(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    query: &ListBreakGlassQuery,
    cursor_id: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<BreakGlassEventView>, CursorPageMeta), DomainError> {
    let sql = format!(
        r#"
        SELECT {BG_COLS} FROM break_glass_events
        WHERE clinic_id = $1
          AND ($2::text IS NULL OR admin_review_status = $2::break_glass_review_status)
          AND ($3::uuid IS NULL OR id < $3)
        ORDER BY id DESC
        LIMIT $4
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(query.review_status.as_deref())
        .bind(cursor_id)
        .bind(limit + 1)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut data: Vec<BreakGlassEventView> = rows.into_iter().map(row_to_break_glass).collect();
    let meta = CursorPageMeta::from_items(&mut data, limit, |ev| ev.id);
    Ok((data, meta))
}

/// Loads a Break-Glass event with its mandatory 1:1 trigger AuditLog and all PHI read audit rows
/// recorded during the clinician's emergency override window.
pub async fn get_break_glass_event_detail(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    event_id: Uuid,
) -> Result<Option<BreakGlassEventDetailResponse>, DomainError> {
    let ev_sql =
        format!("SELECT {BG_COLS} FROM break_glass_events WHERE id = $1 AND clinic_id = $2");
    let Some(ev_row) = sqlx::query(&ev_sql)
        .bind(event_id)
        .bind(clinic_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    else {
        return Ok(None);
    };
    let event = row_to_break_glass(ev_row);

    let trig_sql = format!("SELECT {AUDIT_COLS} FROM audit_logs WHERE id = $1 AND created_at = $2");
    let trig_row = sqlx::query(&trig_sql)
        .bind(event.audit_log_id)
        .bind(event.audit_log_created_at)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    let trigger_audit_log = row_to_audit_log(trig_row);

    let window_end = event.revoked_early_at.unwrap_or(event.expires_at);
    let reads_sql = format!(
        r#"
        SELECT {AUDIT_COLS} FROM audit_logs
        WHERE clinic_id = $1
          AND actor_user_id = $2
          AND patient_id = $3
          AND action = 'PHIRead'::audit_action
          AND created_at >= $4
          AND created_at <= $5
        ORDER BY created_at ASC
        LIMIT 200
        "#
    );
    let read_rows = sqlx::query(&reads_sql)
        .bind(clinic_id)
        .bind(event.clinician_user_id)
        .bind(event.patient_id)
        .bind(event.granted_at)
        .bind(window_end)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok(Some(BreakGlassEventDetailResponse {
        event,
        trigger_audit_log,
        session_phi_reads: read_rows.into_iter().map(row_to_audit_log).collect(),
    }))
}

pub async fn list_admin_privacy_requests(
    tx: &mut Transaction<'_, Postgres>,
    query: &ListAdminPrivacyRequestsQuery,
) -> Result<(Vec<PrivacyRequestView>, HybridPageMeta), DomainError> {
    let page = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(20).clamp(1, 100);
    let offset = (page - 1) * per_page;

    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM data_privacy_requests WHERE ($1::text IS NULL OR status = $1::privacy_request_status)",
    )
    .bind(query.status.as_deref())
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let sql = format!(
        r#"
        SELECT {PRIVACY_COLS} FROM data_privacy_requests
        WHERE ($1::text IS NULL OR status = $1::privacy_request_status)
        ORDER BY requested_at DESC
        LIMIT $2 OFFSET $3
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(query.status.as_deref())
        .bind(per_page)
        .bind(offset)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok((
        rows.into_iter().map(row_to_privacy_request).collect(),
        HybridPageMeta::offset(page, per_page, total),
    ))
}

/// Processes a GDPR/PDPL privacy request: executes canonical `patient_anonymize_pii(...)` for
/// patient `RightToErasure`, generates export archive metadata for `DataExport`, or rejects cleanly.
pub async fn process_admin_privacy_request(
    tx: &mut Transaction<'_, Postgres>,
    request_id: Uuid,
    admin_user_id: Uuid,
    req: &ProcessPrivacyRequestInput,
) -> Result<PrivacyRequestView, DomainError> {
    let cur = sqlx::query(
        "SELECT id, user_id, patient_id, request_type::TEXT AS request_type, status::TEXT AS status FROM data_privacy_requests WHERE id = $1 FOR UPDATE",
    )
    .bind(request_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Privacy request not found".to_string()))?;

    let status: String = cur.get("status");
    if !matches!(status.as_str(), "Requested" | "Verifying" | "Processing") {
        return Err(DomainError::StateMachineViolation {
            public_detail: format!("Privacy request is already in terminal status {status}"),
            internal_detail: format!("privacy_request {request_id} in {status}"),
        });
    }

    let req_user_id: Uuid = cur.get("user_id");
    let patient_id: Option<Uuid> = cur.get("patient_id");
    let request_type: String = cur.get("request_type");

    if req.decision == "Reject" {
        let sql = format!(
            r#"
            UPDATE data_privacy_requests
            SET status = 'Rejected'::privacy_request_status,
                statutory_retention_note = $2,
                completed_at = now(),
                processed_by_user_id = $3
            WHERE id = $1
            RETURNING {PRIVACY_COLS}
            "#
        );
        let row = sqlx::query(&sql)
            .bind(request_id)
            .bind(req.reason.as_deref().map(str::trim))
            .bind(admin_user_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
        return Ok(row_to_privacy_request(row));
    }

    if request_type == "RightToErasure" {
        if let Some(pid) = patient_id {
            sqlx::query("SELECT patient_anonymize_pii($1, $2, $3)")
                .bind(pid)
                .bind(request_id)
                .bind(admin_user_id)
                .execute(&mut **tx)
                .await
                .map_err(map_sqlx_error)?;

            let fetch_sql =
                format!("SELECT {PRIVACY_COLS} FROM data_privacy_requests WHERE id = $1");
            let row = sqlx::query(&fetch_sql)
                .bind(request_id)
                .fetch_one(&mut **tx)
                .await
                .map_err(map_sqlx_error)?;
            return Ok(row_to_privacy_request(row));
        }
    }

    // DataExport (or non-patient account erasure completion)
    let export_key = if request_type == "DataExport" {
        Some(format!("privacy-exports/{req_user_id}/{request_id}.zip"))
    } else {
        None
    };
    let sql = format!(
        r#"
        UPDATE data_privacy_requests
        SET status = 'Completed'::privacy_request_status,
            export_file_storage_key = COALESCE($2, export_file_storage_key),
            export_expires_at = CASE WHEN $2 IS NOT NULL THEN now() + INTERVAL '7 days' ELSE export_expires_at END,
            completed_at = now(),
            processed_by_user_id = $3
        WHERE id = $1
        RETURNING {PRIVACY_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(request_id)
        .bind(export_key.as_deref())
        .bind(admin_user_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_privacy_request(row))
}

fn row_to_audit_log(r: sqlx::postgres::PgRow) -> AuditLogView {
    AuditLogView {
        id: r.get("id"),
        created_at: r.get("created_at"),
        clinic_id: r.get("clinic_id"),
        actor_user_id: r.get("actor_user_id"),
        actor_role: r.get("actor_role"),
        action: r.get("action"),
        severity: r.get("severity"),
        target_entity_type: r.get("target_entity_type"),
        target_entity_id: r.get("target_entity_id"),
        patient_id: r.get("patient_id"),
        ip_address: r.get("ip_address"),
        request_id: r.get("request_id"),
        http_method: r.get("http_method"),
        http_path: r.get("http_path"),
        outcome: r.get("outcome"),
        metadata: r.get("metadata"),
    }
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

fn row_to_privacy_request(r: sqlx::postgres::PgRow) -> PrivacyRequestView {
    PrivacyRequestView {
        id: r.get("id"),
        user_id: r.get("user_id"),
        patient_id: r.get("patient_id"),
        request_type: r.get("request_type"),
        status: r.get("status"),
        export_expires_at: r.get("export_expires_at"),
        statutory_retention_note: r.get("statutory_retention_note"),
        requested_at: r.get("requested_at"),
        completed_at: r.get("completed_at"),
    }
}
