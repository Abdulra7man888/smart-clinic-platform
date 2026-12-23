//! SQL-only repository for Care Plans, Care Plan Tasks, and Specialist Referrals
//! (`SCR-021`, `SCR-036`, `SCR-043`).

use crate::db::map_sqlx_error;
use chrono::Utc;
use clinic_domain::{
    ehr_clinical::{
        care_plans_referrals::{
            CarePlanInput, CarePlanStatus, CarePlanTaskStatus, CarePlanTaskUpdateInput,
            ReferralInput,
        },
        chart::{CarePlanTaskView, CarePlanView, ReferralView},
    },
    shared::{error::DomainError, pagination::CursorPageMeta},
};
use serde_json::Value;
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct CarePlanTaskLockRow {
    pub id: Uuid,
    pub clinic_id: Uuid,
    pub care_plan_id: Uuid,
    pub patient_id: Uuid,
    pub assigned_staff_id: Option<Uuid>,
}

const CARE_PLAN_COLS: &str = r#"
    id, clinic_id, encounter_id, patient_id, doctor_id, assigned_nurse_staff_id,
    title, goals, lifestyle_instructions, medication_adherence_schedule,
    education_handouts, follow_up_due_date, status::TEXT AS status
"#;

const TASK_COLS: &str = r#"
    id, care_plan_id, patient_id, assigned_staff_id,
    task_type::TEXT AS task_type, title, instructions, due_at,
    status::TEXT AS status, completed_at, outcome_notes
"#;

const REFERRAL_COLS: &str = r#"
    id, encounter_id, patient_id, referring_doctor_id,
    referral_type::TEXT AS referral_type, target_department_id, target_doctor_id,
    external_specialist_name, external_facility_name,
    urgency::TEXT AS urgency, clinical_summary, reason_for_referral,
    status::TEXT AS status
"#;

pub async fn verify_staff_in_clinic(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    staff_id: Option<Uuid>,
) -> Result<(), DomainError> {
    let Some(sid) = staff_id else {
        return Ok(());
    };
    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM staff_members WHERE id = $1 AND clinic_id = $2 AND staff_role = 'Nurse'::staff_role AND is_active = TRUE)",
    )
    .bind(sid)
    .bind(clinic_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    if !exists {
        return Err(DomainError::validation_field(
            "assigned_nurse_staff_id",
            "INVALID_STAFF",
            "Assigned nurse must be an active Nurse in the active clinic",
        ));
    }
    Ok(())
}

pub async fn verify_referral_targets(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    dept_id: Option<Uuid>,
    doctor_id: Option<Uuid>,
) -> Result<(), DomainError> {
    if let Some(did) = dept_id {
        let exists = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM departments WHERE id = $1 AND clinic_id = $2 AND is_active = TRUE)",
        )
        .bind(did)
        .bind(clinic_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
        if !exists {
            return Err(DomainError::validation_field(
                "target_department_id",
                "INVALID_DEPARTMENT",
                "Target department does not exist in the active clinic",
            ));
        }
    }
    if let Some(doc_id) = doctor_id {
        let exists = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM clinic_doctors WHERE doctor_id = $1 AND clinic_id = $2 AND is_active = TRUE)",
        )
        .bind(doc_id)
        .bind(clinic_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
        if !exists {
            return Err(DomainError::validation_field(
                "target_doctor_id",
                "INVALID_DOCTOR",
                "Target doctor is not assigned to the active clinic",
            ));
        }
    }
    Ok(())
}

