//! Doctor Schedule Templates & Date-Specific Overrides Repository (`SCR-029`).

use crate::db::map_sqlx_error;
use chrono::{NaiveDate, NaiveTime, Utc};
use clinic_domain::scheduling::{
    fsm::VisitType,
    models::{
        ScheduleOverrideInput, ScheduleOverrideView, ScheduleTemplateInput, ScheduleTemplateView,
    },
};
use clinic_domain::shared::error::DomainError;
use sqlx::{Postgres, Row, Transaction};
use std::str::FromStr;
use uuid::Uuid;

const TEMPLATE_COLS: &str = r#"
    id, clinic_id, branch_id, doctor_id, day_of_week,
    to_char(start_time_local, 'HH24:MI:SS') AS start_time_local,
    to_char(end_time_local, 'HH24:MI:SS') AS end_time_local,
    slot_duration_minutes, buffer_minutes,
    allowed_visit_types::TEXT[] AS allowed_visit_types,
    is_active, effective_from, effective_until
"#;

const OVERRIDE_COLS: &str = r#"
    id, clinic_id, branch_id, doctor_id, override_date,
    to_char(start_time_local, 'HH24:MI:SS') AS start_time_local,
    to_char(end_time_local, 'HH24:MI:SS') AS end_time_local,
    is_available, reason
"#;

