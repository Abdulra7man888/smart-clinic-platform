//! Waitlist Queue Repository (`SCR-012`, `SCR-047`).
//! Leverages partial B-Tree index `idx_waitlist_active_match` (`WHERE status = 'Active'`).

use crate::db::map_sqlx_error;
use chrono::{DateTime, Duration, Utc};
use clinic_domain::scheduling::{
    fsm::{VisitType, WaitlistStatus},
    models::{CreateWaitlistRequest, WaitlistEntryView},
};
use clinic_domain::shared::{
    error::DomainError,
    pagination::{clamp_cursor_limit, CursorPageMeta},
};
use sqlx::{Postgres, Row, Transaction};
use std::str::FromStr;
use uuid::Uuid;

const WAITLIST_COLS: &str = r#"
    id, clinic_id, branch_id, patient_id, doctor_id,
    preferred_visit_type::TEXT AS preferred_visit_type,
    preferred_date_from, preferred_date_to, preferred_time_window,
    status::TEXT AS status, priority, notified_at, offer_expires_at,
    offered_slot_start_at, booked_appointment_id, updated_at
"#;

pub fn waitlist_etag(updated_at: DateTime<Utc>, id: Uuid) -> String {
    format!("W/\"wl-{}-{}\"", id, updated_at.timestamp_micros())
}

pub fn waitlist_list_etag(items: &[WaitlistEntryView]) -> String {
    let max_ts = items
        .iter()
        .map(|i| i.updated_at.timestamp_micros())
        .max()
        .unwrap_or(0);
    format!("W/\"wl-list-{}-{}\"", items.len(), max_ts)
}

pub fn row_to_waitlist_entry(row: sqlx::postgres::PgRow) -> Result<WaitlistEntryView, DomainError> {
    let vt_raw: String = row.get("preferred_visit_type");
    let st_raw: String = row.get("status");
    Ok(WaitlistEntryView {
        id: row.get("id"),
        clinic_id: row.get("clinic_id"),
        branch_id: row.get("branch_id"),
        patient_id: row.get("patient_id"),
        doctor_id: row.get("doctor_id"),
        preferred_visit_type: VisitType::from_str(&vt_raw)?,
        preferred_date_from: row.get("preferred_date_from"),
        preferred_date_to: row.get("preferred_date_to"),
        preferred_time_window: row.get("preferred_time_window"),
        status: WaitlistStatus::from_str(&st_raw)?,
        priority: row.get("priority"),
        notified_at: row.get("notified_at"),
        offer_expires_at: row.get("offer_expires_at"),
        offered_slot_start_at: row.get("offered_slot_start_at"),
        booked_appointment_id: row.get("booked_appointment_id"),
        updated_at: row.get("updated_at"),
    })
}

pub async fn list_waitlist_entries(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Option<Uuid>,
    patient_id: Option<Uuid>,
    doctor_id: Option<Uuid>,
    status: Option<WaitlistStatus>,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<WaitlistEntryView>, CursorPageMeta, String), DomainError> {
    let limit = clamp_cursor_limit(limit);
    let status_str = status.map(|s| s.as_pg_str().to_string());
    let sql = format!(
        r#"
        SELECT {WAITLIST_COLS}
        FROM waitlist_entries
        WHERE ($1::uuid IS NULL OR clinic_id = $1)
          AND ($2::uuid IS NULL OR patient_id = $2)
          AND ($3::uuid IS NULL OR doctor_id = $3)
          AND ($4::text IS NULL OR status = $4::waitlist_status)
          AND ($5::uuid IS NULL OR id < $5)
        ORDER BY priority DESC, id DESC
        LIMIT $6
        "#
    );

    let mut rows = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(patient_id)
        .bind(doctor_id)
        .bind(status_str)
        .bind(cursor)
        .bind(limit + 1)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let has_more = (rows.len() as i64) > limit;
    if has_more {
        rows.truncate(limit as usize);
    }

    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        items.push(row_to_waitlist_entry(row)?);
    }

    let etag = waitlist_list_etag(&items);
    let next_cursor = if has_more {
        items.last().map(|w| w.id.to_string())
    } else {
        None
    };

    Ok((
        items,
        CursorPageMeta {
            limit,
            has_more,
            next_cursor,
        },
        etag,
    ))
}

