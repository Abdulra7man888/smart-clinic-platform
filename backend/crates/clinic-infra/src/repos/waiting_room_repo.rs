//! SQL-Only Repository for Virtual Waiting Room Entries & Batched Queue Hydration
//! (`SCR-016`, `SCR-030`, `SCR-041`, `SCR-042`).

use crate::db::map_sqlx_error;
use crate::repos::appointment_repo::{row_to_appointment, APPOINTMENT_COLS};
use crate::repos::triage_repo::{row_to_triage_view, TRIAGE_COLUMNS};
use clinic_domain::consultations_media::waiting_room::{
    estimate_wait_minutes, WaitingRoomQueueItemView, WaitingRoomStatus,
};
use clinic_domain::ehr_clinical::triage::TriageIntakeView;
use clinic_domain::identity_tenancy::patient_models::PatientSummaryView;
use clinic_domain::scheduling::models::{AppointmentView, WaitingRoomEntryView};
use clinic_domain::shared::error::DomainError;
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

const WR_COLS: &str = r#"
    id, clinic_id, branch_id, appointment_id, patient_id, doctor_id,
    status::TEXT AS status, queue_position, estimated_wait_minutes,
    device_check_passed, device_check_details, triage_ready_at,
    joined_at, admitted_at
"#;

pub async fn get_entry_by_appointment(
    tx: &mut Transaction<'_, Postgres>,
    appointment_id: Uuid,
) -> Result<Option<WaitingRoomEntryView>, DomainError> {
    let sql = format!("SELECT {WR_COLS} FROM waiting_room_entries WHERE appointment_id = $1");
    let row = sqlx::query(&sql)
        .bind(appointment_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row.map(row_to_entry))
}

pub async fn lock_entry_by_id_for_update(
    tx: &mut Transaction<'_, Postgres>,
    entry_id: Uuid,
) -> Result<Option<WaitingRoomEntryView>, DomainError> {
    let sql = format!("SELECT {WR_COLS} FROM waiting_room_entries WHERE id = $1 FOR UPDATE");
    let row = sqlx::query(&sql)
        .bind(entry_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row.map(row_to_entry))
}

pub async fn lock_entry_by_appointment_for_update(
    tx: &mut Transaction<'_, Postgres>,
    appointment_id: Uuid,
) -> Result<Option<WaitingRoomEntryView>, DomainError> {
    let sql =
        format!("SELECT {WR_COLS} FROM waiting_room_entries WHERE appointment_id = $1 FOR UPDATE");
    let row = sqlx::query(&sql)
        .bind(appointment_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row.map(row_to_entry))
}