pub async fn create_care_plan(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    encounter_id: Uuid,
    patient_id: Uuid,
    doctor_id: Uuid,
    input: &CarePlanInput,
) -> Result<CarePlanView, DomainError> {
    let status = input.status.unwrap_or(CarePlanStatus::Active);
    let sql = format!(
        r#"
        INSERT INTO care_plans (
            clinic_id, encounter_id, patient_id, doctor_id, assigned_nurse_staff_id,
            title, goals, lifestyle_instructions, medication_adherence_schedule,
            education_handouts, follow_up_due_date, status
        )
        VALUES (
            $1, $2, $3, $4, $5,
            $6, $7, $8, $9,
            $10, $11, $12::care_plan_status
        )
        RETURNING {CARE_PLAN_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(encounter_id)
        .bind(patient_id)
        .bind(doctor_id)
        .bind(input.assigned_nurse_staff_id)
        .bind(input.title.trim())
        .bind(Value::Array(input.goals.clone()))
        .bind(opt_trim(input.lifestyle_instructions.as_deref()))
        .bind(Value::Array(input.medication_adherence_schedule.clone()))
        .bind(Value::Array(input.education_handouts.clone()))
        .bind(input.follow_up_due_date)
        .bind(status.as_pg_str())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let plan_id: Uuid = row.get("id");
    let derived = input.derive_initial_tasks(Utc::now());
    let mut tasks = Vec::with_capacity(derived.len());
    let task_sql = format!(
        r#"
        INSERT INTO care_plan_tasks (
            clinic_id, care_plan_id, patient_id, assigned_staff_id,
            task_type, title, instructions, due_at
        )
        VALUES ($1, $2, $3, $4, $5::care_plan_task_type, $6, $7, $8)
        RETURNING {TASK_COLS}
        "#
    );
    for item in derived {
        let t_row = sqlx::query(&task_sql)
            .bind(clinic_id)
            .bind(plan_id)
            .bind(patient_id)
            .bind(item.assigned_staff_id)
            .bind(item.task_type.as_pg_str())
            .bind(&item.title)
            .bind(item.instructions.as_deref())
            .bind(item.due_at)
            .fetch_one(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
        tasks.push(row_to_task(t_row));
    }

    Ok(row_to_care_plan(row, tasks))
}

pub async fn update_care_plan(
    tx: &mut Transaction<'_, Postgres>,
    encounter_id: Uuid,
    input: &CarePlanInput,
) -> Result<CarePlanView, DomainError> {
    let sql = format!(
        r#"
        UPDATE care_plans
        SET assigned_nurse_staff_id = $2,
            title = $3,
            goals = $4,
            lifestyle_instructions = $5,
            medication_adherence_schedule = $6,
            education_handouts = $7,
            follow_up_due_date = $8,
            status = COALESCE($9::care_plan_status, status)
        WHERE encounter_id = $1
        RETURNING {CARE_PLAN_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(encounter_id)
        .bind(input.assigned_nurse_staff_id)
        .bind(input.title.trim())
        .bind(Value::Array(input.goals.clone()))
        .bind(opt_trim(input.lifestyle_instructions.as_deref()))
        .bind(Value::Array(input.medication_adherence_schedule.clone()))
        .bind(Value::Array(input.education_handouts.clone()))
        .bind(input.follow_up_due_date)
        .bind(input.status.map(CarePlanStatus::as_pg_str))
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
        .ok_or_else(|| {
            DomainError::NotFound("Care plan not found for this encounter".to_string())
        })?;

    let plan_id: Uuid = row.get("id");
    let clinic_id: Uuid = row.get("clinic_id");
    let patient_id: Uuid = row.get("patient_id");

    // Keep pending/in-progress non-medication tasks synced with the assigned nurse.
    sqlx::query(
        r#"
        UPDATE care_plan_tasks
        SET assigned_staff_id = $2
        WHERE care_plan_id = $1
          AND status IN ('Pending'::care_plan_task_status, 'InProgress'::care_plan_task_status)
          AND task_type <> 'MedicationReminder'::care_plan_task_type
        "#,
    )
    .bind(plan_id)
    .bind(input.assigned_nurse_staff_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let mut map = fetch_tasks_for_plans(tx, &[plan_id]).await?;
    let mut tasks = map.remove(&plan_id).unwrap_or_default();

    // Materialize newly added goals as tasks in O(G + T) without duplicating existing ones.
    let existing_titles: HashSet<String> = tasks
        .iter()
        .map(|t| t.title.trim().to_ascii_lowercase())
        .collect();
    let new_derived = input.derive_initial_tasks(Utc::now());
    let task_sql = format!(
        r#"
        INSERT INTO care_plan_tasks (
            clinic_id, care_plan_id, patient_id, assigned_staff_id,
            task_type, title, instructions, due_at
        )
        VALUES ($1, $2, $3, $4, $5::care_plan_task_type, $6, $7, $8)
        RETURNING {TASK_COLS}
        "#
    );
    for item in new_derived {
        if existing_titles.contains(&item.title.trim().to_ascii_lowercase()) {
            continue;
        }
        let t_row = sqlx::query(&task_sql)
            .bind(clinic_id)
            .bind(plan_id)
            .bind(patient_id)
            .bind(item.assigned_staff_id)
            .bind(item.task_type.as_pg_str())
            .bind(&item.title)
            .bind(item.instructions.as_deref())
            .bind(item.due_at)
            .fetch_one(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
        tasks.push(row_to_task(t_row));
    }

    Ok(row_to_care_plan(row, tasks))
}

/// Lists patient's care plans with batched `ANY($1::uuid[])` task hydration (`O(P + T)`, zero N+1).
pub async fn list_patient_care_plans(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
) -> Result<Vec<CarePlanView>, DomainError> {
    let sql = format!(
        r#"
        SELECT {CARE_PLAN_COLS}
        FROM care_plans
        WHERE patient_id = $1
        ORDER BY
            CASE status WHEN 'Active' THEN 0 ELSE 1 END,
            created_at DESC
        LIMIT 50
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(patient_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let plan_ids: Vec<Uuid> = rows.iter().map(|r| r.get("id")).collect();
    let mut tasks_by_plan = if plan_ids.is_empty() {
        HashMap::new()
    } else {
        fetch_tasks_for_plans(tx, &plan_ids).await?
    };

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let pid: Uuid = r.get("id");
        let tasks = tasks_by_plan.remove(&pid).unwrap_or_default();
        out.push(row_to_care_plan(r, tasks));
    }
    Ok(out)
}

/// Keyset cursor paginated Nurse CarePlanTask queue (`SCR-043`, `O(log N + k)`).
pub async fn list_nurse_care_plan_tasks(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    assigned_staff_id: Option<Uuid>,
    status_filter: Option<CarePlanTaskStatus>,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<CarePlanTaskView>, CursorPageMeta), DomainError> {
    let clamped = limit.clamp(1, 100);
    let sql = format!(
        r#"
        SELECT {TASK_COLS}
        FROM care_plan_tasks
        WHERE clinic_id = $1
          AND (
              $2::uuid IS NULL
              OR assigned_staff_id = $2
              OR (assigned_staff_id IS NULL AND task_type <> 'MedicationReminder'::care_plan_task_type)
          )
          AND ($3::care_plan_task_status IS NULL OR status = $3::care_plan_task_status)
          AND ($4::uuid IS NULL OR id < $4)
        ORDER BY id DESC
        LIMIT $5
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(assigned_staff_id)
        .bind(status_filter.map(CarePlanTaskStatus::as_pg_str))
        .bind(cursor)
        .bind(clamped + 1)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut items: Vec<CarePlanTaskView> = rows.into_iter().map(row_to_task).collect();
    let meta = CursorPageMeta::from_items(&mut items, clamped, |t| t.id);
    Ok((items, meta))
}

pub async fn lock_care_plan_task_for_update(
    tx: &mut Transaction<'_, Postgres>,
    task_id: Uuid,
) -> Result<Option<CarePlanTaskLockRow>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT id, clinic_id, care_plan_id, patient_id, assigned_staff_id
        FROM care_plan_tasks
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(task_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(row.map(|r| CarePlanTaskLockRow {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        care_plan_id: r.get("care_plan_id"),
        patient_id: r.get("patient_id"),
        assigned_staff_id: r.get("assigned_staff_id"),
    }))
}

pub async fn update_care_plan_task(
    tx: &mut Transaction<'_, Postgres>,
    task_id: Uuid,
    input: &CarePlanTaskUpdateInput,
) -> Result<CarePlanTaskView, DomainError> {
    let sql = format!(
        r#"
        UPDATE care_plan_tasks
        SET status = $2::care_plan_task_status,
            completed_at = CASE
                WHEN $2::care_plan_task_status = 'Completed' THEN COALESCE(completed_at, now())
                ELSE NULL
            END,
            outcome_notes = COALESCE($3, outcome_notes)
        WHERE id = $1
        RETURNING {TASK_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(task_id)
        .bind(input.status.as_pg_str())
        .bind(opt_trim(input.outcome_notes.as_deref()))
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok(row_to_task(row))
}

pub async fn insert_referral(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    encounter_id: Uuid,
    patient_id: Uuid,
    referring_doctor_id: Uuid,
    input: &ReferralInput,
) -> Result<ReferralView, DomainError> {
    let sql = format!(
        r#"
        INSERT INTO referrals (
            clinic_id, encounter_id, patient_id, referring_doctor_id,
            referral_type, target_department_id, target_doctor_id,
            external_specialist_name, external_facility_name, external_contact_info,
            urgency, clinical_summary, reason_for_referral
        )
        VALUES (
            $1, $2, $3, $4,
            $5::referral_type, $6, $7,
            $8, $9, $10,
            $11::referral_urgency, $12, $13
        )
        RETURNING {REFERRAL_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(encounter_id)
        .bind(patient_id)
        .bind(referring_doctor_id)
        .bind(input.referral_type.as_pg_str())
        .bind(input.target_department_id)
        .bind(input.target_doctor_id)
        .bind(opt_trim(input.external_specialist_name.as_deref()))
        .bind(opt_trim(input.external_facility_name.as_deref()))
        .bind(opt_trim(input.external_contact_info.as_deref()))
        .bind(input.urgency.as_pg_str())
        .bind(input.clinical_summary.trim())
        .bind(input.reason_for_referral.trim())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok(ReferralView {
        id: row.get("id"),
        encounter_id: row.get("encounter_id"),
        patient_id: row.get("patient_id"),
        referring_doctor_id: row.get("referring_doctor_id"),
        referral_type: row.get("referral_type"),
        target_department_id: row.get("target_department_id"),
        target_doctor_id: row.get("target_doctor_id"),
        external_specialist_name: row.get("external_specialist_name"),
        external_facility_name: row.get("external_facility_name"),
        urgency: row.get("urgency"),
        clinical_summary: row.get("clinical_summary"),
        reason_for_referral: row.get("reason_for_referral"),
        status: row.get("status"),
    })
}

async fn fetch_tasks_for_plans(
    tx: &mut Transaction<'_, Postgres>,
    plan_ids: &[Uuid],
) -> Result<HashMap<Uuid, Vec<CarePlanTaskView>>, DomainError> {
    let sql = format!(
        r#"
        SELECT {TASK_COLS}
        FROM care_plan_tasks
        WHERE care_plan_id = ANY($1)
        ORDER BY due_at ASC, id ASC
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(plan_ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut out: HashMap<Uuid, Vec<CarePlanTaskView>> = HashMap::new();
    for r in rows {
        let task = row_to_task(r);
        out.entry(task.care_plan_id).or_default().push(task);
    }
    Ok(out)
}

fn opt_trim(val: Option<&str>) -> Option<&str> {
    val.map(str::trim).filter(|s| !s.is_empty())
}

fn json_to_vec(val: Value) -> Vec<Value> {
    match val {
        Value::Array(arr) => arr,
        _ => Vec::new(),
    }
}

fn row_to_care_plan(r: PgRow, tasks: Vec<CarePlanTaskView>) -> CarePlanView {
    CarePlanView {
        id: r.get("id"),
        encounter_id: r.get("encounter_id"),
        patient_id: r.get("patient_id"),
        doctor_id: r.get("doctor_id"),
        assigned_nurse_staff_id: r.get("assigned_nurse_staff_id"),
        title: r.get("title"),
        goals: json_to_vec(r.get("goals")),
        lifestyle_instructions: r.get("lifestyle_instructions"),
        medication_adherence_schedule: json_to_vec(r.get("medication_adherence_schedule")),
        education_handouts: json_to_vec(r.get("education_handouts")),
        follow_up_due_date: r.get("follow_up_due_date"),
        status: r.get("status"),
        tasks,
    }
}

fn row_to_task(r: PgRow) -> CarePlanTaskView {
    CarePlanTaskView {
        id: r.get("id"),
        care_plan_id: r.get("care_plan_id"),
        patient_id: r.get("patient_id"),
        assigned_staff_id: r.get("assigned_staff_id"),
        task_type: r.get("task_type"),
        title: r.get("title"),
        instructions: r.get("instructions"),
        due_at: r.get("due_at"),
        status: r.get("status"),
        completed_at: r.get("completed_at"),
        outcome_notes: r.get("outcome_notes"),
    }
}
