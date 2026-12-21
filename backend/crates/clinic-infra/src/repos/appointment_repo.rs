//! Appointments CRUD, Reschedule, Cancel, Check-In, No-Show & Physical Room Assignment Repository.

use crate::db::map_sqlx_error;
use chrono::{DateTime, Utc};
use clinic_domain::scheduling::{
    fsm::{AppointmentStatus, BookingChannel, CancellationPolicy, VisitType},
    models::{AppointmentView, WaitingRoomEntryView},
};
use clinic_domain::shared::{
    error::DomainError,
    pagination::{clamp_cursor_limit, CursorPageMeta},
};
use serde_json::Value;
use sqlx::{Postgres, Row, Transaction};
use std::str::FromStr;
use uuid::Uuid;

pub const APPOINTMENT_COLS: &str = r#"
    id, clinic_id, branch_id, department_id, patient_id, doctor_id, room_id,
    parent_appointment_id, appointment_number, visit_type::TEXT AS visit_type,
    status::TEXT AS status, scheduled_start_at, scheduled_end_at, buffer_end_at,
    payment_hold_expires_at, checked_in_at, checked_out_room_at, admitted_at,
    completed_at, cancelled_at, cancellation_reason, is_late_cancellation,
    no_show_marked_at, booking_channel::TEXT AS booking_channel, patient_notes
"#;

const WAITING_ROOM_COLS: &str = r#"
    id, clinic_id, branch_id, appointment_id, patient_id, doctor_id,
    status::TEXT AS status, queue_position, estimated_wait_minutes,
    device_check_passed, device_check_details, triage_ready_at,
    joined_at, admitted_at
"#;

pub async fn resolve_clinic_policy(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
) -> Result<(CancellationPolicy, String), DomainError> {
    let Some(row) = sqlx::query(
        r#"
        SELECT cancellation_free_window_hours,
               late_cancel_fee_percent::FLOAT8 AS late_cancel_fee_percent,
               no_show_grace_minutes,
               default_currency::TEXT AS default_currency
        FROM clinics
        WHERE id = $1
        "#,
    )
    .bind(clinic_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    else {
        return Err(DomainError::NotFound("Clinic not found".to_string()));
    };

    let policy = CancellationPolicy::new(
        row.get("cancellation_free_window_hours"),
        row.get("late_cancel_fee_percent"),
        row.get("no_show_grace_minutes"),
    );
    Ok((policy, row.get("default_currency")))
}

#[allow(clippy::too_many_arguments)]
pub async fn create_follow_up_appointment(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    branch_id: Uuid,
    department_id: Option<Uuid>,
    patient_id: Uuid,
    doctor_id: Uuid,
    room_id: Option<Uuid>,
    parent_appointment_id: Uuid,
    booked_by_user_id: Uuid,
    visit_type: VisitType,
    scheduled_start_at: DateTime<Utc>,
    scheduled_end_at: DateTime<Utc>,
    buffer_end_at: DateTime<Utc>,
) -> Result<AppointmentView, DomainError> {
    let appt_id = Uuid::now_v7();
    let appt_number = format!(
        "FUP-{}",
        appt_id.simple().to_string()[20..].to_ascii_uppercase()
    );

    let sql = format!(
        r#"
        INSERT INTO appointments (
            id, clinic_id, branch_id, department_id, patient_id, doctor_id,
            room_id, parent_appointment_id, booked_by_user_id, appointment_number,
            visit_type, status, scheduled_start_at, scheduled_end_at, buffer_end_at,
            occupied_range, booking_channel
        )
        VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10,
            $11::visit_type, 'Scheduled'::appointment_status,
            $12, $13, $14, tstzrange($12, $14, '[)'), 'DoctorFollowUp'::booking_channel
        )
        RETURNING {APPOINTMENT_COLS}
        "#
    );

    let row = sqlx::query(&sql)
        .bind(appt_id)
        .bind(clinic_id)
        .bind(branch_id)
        .bind(department_id)
        .bind(patient_id)
        .bind(doctor_id)
        .bind(room_id)
        .bind(parent_appointment_id)
        .bind(booked_by_user_id)
        .bind(&appt_number)
        .bind(visit_type.as_pg_str())
        .bind(scheduled_start_at)
        .bind(scheduled_end_at)
        .bind(buffer_end_at)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    row_to_appointment(row)
}