pub async fn list_schedule_templates(
    tx: &mut Transaction<'_, Postgres>,
    doctor_id: Uuid,
    clinic_id: Option<Uuid>,
) -> Result<Vec<ScheduleTemplateView>, DomainError> {
    let sql = format!(
        r#"
        SELECT {TEMPLATE_COLS}
        FROM schedule_templates
        WHERE doctor_id = $1 AND deleted_at IS NULL
          AND ($2::uuid IS NULL OR clinic_id = $2)
        ORDER BY day_of_week ASC, start_time_local ASC
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(doctor_id)
        .bind(clinic_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    rows.into_iter().map(row_to_template).collect()
}

pub async fn create_schedule_template(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    doctor_id: Uuid,
    input: &ScheduleTemplateInput,
    start_time: NaiveTime,
    end_time: NaiveTime,
) -> Result<ScheduleTemplateView, DomainError> {
    let visit_types: Vec<String> = input
        .allowed_visit_types
        .iter()
        .map(|v| v.as_pg_str().to_string())
        .collect();
    let effective_from = input
        .effective_from
        .unwrap_or_else(|| Utc::now().date_naive());

    let sql = format!(
        r#"
        INSERT INTO schedule_templates (
            clinic_id, branch_id, doctor_id, day_of_week,
            start_time_local, end_time_local, slot_duration_minutes,
            buffer_minutes, allowed_visit_types, is_active,
            effective_from, effective_until
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9::text[]::visit_type[], $10, $11, $12)
        RETURNING {TEMPLATE_COLS}
        "#
    );

    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(input.branch_id)
        .bind(doctor_id)
        .bind(input.day_of_week)
        .bind(start_time)
        .bind(end_time)
        .bind(input.slot_duration_minutes)
        .bind(input.buffer_minutes)
        .bind(&visit_types)
        .bind(input.is_active)
        .bind(effective_from)
        .bind(input.effective_until)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    row_to_template(row)
}

pub async fn update_schedule_template(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    doctor_id: Uuid,
    template_id: Uuid,
    input: &ScheduleTemplateInput,
    start_time: NaiveTime,
    end_time: NaiveTime,
) -> Result<ScheduleTemplateView, DomainError> {
    let visit_types: Vec<String> = input
        .allowed_visit_types
        .iter()
        .map(|v| v.as_pg_str().to_string())
        .collect();

    let sql = format!(
        r#"
        UPDATE schedule_templates
        SET branch_id = $4, day_of_week = $5, start_time_local = $6, end_time_local = $7,
            slot_duration_minutes = $8, buffer_minutes = $9,
            allowed_visit_types = $10::text[]::visit_type[], is_active = $11,
            effective_from = COALESCE($12, effective_from), effective_until = $13
        WHERE id = $1 AND clinic_id = $2 AND doctor_id = $3 AND deleted_at IS NULL
        RETURNING {TEMPLATE_COLS}
        "#
    );

    let Some(row) = sqlx::query(&sql)
        .bind(template_id)
        .bind(clinic_id)
        .bind(doctor_id)
        .bind(input.branch_id)
        .bind(input.day_of_week)
        .bind(start_time)
        .bind(end_time)
        .bind(input.slot_duration_minutes)
        .bind(input.buffer_minutes)
        .bind(&visit_types)
        .bind(input.is_active)
        .bind(input.effective_from)
        .bind(input.effective_until)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    else {
        return Err(DomainError::NotFound(
            "Schedule template not found".to_string(),
        ));
    };

    row_to_template(row)
}

pub async fn soft_delete_schedule_template(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    doctor_id: Uuid,
    template_id: Uuid,
) -> Result<bool, DomainError> {
    let res = sqlx::query(
        r#"
        UPDATE schedule_templates
        SET deleted_at = now(), is_active = FALSE
        WHERE id = $1 AND clinic_id = $2 AND doctor_id = $3 AND deleted_at IS NULL
        "#,
    )
    .bind(template_id)
    .bind(clinic_id)
    .bind(doctor_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(res.rows_affected() > 0)
}

pub async fn list_schedule_overrides(
    tx: &mut Transaction<'_, Postgres>,
    doctor_id: Uuid,
    date_from: Option<NaiveDate>,
    date_to: Option<NaiveDate>,
) -> Result<Vec<ScheduleOverrideView>, DomainError> {
    let sql = format!(
        r#"
        SELECT {OVERRIDE_COLS}
        FROM schedule_overrides
        WHERE doctor_id = $1
          AND ($2::date IS NULL OR override_date >= $2)
          AND ($3::date IS NULL OR override_date <= $3)
        ORDER BY override_date ASC, start_time_local ASC NULLS FIRST
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(doctor_id)
        .bind(date_from)
        .bind(date_to)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok(rows.into_iter().map(row_to_override).collect())
}

pub async fn create_schedule_override(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    doctor_id: Uuid,
    input: &ScheduleOverrideInput,
    start_time: Option<NaiveTime>,
    end_time: Option<NaiveTime>,
) -> Result<ScheduleOverrideView, DomainError> {
    let sql = format!(
        r#"
        INSERT INTO schedule_overrides (
            clinic_id, branch_id, doctor_id, override_date,
            start_time_local, end_time_local, is_available, reason
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING {OVERRIDE_COLS}
        "#
    );

    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(input.branch_id)
        .bind(doctor_id)
        .bind(input.override_date)
        .bind(start_time)
        .bind(end_time)
        .bind(input.is_available)
        .bind(input.reason.as_deref())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok(row_to_override(row))
}

pub async fn delete_schedule_override(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    doctor_id: Uuid,
    override_id: Uuid,
) -> Result<bool, DomainError> {
    let res = sqlx::query(
        "DELETE FROM schedule_overrides WHERE id = $1 AND clinic_id = $2 AND doctor_id = $3",
    )
    .bind(override_id)
    .bind(clinic_id)
    .bind(doctor_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(res.rows_affected() > 0)
}

fn row_to_template(r: sqlx::postgres::PgRow) -> Result<ScheduleTemplateView, DomainError> {
    let raw_vts: Vec<String> = r.get("allowed_visit_types");
    let mut allowed_visit_types = Vec::with_capacity(raw_vts.len());
    for s in raw_vts {
        allowed_visit_types.push(VisitType::from_str(&s)?);
    }
    Ok(ScheduleTemplateView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        branch_id: r.get("branch_id"),
        doctor_id: r.get("doctor_id"),
        day_of_week: r.get("day_of_week"),
        start_time_local: r.get("start_time_local"),
        end_time_local: r.get("end_time_local"),
        slot_duration_minutes: r.get("slot_duration_minutes"),
        buffer_minutes: r.get("buffer_minutes"),
        allowed_visit_types,
        is_active: r.get("is_active"),
        effective_from: r.get("effective_from"),
        effective_until: r.get("effective_until"),
    })
}

fn row_to_override(r: sqlx::postgres::PgRow) -> ScheduleOverrideView {
    ScheduleOverrideView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        branch_id: r.get("branch_id"),
        doctor_id: r.get("doctor_id"),
        override_date: r.get("override_date"),
        start_time_local: r.get("start_time_local"),
        end_time_local: r.get("end_time_local"),
        is_available: r.get("is_available"),
        reason: r.get("reason"),
    }
}
