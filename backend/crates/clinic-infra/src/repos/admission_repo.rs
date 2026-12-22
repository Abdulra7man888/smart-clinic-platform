//! SQL-Only Repository for Atomic Patient Admission (Encounter + VideoSession + Participants)
//! and Lightweight WebSocket Channel ReBAC Lookups.

use crate::db::map_sqlx_error;
use crate::repos::appointment_repo::{row_to_appointment, APPOINTMENT_COLS};
use clinic_domain::consultations_media::waiting_room::{
    EncounterDetailView, EncounterStatus, EncounterType, VideoSessionStatus, VideoSessionView,
};
use clinic_domain::ehr_clinical::triage::TriageIntakeView;
use clinic_domain::scheduling::{fsm::VisitType, models::AppointmentView};
use clinic_domain::shared::error::DomainError;
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};
use std::str::FromStr;
use uuid::Uuid;

const ENCOUNTER_COLS: &str = r#"
    id, clinic_id, branch_id, patient_id, doctor_id,
    appointment_id, async_consultation_id, encounter_number,
    encounter_type::TEXT AS encounter_type, status::TEXT AS status,
    started_at, ended_at, follow_up_chat_expires_at, follow_up_message_limit
"#;

const VIDEO_SESSION_COLS: &str = r#"
    id, clinic_id, appointment_id, livekit_room_name,
    status::TEXT AS status, recording_enabled,
    patient_recording_consent_id, doctor_recording_consent_id,
    ai_scribe_enabled, started_at, ended_at, duration_seconds, abort_reason
"#;