#[allow(clippy::too_many_arguments)]
pub async fn list_appointments(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Option<Uuid>,
    patient_id: Option<Uuid>,
    doctor_id: Option<Uuid>,
    status: Option<AppointmentStatus>,
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<AppointmentView>, CursorPageMeta), DomainError> {
    let limit = clamp_cursor_limit(limit);
    let status_str = status.map(|s| s.as_pg_str().to_string());
    let sql = format!(
        r#"
        SELECT {APPOINTMENT_COLS}
        FROM appointments
        WHERE ($1::uuid IS NULL OR clinic_id = $1)
          AND ($2::uuid IS NULL OR patient_id = $2)
          AND ($3::uuid IS NULL OR doctor_id = $3)
          AND ($4::text IS NULL OR status = $4::appointment_status)
          AND ($5::timestamptz IS NULL OR scheduled_start_at >= $5)
          AND ($6::timestamptz IS NULL OR scheduled_start_at <= $6)
          AND ($7::uuid IS NULL OR id < $7)
        ORDER BY id DESC
        LIMIT $8
        "#
    );

    let rows = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(patient_id)
        .bind(doctor_id)
        .bind(status_str)
        .bind(from)
        .bind(to)
        .bind(cursor)
        .bind(limit + 1)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        items.push(row_to_appointment(row)?);
    }
    let meta = CursorPageMeta::from_items(&mut items, limit, |a| a.id);
    Ok((items, meta))
}