pub async fn get_waitlist_entry_by_id(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> Result<Option<WaitlistEntryView>, DomainError> {
    let sql = format!("SELECT {WAITLIST_COLS} FROM waitlist_entries WHERE id = $1");
    let Some(row) = sqlx::query(&sql)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    else {
        return Ok(None);
    };
    Ok(Some(row_to_waitlist_entry(row)?))
}

pub async fn join_waitlist(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    req: &CreateWaitlistRequest,
) -> Result<WaitlistEntryView, DomainError> {
    let sql = format!(
        r#"
        INSERT INTO waitlist_entries (
            clinic_id, branch_id, patient_id, doctor_id,
            preferred_visit_type, preferred_date_from, preferred_date_to, preferred_time_window
        )
        VALUES ($1, $2, $3, $4, $5::visit_type, $6, $7, $8)
        RETURNING {WAITLIST_COLS}
        "#
    );

    let row = sqlx::query(&sql)
        .bind(req.clinic_id)
        .bind(req.branch_id)
        .bind(patient_id)
        .bind(req.doctor_id)
        .bind(req.preferred_visit_type.as_pg_str())
        .bind(req.preferred_date_from)
        .bind(req.preferred_date_to)
        .bind(&req.preferred_time_window)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    row_to_waitlist_entry(row)
}

pub async fn offer_waitlist_slot(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
    offered_slot_start_at: DateTime<Utc>,
    offer_ttl_minutes: i64,
    if_match: Option<&str>,
) -> Result<WaitlistEntryView, DomainError> {
    let lock_sql = format!("SELECT {WAITLIST_COLS} FROM waitlist_entries WHERE id = $1 FOR UPDATE");
    let Some(existing_row) = sqlx::query(&lock_sql)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    else {
        return Err(DomainError::NotFound(
            "Waitlist entry not found".to_string(),
        ));
    };
    let existing = row_to_waitlist_entry(existing_row)?;

    if let Some(expected_etag) = if_match {
        let current = waitlist_etag(existing.updated_at, existing.id);
        if expected_etag.trim() != current {
            return Err(DomainError::ConcurrentModification {
                current_etag: Some(current),
            });
        }
    }

    existing.status.transition_to(WaitlistStatus::Notified)?;
    let expires_at = Utc::now() + Duration::minutes(offer_ttl_minutes);

    let update_sql = format!(
        r#"
        UPDATE waitlist_entries
        SET status = 'Notified'::waitlist_status,
            notified_at = now(),
            offer_expires_at = $2,
            offered_slot_start_at = $3
        WHERE id = $1
        RETURNING {WAITLIST_COLS}
        "#
    );

    let updated = sqlx::query(&update_sql)
        .bind(id)
        .bind(expires_at)
        .bind(offered_slot_start_at)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    row_to_waitlist_entry(updated)
}

pub async fn mark_waitlist_booked(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
    appointment_id: Uuid,
) -> Result<WaitlistEntryView, DomainError> {
    let update_sql = format!(
        r#"
        UPDATE waitlist_entries
        SET status = 'Booked'::waitlist_status,
            booked_appointment_id = $2
        WHERE id = $1
        RETURNING {WAITLIST_COLS}
        "#
    );

    let row = sqlx::query(&update_sql)
        .bind(id)
        .bind(appointment_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    row_to_waitlist_entry(row)
}

pub async fn cancel_waitlist_entry(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> Result<WaitlistEntryView, DomainError> {
    let lock_sql = format!("SELECT {WAITLIST_COLS} FROM waitlist_entries WHERE id = $1 FOR UPDATE");
    let Some(existing_row) = sqlx::query(&lock_sql)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    else {
        return Err(DomainError::NotFound(
            "Waitlist entry not found".to_string(),
        ));
    };
    let existing = row_to_waitlist_entry(existing_row)?;
    existing.status.transition_to(WaitlistStatus::Cancelled)?;

    let update_sql = format!(
        r#"
        UPDATE waitlist_entries
        SET status = 'Cancelled'::waitlist_status
        WHERE id = $1
        RETURNING {WAITLIST_COLS}
        "#
    );

    let row = sqlx::query(&update_sql)
        .bind(id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    row_to_waitlist_entry(row)
}