/// Transitions `appointments` (`CheckedIn -> InProgress`) with `admitted_at = now()`.
pub async fn mark_appointment_in_progress(
    tx: &mut Transaction<'_, Postgres>,
    appointment_id: Uuid,
) -> Result<AppointmentView, DomainError> {
    let sql = format!(
        r#"
        UPDATE appointments
        SET status = 'InProgress'::appointment_status,
            admitted_at = COALESCE(admitted_at, now())
        WHERE id = $1
        RETURNING {APPOINTMENT_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(appointment_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row_to_appointment(row)
}

/// Atomically creates (or retrieves existing) `Encounter` for an admitted appointment and links
/// any pre-visit `triage_intakes` row to `encounter_id`.
pub async fn create_or_get_encounter(
    tx: &mut Transaction<'_, Postgres>,
    appt: &AppointmentView,
) -> Result<EncounterDetailView, DomainError> {
    let existing_sql = format!("SELECT {ENCOUNTER_COLS} FROM encounters WHERE appointment_id = $1");
    let row = if let Some(r) = sqlx::query(&existing_sql)
        .bind(appt.id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    {
        r
    } else {
        let enc_id = Uuid::now_v7();
        let enc_number = format!(
            "ENC-{}",
            enc_id.simple().to_string()[20..].to_ascii_uppercase()
        );
        let enc_type = EncounterType::from_visit_type(appt.visit_type);

        let insert_sql = format!(
            r#"
            INSERT INTO encounters (
                id, clinic_id, branch_id, patient_id, doctor_id,
                appointment_id, encounter_number, encounter_type, status
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8::encounter_type, 'Open'::encounter_status)
            RETURNING {ENCOUNTER_COLS}
            "#
        );
        sqlx::query(&insert_sql)
            .bind(enc_id)
            .bind(appt.clinic_id)
            .bind(appt.branch_id)
            .bind(appt.patient_id)
            .bind(appt.doctor_id)
            .bind(appt.id)
            .bind(&enc_number)
            .bind(enc_type.as_pg_str())
            .fetch_one(&mut **tx)
            .await
            .map_err(map_sqlx_error)?
    };

    let enc_id: Uuid = row.get("id");
    let _ = sqlx::query(
        "UPDATE triage_intakes SET encounter_id = $1 WHERE appointment_id = $2 AND encounter_id IS NULL",
    )
    .bind(enc_id)
    .bind(appt.id)
    .execute(&mut **tx)
    .await;

    let triage = crate::repos::triage_repo::get_triage_by_appointment(tx, appt.id).await?;
    row_to_encounter_detail(row, triage)
}

/// Atomically creates (or retrieves existing) `VideoSession` + Doctor & Patient `SessionParticipant` rows.
/// Returns `(VideoSessionView, doctor_participant_id)`.
pub async fn create_or_get_video_session(
    tx: &mut Transaction<'_, Postgres>,
    appt: &AppointmentView,
    doctor_user_id: Uuid,
    doctor_display_name: &str,
) -> Result<(VideoSessionView, Uuid), DomainError> {
    let existing_sql =
        format!("SELECT {VIDEO_SESSION_COLS} FROM video_sessions WHERE appointment_id = $1");
    let vs_row = if let Some(r) = sqlx::query(&existing_sql)
        .bind(appt.id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    {
        r
    } else {
        let room_name = format!("clinic-{}-appt-{}", appt.clinic_id, appt.id);
        let insert_sql = format!(
            r#"
            INSERT INTO video_sessions (clinic_id, appointment_id, livekit_room_name, status)
            VALUES ($1, $2, $3, 'Initializing'::video_session_status)
            RETURNING {VIDEO_SESSION_COLS}
            "#
        );
        sqlx::query(&insert_sql)
            .bind(appt.clinic_id)
            .bind(appt.id)
            .bind(&room_name)
            .fetch_one(&mut **tx)
            .await
            .map_err(map_sqlx_error)?
    };

    let session = row_to_video_session(vs_row)?;
    let connection_mode = if appt.visit_type == VisitType::AudioOnly {
        "AudioOnly"
    } else {
        "Video"
    };

    let doc_identity = format!("doctor:{doctor_user_id}");
    let doctor_participant_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO session_participants (
            clinic_id, video_session_id, user_id, participant_role,
            display_name, livekit_identity, connection_mode
        )
        VALUES ($1, $2, $3, 'Doctor'::participant_role, $4, $5, $6)
        ON CONFLICT (video_session_id, livekit_identity) DO UPDATE
        SET display_name = EXCLUDED.display_name
        RETURNING id
        "#,
    )
    .bind(appt.clinic_id)
    .bind(session.id)
    .bind(doctor_user_id)
    .bind(doctor_display_name)
    .bind(&doc_identity)
    .bind(connection_mode)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    if let Some(p_row) = sqlx::query(
        r#"
        SELECT COALESCE(p.user_id, g.user_id) AS user_id, p.first_name, p.last_name
        FROM patients p
        LEFT JOIN patients g ON g.id = p.guardian_patient_id
        WHERE p.id = $1 AND COALESCE(p.user_id, g.user_id) IS NOT NULL
        "#,
    )
    .bind(appt.patient_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    {
        let pat_uid: Uuid = p_row.get("user_id");
        let first: String = p_row.get("first_name");
        let last: String = p_row.get("last_name");
        let pat_name = format!("{first} {last}");
        let pat_identity = format!("patient:{pat_uid}");
        let _ = sqlx::query(
            r#"
            INSERT INTO session_participants (
                clinic_id, video_session_id, user_id, participant_role,
                display_name, livekit_identity, connection_mode
            )
            VALUES ($1, $2, $3, 'Patient'::participant_role, $4, $5, $6)
            ON CONFLICT (video_session_id, livekit_identity) DO NOTHING
            "#,
        )
        .bind(appt.clinic_id)
        .bind(session.id)
        .bind(pat_uid)
        .bind(&pat_name)
        .bind(&pat_identity)
        .bind(connection_mode)
        .execute(&mut **tx)
        .await;
    }

    Ok((session, doctor_participant_id))
}

pub async fn lookup_room_number(
    tx: &mut Transaction<'_, Postgres>,
    room_id: Uuid,
) -> Result<Option<String>, DomainError> {
    sqlx::query_scalar::<_, String>("SELECT room_number FROM rooms WHERE id = $1")
        .bind(room_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)
}

pub async fn lookup_user_display_name(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
) -> Result<String, DomainError> {
    let name = sqlx::query_scalar::<_, String>("SELECT full_name FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(name.unwrap_or_else(|| "Clinician".to_string()))
}

pub async fn lookup_branch_clinic_id(
    tx: &mut Transaction<'_, Postgres>,
    branch_id: Uuid,
) -> Result<Option<Uuid>, DomainError> {
    sqlx::query_scalar::<_, Uuid>(
        "SELECT clinic_id FROM branches WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(branch_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

pub async fn lookup_doctor_clinic_ids(
    tx: &mut Transaction<'_, Postgres>,
    doctor_id: Uuid,
) -> Result<Vec<Uuid>, DomainError> {
    sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT primary_clinic_id AS clinic_id FROM doctors WHERE id = $1
        UNION
        SELECT clinic_id FROM clinic_doctors WHERE doctor_id = $1 AND is_active = TRUE
        "#,
    )
    .bind(doctor_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

pub async fn lookup_video_session_scope(
    tx: &mut Transaction<'_, Postgres>,
    session_id: Uuid,
) -> Result<Option<(Uuid, Uuid, Uuid)>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT vs.clinic_id, a.patient_id, a.doctor_id
        FROM video_sessions vs
        JOIN appointments a ON a.id = vs.appointment_id
        WHERE vs.id = $1
        "#,
    )
    .bind(session_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(row.map(|r| (r.get("clinic_id"), r.get("patient_id"), r.get("doctor_id"))))
}

pub async fn lookup_encounter_scope(
    tx: &mut Transaction<'_, Postgres>,
    encounter_id: Uuid,
) -> Result<Option<(Uuid, Uuid, Uuid)>, DomainError> {
    let row = sqlx::query("SELECT clinic_id, patient_id, doctor_id FROM encounters WHERE id = $1")
        .bind(encounter_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row.map(|r| (r.get("clinic_id"), r.get("patient_id"), r.get("doctor_id"))))
}

fn row_to_encounter_detail(
    r: PgRow,
    triage: Option<TriageIntakeView>,
) -> Result<EncounterDetailView, DomainError> {
    let enc_type_raw: String = r.get("encounter_type");
    let status_raw: String = r.get("status");
    Ok(EncounterDetailView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        branch_id: r.get("branch_id"),
        patient_id: r.get("patient_id"),
        doctor_id: r.get("doctor_id"),
        appointment_id: r.get("appointment_id"),
        async_consultation_id: r.get("async_consultation_id"),
        encounter_number: r.get("encounter_number"),
        encounter_type: EncounterType::from_str(&enc_type_raw)?,
        status: EncounterStatus::from_str(&status_raw)?,
        started_at: r.get("started_at"),
        ended_at: r.get("ended_at"),
        follow_up_chat_expires_at: r.get("follow_up_chat_expires_at"),
        follow_up_message_limit: r.get("follow_up_message_limit"),
        triage,
        clinical_notes: Vec::new(),
        diagnoses: Vec::new(),
        prescriptions: Vec::new(),
        lab_orders: Vec::new(),
        referrals: Vec::new(),
        care_plan: None,
    })
}

fn row_to_video_session(r: PgRow) -> Result<VideoSessionView, DomainError> {
    let status_raw: String = r.get("status");
    Ok(VideoSessionView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        appointment_id: r.get("appointment_id"),
        livekit_room_name: r.get("livekit_room_name"),
        status: VideoSessionStatus::from_str(&status_raw)?,
        recording_enabled: r.get("recording_enabled"),
        patient_recording_consent_id: r.get("patient_recording_consent_id"),
        doctor_recording_consent_id: r.get("doctor_recording_consent_id"),
        ai_scribe_enabled: r.get("ai_scribe_enabled"),
        started_at: r.get("started_at"),
        ended_at: r.get("ended_at"),
        duration_seconds: r.get("duration_seconds"),
        abort_reason: r.get("abort_reason"),
    })
}