pub async fn get_appointment_raw(
    tx: &mut Transaction<'_, Postgres>,
    appointment_id: Uuid,
) -> Result<Option<AppointmentView>, DomainError> {
    let sql = format!("SELECT {APPOINTMENT_COLS} FROM appointments WHERE id = $1");
    let Some(row) = sqlx::query(&sql)
        .bind(appointment_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    else {
        return Ok(None);
    };
    Ok(Some(row_to_appointment(row)?))
}

pub async fn lock_appointment_for_update(
    tx: &mut Transaction<'_, Postgres>,
    appointment_id: Uuid,
) -> Result<Option<AppointmentView>, DomainError> {
    let sql = format!("SELECT {APPOINTMENT_COLS} FROM appointments WHERE id = $1 FOR UPDATE");
    let Some(row) = sqlx::query(&sql)
        .bind(appointment_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    else {
        return Ok(None);
    };
    Ok(Some(row_to_appointment(row)?))
}

pub async fn reschedule_appointment(
    tx: &mut Transaction<'_, Postgres>,
    appointment_id: Uuid,
    new_start: DateTime<Utc>,
    new_end: DateTime<Utc>,
    new_buffer_end: DateTime<Utc>,
    new_room_id: Option<Uuid>,
) -> Result<AppointmentView, DomainError> {
    let sql = format!(
        r#"
        UPDATE appointments
        SET scheduled_start_at = $2, scheduled_end_at = $3, buffer_end_at = $4,
            occupied_range = tstzrange($2, $4, '[)'), room_id = COALESCE($5, room_id)
        WHERE id = $1
        RETURNING {APPOINTMENT_COLS}
        "#
    );

    let row = sqlx::query(&sql)
        .bind(appointment_id)
        .bind(new_start)
        .bind(new_end)
        .bind(new_buffer_end)
        .bind(new_room_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    row_to_appointment(row)
}

pub async fn cancel_appointment_row(
    tx: &mut Transaction<'_, Postgres>,
    appointment_id: Uuid,
    cancelled_by_user_id: Uuid,
    reason: &str,
    is_late_cancellation: bool,
) -> Result<AppointmentView, DomainError> {
    let sql = format!(
        r#"
        UPDATE appointments
        SET status = 'Cancelled'::appointment_status, cancelled_at = now(),
            cancelled_by_user_id = $2, cancellation_reason = $3,
            is_late_cancellation = $4, payment_hold_expires_at = NULL
        WHERE id = $1
        RETURNING {APPOINTMENT_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(appointment_id)
        .bind(cancelled_by_user_id)
        .bind(reason)
        .bind(is_late_cancellation)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let _ = sqlx::query(
        r#"
        UPDATE invoices
        SET status = 'Voided'::invoice_status, voided_at = now(), void_reason = 'Appointment cancelled'
        WHERE appointment_id = $1
          AND status IN ('Draft'::invoice_status, 'Issued'::invoice_status)
          AND amount_paid = 0
        "#,
    )
    .bind(appointment_id)
    .execute(&mut **tx)
    .await;

    let _ = sqlx::query(
        r#"
        UPDATE waiting_room_entries
        SET status = 'LeftQueue'::waiting_room_status, left_at = now()
        WHERE appointment_id = $1
          AND status IN ('Waiting'::waiting_room_status, 'TriageInProgress'::waiting_room_status,
                         'DeviceIssue'::waiting_room_status, 'ReadyForDoctor'::waiting_room_status)
        "#,
    )
    .bind(appointment_id)
    .execute(&mut **tx)
    .await;

    row_to_appointment(row)
}

pub async fn check_in_appointment(
    tx: &mut Transaction<'_, Postgres>,
    appt: &AppointmentView,
    device_check_passed: bool,
    device_check_details: &Value,
) -> Result<WaitingRoomEntryView, DomainError> {
    appt.status.transition_to(AppointmentStatus::CheckedIn)?;

    sqlx::query(
        "UPDATE appointments SET status = 'CheckedIn'::appointment_status, checked_in_at = COALESCE(checked_in_at, now()) WHERE id = $1",
    )
    .bind(appt.id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let active_ahead: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*) FROM waiting_room_entries
        WHERE doctor_id = $1
          AND status IN ('Waiting'::waiting_room_status, 'TriageInProgress'::waiting_room_status,
                         'DeviceIssue'::waiting_room_status, 'ReadyForDoctor'::waiting_room_status)
        "#,
    )
    .bind(appt.doctor_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let queue_position = (active_ahead + 1) as i32;
    let estimated_wait = ((active_ahead * 10).min(i64::from(i16::MAX))) as i16;
    let initial_status = if device_check_passed || appt.visit_type == VisitType::InPerson {
        "Waiting"
    } else {
        "DeviceIssue"
    };

    let sql = format!(
        r#"
        INSERT INTO waiting_room_entries (
            clinic_id, branch_id, appointment_id, patient_id, doctor_id,
            status, queue_position, estimated_wait_minutes,
            device_check_passed, device_check_details
        )
        VALUES ($1, $2, $3, $4, $5, $6::waiting_room_status, $7, $8, $9, $10)
        ON CONFLICT (appointment_id) DO UPDATE
        SET device_check_passed = EXCLUDED.device_check_passed,
            device_check_details = EXCLUDED.device_check_details
        RETURNING {WAITING_ROOM_COLS}
        "#
    );

    let row = sqlx::query(&sql)
        .bind(appt.clinic_id)
        .bind(appt.branch_id)
        .bind(appt.id)
        .bind(appt.patient_id)
        .bind(appt.doctor_id)
        .bind(initial_status)
        .bind(queue_position)
        .bind(estimated_wait)
        .bind(device_check_passed)
        .bind(device_check_details)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok(row_to_waiting_room(row))
}

pub async fn mark_appointment_no_show(
    tx: &mut Transaction<'_, Postgres>,
    appt: &AppointmentView,
) -> Result<AppointmentView, DomainError> {
    appt.status.transition_to(AppointmentStatus::NoShow)?;

    let sql = format!(
        "UPDATE appointments SET status = 'NoShow'::appointment_status, no_show_marked_at = now() WHERE id = $1 RETURNING {APPOINTMENT_COLS}"
    );
    let row = sqlx::query(&sql)
        .bind(appt.id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let _ = sqlx::query(
        r#"
        UPDATE waiting_room_entries
        SET status = 'NoShow'::waiting_room_status, left_at = now()
        WHERE appointment_id = $1
          AND status IN ('Waiting'::waiting_room_status, 'TriageInProgress'::waiting_room_status,
                         'DeviceIssue'::waiting_room_status, 'ReadyForDoctor'::waiting_room_status)
        "#,
    )
    .bind(appt.id)
    .execute(&mut **tx)
    .await;

    row_to_appointment(row)
}

pub async fn assign_appointment_room(
    tx: &mut Transaction<'_, Postgres>,
    appt: &AppointmentView,
    room_id: Uuid,
) -> Result<AppointmentView, DomainError> {
    if appt.visit_type != VisitType::InPerson {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Rooms can only be assigned to InPerson appointments".to_string(),
            internal_detail: "assign_room called for virtual appointment".to_string(),
        });
    }
    if !appt.status.occupies_slot() {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Cannot assign room to a completed, cancelled, or no-show appointment"
                .to_string(),
            internal_detail: format!("assign_room invalid status: {}", appt.status.as_pg_str()),
        });
    }

    let sql =
        format!("UPDATE appointments SET room_id = $2 WHERE id = $1 RETURNING {APPOINTMENT_COLS}");
    let row = sqlx::query(&sql)
        .bind(appt.id)
        .bind(room_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    if matches!(
        appt.status,
        AppointmentStatus::CheckedIn | AppointmentStatus::InProgress
    ) {
        let _ = sqlx::query(
            "UPDATE rooms SET operational_status = 'Occupied'::room_status WHERE id = $1 AND clinic_id = $2",
        )
        .bind(room_id)
        .bind(appt.clinic_id)
        .execute(&mut **tx)
        .await;
    }

    row_to_appointment(row)
}

pub async fn checkout_appointment_room(
    tx: &mut Transaction<'_, Postgres>,
    appt: &AppointmentView,
) -> Result<AppointmentView, DomainError> {
    let Some(room_id) = appt.room_id else {
        return Err(DomainError::StateMachineViolation {
            public_detail: "No physical room is assigned to this appointment".to_string(),
            internal_detail: "checkout_room called without room_id".to_string(),
        });
    };
    if appt.checked_in_at.is_none() {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Patient must be checked in before checking out of a room".to_string(),
            internal_detail: "checkout_room requires checked_in_at IS NOT NULL".to_string(),
        });
    }

    let sql = format!(
        "UPDATE appointments SET checked_out_room_at = COALESCE(checked_out_room_at, now()) WHERE id = $1 RETURNING {APPOINTMENT_COLS}"
    );
    let row = sqlx::query(&sql)
        .bind(appt.id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let _ = sqlx::query(
        "UPDATE rooms SET operational_status = 'Cleaning'::room_status WHERE id = $1 AND clinic_id = $2",
    )
    .bind(room_id)
    .bind(appt.clinic_id)
    .execute(&mut **tx)
    .await;

    row_to_appointment(row)
}

pub fn row_to_appointment(r: sqlx::postgres::PgRow) -> Result<AppointmentView, DomainError> {
    let vt_raw: String = r.get("visit_type");
    let st_raw: String = r.get("status");
    let ch_raw: String = r.get("booking_channel");
    Ok(AppointmentView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        branch_id: r.get("branch_id"),
        department_id: r.get("department_id"),
        patient_id: r.get("patient_id"),
        doctor_id: r.get("doctor_id"),
        room_id: r.get("room_id"),
        parent_appointment_id: r.get("parent_appointment_id"),
        appointment_number: r.get("appointment_number"),
        visit_type: VisitType::from_str(&vt_raw)?,
        status: AppointmentStatus::from_str(&st_raw)?,
        scheduled_start_at: r.get("scheduled_start_at"),
        scheduled_end_at: r.get("scheduled_end_at"),
        buffer_end_at: r.get("buffer_end_at"),
        payment_hold_expires_at: r.get("payment_hold_expires_at"),
        checked_in_at: r.get("checked_in_at"),
        checked_out_room_at: r.get("checked_out_room_at"),
        admitted_at: r.get("admitted_at"),
        completed_at: r.get("completed_at"),
        cancelled_at: r.get("cancelled_at"),
        cancellation_reason: r.get("cancellation_reason"),
        is_late_cancellation: r.get("is_late_cancellation"),
        no_show_marked_at: r.get("no_show_marked_at"),
        booking_channel: BookingChannel::from_str(&ch_raw)?,
        patient_notes: r.get("patient_notes"),
        cancellation_policy_preview: None,
    })
}

fn row_to_waiting_room(r: sqlx::postgres::PgRow) -> WaitingRoomEntryView {
    WaitingRoomEntryView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        branch_id: r.get("branch_id"),
        appointment_id: r.get("appointment_id"),
        patient_id: r.get("patient_id"),
        doctor_id: r.get("doctor_id"),
        status: r.get("status"),
        queue_position: r.get("queue_position"),
        estimated_wait_minutes: r.get("estimated_wait_minutes"),
        device_check_passed: r.get("device_check_passed"),
        device_check_details: r.get("device_check_details"),
        triage_ready_at: r.get("triage_ready_at"),
        joined_at: r.get("joined_at"),
        admitted_at: r.get("admitted_at"),
    }
}
