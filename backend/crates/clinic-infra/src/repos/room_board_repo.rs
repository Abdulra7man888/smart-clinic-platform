//! Physical Rooms, Visual Room Board (`O(R + A)` HashMap join), and Master Calendar Repository
//! (`SCR-044`, `SCR-046`).

use crate::db::map_sqlx_error;
use crate::repos::appointment_repo::{row_to_appointment, APPOINTMENT_COLS};
use chrono::{DateTime, Utc};
use clinic_domain::identity_tenancy::org_models::RoomView;
use clinic_domain::scheduling::{
    fsm::RoomStatus,
    models::{AppointmentView, MasterCalendarResponse, RoomBoardCardView, RoomBoardResponse},
};
use clinic_domain::shared::error::DomainError;
use sqlx::{Postgres, Row, Transaction};
use std::collections::HashMap;
use uuid::Uuid;

const ROOM_COLS: &str = r#"
    id, clinic_id, branch_id, department_id, room_number, name, name_ar,
    floor, room_type, equipment_tags, operational_status::TEXT AS operational_status,
    is_active, updated_at
"#;

pub fn room_etag(room: &RoomView) -> String {
    format!(
        "W/\"room-{}-{}\"",
        room.id,
        room.updated_at.timestamp_micros()
    )
}

pub async fn list_active_rooms(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    branch_id: Uuid,
) -> Result<Vec<RoomView>, DomainError> {
    let sql = format!(
        r#"
        SELECT {ROOM_COLS}
        FROM rooms
        WHERE clinic_id = $1 AND branch_id = $2 AND is_active = TRUE AND deleted_at IS NULL
        ORDER BY room_number ASC
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(branch_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok(rows.into_iter().map(row_to_room).collect())
}

pub async fn update_room_status(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    room_id: Uuid,
    new_status: RoomStatus,
    if_match: Option<&str>,
) -> Result<RoomView, DomainError> {
    let lock_sql = format!(
        "SELECT {ROOM_COLS} FROM rooms WHERE id = $1 AND clinic_id = $2 AND deleted_at IS NULL FOR UPDATE"
    );
    let Some(existing_row) = sqlx::query(&lock_sql)
        .bind(room_id)
        .bind(clinic_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    else {
        return Err(DomainError::NotFound("Room not found".to_string()));
    };
    let existing = row_to_room(existing_row);

    if let Some(expected) = if_match {
        let current = room_etag(&existing);
        if expected.trim() != current {
            return Err(DomainError::ConcurrentModification {
                current_etag: Some(current),
            });
        }
    }

    let update_sql = format!(
        r#"
        UPDATE rooms
        SET operational_status = $3::room_status
        WHERE id = $1 AND clinic_id = $2
        RETURNING {ROOM_COLS}
        "#
    );
    let updated = sqlx::query(&update_sql)
        .bind(room_id)
        .bind(clinic_id)
        .bind(new_status.as_pg_str())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok(row_to_room(updated))
}

/// Complexity: O(R + A) time & space using a room-ID HashMap instead of O(R * A) nested scan.
pub async fn get_room_board(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    branch_id: Uuid,
) -> Result<(RoomBoardResponse, String), DomainError> {
    let rooms = list_active_rooms(tx, clinic_id, branch_id).await?;
    let appt_sql = format!(
        r#"
        SELECT {APPOINTMENT_COLS}
        FROM appointments
        WHERE clinic_id = $1 AND branch_id = $2
          AND status IN ('CheckedIn'::appointment_status, 'InProgress'::appointment_status)
          AND checked_out_room_at IS NULL
        ORDER BY scheduled_start_at ASC
        "#
    );
    let appt_rows = sqlx::query(&appt_sql)
        .bind(clinic_id)
        .bind(branch_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut checked_in_appointments = Vec::with_capacity(appt_rows.len());
    let mut by_room: HashMap<Uuid, AppointmentView> = HashMap::new();
    for r in appt_rows {
        let appt = row_to_appointment(r)?;
        if let Some(rid) = appt.room_id {
            by_room.entry(rid).or_insert_with(|| appt.clone());
        }
        checked_in_appointments.push(appt);
    }

    let max_ts = rooms
        .iter()
        .map(|r| r.updated_at.timestamp_micros())
        .max()
        .unwrap_or(0);
    let etag = format!(
        "W/\"board-{}-{}-{}\"",
        rooms.len(),
        checked_in_appointments.len(),
        max_ts
    );

    let cards = rooms
        .into_iter()
        .map(|room| {
            let current_appointment = by_room.remove(&room.id);
            RoomBoardCardView {
                room,
                current_appointment,
            }
        })
        .collect();

    Ok((
        RoomBoardResponse {
            rooms: cards,
            checked_in_appointments,
        },
        etag,
    ))
}

pub async fn get_master_calendar(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    branch_id: Uuid,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
    doctor_id: Option<Uuid>,
) -> Result<MasterCalendarResponse, DomainError> {
    let rooms = list_active_rooms(tx, clinic_id, branch_id).await?;
    let appt_sql = format!(
        r#"
        SELECT {APPOINTMENT_COLS}
        FROM appointments
        WHERE clinic_id = $1 AND branch_id = $2
          AND status <> 'Cancelled'::appointment_status
          AND occupied_range && tstzrange($3, $4, '[)')
          AND ($5::uuid IS NULL OR doctor_id = $5)
        ORDER BY scheduled_start_at ASC
        "#
    );
    let rows = sqlx::query(&appt_sql)
        .bind(clinic_id)
        .bind(branch_id)
        .bind(start_at)
        .bind(end_at)
        .bind(doctor_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut appointments = Vec::with_capacity(rows.len());
    for r in rows {
        appointments.push(row_to_appointment(r)?);
    }

    Ok(MasterCalendarResponse {
        appointments,
        rooms,
    })
}

fn row_to_room(r: sqlx::postgres::PgRow) -> RoomView {
    RoomView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        branch_id: r.get("branch_id"),
        department_id: r.get("department_id"),
        room_number: r.get("room_number"),
        name: r.get("name"),
        name_ar: r.get("name_ar"),
        floor: r.get("floor"),
        room_type: r.get("room_type"),
        equipment_tags: r.get("equipment_tags"),
        operational_status: r.get("operational_status"),
        is_active: r.get("is_active"),
        updated_at: r.get("updated_at"),
    }
}