/// Lists all active waiting room entries (`Waiting`, `TriageInProgress`, `DeviceIssue`, `ReadyForDoctor`)
/// scoped by clinic and optionally by doctor or branch.
pub async fn list_active_entries(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    doctor_id: Option<Uuid>,
    branch_id: Option<Uuid>,
) -> Result<Vec<WaitingRoomEntryView>, DomainError> {
    let sql = format!(
        r#"
        SELECT {WR_COLS}
        FROM waiting_room_entries
        WHERE clinic_id = $1
          AND ($2::uuid IS NULL OR doctor_id = $2)
          AND ($3::uuid IS NULL OR branch_id = $3)
          AND status IN (
              'Waiting'::waiting_room_status,
              'TriageInProgress'::waiting_room_status,
              'DeviceIssue'::waiting_room_status,
              'ReadyForDoctor'::waiting_room_status
          )
        ORDER BY joined_at ASC, id ASC
        LIMIT 200
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(doctor_id)
        .bind(branch_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(rows.into_iter().map(row_to_entry).collect())
}

/// Hydrates `WaitingRoomQueueItemView` rows in 3 batched `ANY($1::uuid[])` SQL queries
/// and joins in-memory via HashMap — zero N+1 queries.
/// Complexity: O(N) time and O(N) space for N active waiting room entries.
pub async fn hydrate_queue_items(
    tx: &mut Transaction<'_, Postgres>,
    entries: Vec<WaitingRoomEntryView>,
) -> Result<Vec<WaitingRoomQueueItemView>, DomainError> {
    if entries.is_empty() {
        return Ok(Vec::new());
    }

    let appt_ids: Vec<Uuid> = entries.iter().map(|e| e.appointment_id).collect();
    let patient_ids: Vec<Uuid> = entries.iter().map(|e| e.patient_id).collect();

    let appt_sql =
        format!("SELECT {APPOINTMENT_COLS} FROM appointments WHERE id = ANY($1::uuid[])");
    let appt_rows = sqlx::query(&appt_sql)
        .bind(&appt_ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    let mut appt_map: HashMap<Uuid, AppointmentView> = HashMap::with_capacity(appt_rows.len());
    for row in appt_rows {
        let appt = row_to_appointment(row)?;
        appt_map.insert(appt.id, appt);
    }

    let patient_rows = sqlx::query(
        r#"
        SELECT id, mrn, first_name, last_name, full_name_ar, date_of_birth,
               biological_sex::TEXT AS biological_sex, guardian_patient_id,
               guardian_relationship::TEXT AS guardian_relationship
        FROM patients
        WHERE id = ANY($1::uuid[])
        "#,
    )
    .bind(&patient_ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    let mut patient_map: HashMap<Uuid, PatientSummaryView> =
        HashMap::with_capacity(patient_rows.len());
    for r in patient_rows {
        let p = PatientSummaryView {
            id: r.get("id"),
            mrn: r.get("mrn"),
            first_name: r.get("first_name"),
            last_name: r.get("last_name"),
            full_name_ar: r.get("full_name_ar"),
            date_of_birth: r.get("date_of_birth"),
            biological_sex: r.get("biological_sex"),
            guardian_patient_id: r.get("guardian_patient_id"),
            guardian_relationship: r.get("guardian_relationship"),
        };
        patient_map.insert(p.id, p);
    }

    let triage_sql = format!(
        "SELECT {TRIAGE_COLUMNS} FROM triage_intakes WHERE appointment_id = ANY($1::uuid[])"
    );
    let triage_rows = sqlx::query(&triage_sql)
        .bind(&appt_ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    let mut triage_map: HashMap<Uuid, TriageIntakeView> = HashMap::with_capacity(triage_rows.len());
    for r in triage_rows {
        let t = row_to_triage_view(r)?;
        triage_map.insert(t.appointment_id, t);
    }

    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        let Some(appointment) = appt_map.remove(&entry.appointment_id) else {
            continue;
        };
        let Some(patient) = patient_map.get(&entry.patient_id).cloned() else {
            continue;
        };
        let triage = triage_map.remove(&entry.appointment_id);
        out.push(WaitingRoomQueueItemView {
            entry,
            patient,
            appointment,
            triage,
        });
    }
    Ok(out)
}

pub async fn update_entry_status(
    tx: &mut Transaction<'_, Postgres>,
    entry_id: Uuid,
    new_status: WaitingRoomStatus,
    triage_ready_by_staff_id: Option<Uuid>,
    set_triage_ready: bool,
) -> Result<WaitingRoomEntryView, DomainError> {
    let mark_left = matches!(
        new_status,
        WaitingRoomStatus::LeftQueue | WaitingRoomStatus::NoShow
    );
    let sql = format!(
        r#"
        UPDATE waiting_room_entries
        SET status = $2::waiting_room_status,
            triage_ready_by_staff_id = CASE WHEN $3 THEN COALESCE($4, triage_ready_by_staff_id) ELSE triage_ready_by_staff_id END,
            triage_ready_at = CASE WHEN $3 THEN COALESCE(triage_ready_at, now()) ELSE triage_ready_at END,
            left_at = CASE WHEN $5 THEN COALESCE(left_at, now()) ELSE left_at END,
            queue_position = CASE WHEN $5 THEN NULL ELSE queue_position END,
            estimated_wait_minutes = CASE WHEN $5 THEN NULL ELSE estimated_wait_minutes END
        WHERE id = $1
        RETURNING {WR_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(entry_id)
        .bind(new_status.as_pg_str())
        .bind(set_triage_ready)
        .bind(triage_ready_by_staff_id)
        .bind(mark_left)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_entry(row))
}

pub async fn mark_entry_admitted(
    tx: &mut Transaction<'_, Postgres>,
    appointment_id: Uuid,
) -> Result<Option<WaitingRoomEntryView>, DomainError> {
    let sql = format!(
        r#"
        UPDATE waiting_room_entries
        SET status = 'Admitted'::waiting_room_status,
            admitted_at = COALESCE(admitted_at, now()),
            queue_position = NULL,
            estimated_wait_minutes = 0
        WHERE appointment_id = $1
        RETURNING {WR_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(appointment_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row.map(row_to_entry))
}

/// Recomputes 1-based `queue_position` & `estimated_wait_minutes` for all remaining active entries
/// of `doctor_id` using canonical `ORDER BY id ASC FOR UPDATE` lock ordering + single batched `UNNEST` update.
/// Complexity: O(Q log Q) sort + 1 SQL round-trip for Q active patients in a doctor's queue.
pub async fn recompute_doctor_queue_positions(
    tx: &mut Transaction<'_, Postgres>,
    doctor_id: Uuid,
) -> Result<Vec<WaitingRoomEntryView>, DomainError> {
    let lock_sql = format!(
        r#"
        SELECT {WR_COLS}
        FROM waiting_room_entries
        WHERE doctor_id = $1
          AND status IN (
              'Waiting'::waiting_room_status,
              'TriageInProgress'::waiting_room_status,
              'DeviceIssue'::waiting_room_status,
              'ReadyForDoctor'::waiting_room_status
          )
        ORDER BY id ASC
        FOR UPDATE
        "#
    );
    let rows = sqlx::query(&lock_sql)
        .bind(doctor_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let mut active: Vec<WaitingRoomEntryView> = rows.into_iter().map(row_to_entry).collect();
    let appt_ids: Vec<Uuid> = active.iter().map(|e| e.appointment_id).collect();
    let urgent_ids: HashSet<Uuid> = sqlx::query_scalar::<_, Uuid>(
        "SELECT appointment_id FROM triage_intakes WHERE appointment_id = ANY($1::uuid[]) AND urgent_flag = TRUE",
    )
    .bind(&appt_ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .into_iter()
    .collect();

    // Order matches rank_waiting_room_queue: urgent first, then ReadyForDoctor, then FIFO joined_at
    active.sort_by(|a, b| {
        let urg_a = urgent_ids.contains(&a.appointment_id);
        let urg_b = urgent_ids.contains(&b.appointment_id);
        let ready_a = a.status == WaitingRoomStatus::ReadyForDoctor.as_pg_str();
        let ready_b = b.status == WaitingRoomStatus::ReadyForDoctor.as_pg_str();
        urg_b
            .cmp(&urg_a)
            .then_with(|| ready_b.cmp(&ready_a))
            .then_with(|| a.joined_at.cmp(&b.joined_at))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut ids = Vec::with_capacity(active.len());
    let mut positions = Vec::with_capacity(active.len());
    let mut waits = Vec::with_capacity(active.len());
    for (idx, entry) in active.iter_mut().enumerate() {
        let pos = (idx + 1) as i32;
        let eta = estimate_wait_minutes(pos);
        entry.queue_position = Some(pos);
        entry.estimated_wait_minutes = Some(eta);
        ids.push(entry.id);
        positions.push(pos);
        waits.push(eta);
    }

    sqlx::query(
        r#"
        UPDATE waiting_room_entries AS w
        SET queue_position = v.pos,
            estimated_wait_minutes = v.eta
        FROM UNNEST($1::uuid[], $2::int4[], $3::int2[]) AS v(id, pos, eta)
        WHERE w.id = v.id
        "#,
    )
    .bind(&ids)
    .bind(&positions)
    .bind(&waits)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(active)
}

fn row_to_entry(r: PgRow) -> WaitingRoomEntryView {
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
