//! Focused SQL-Only Repository for Post-Visit `follow_up_messages` & Doctor Inbox Threads
//! (`SCR-019`, `SCR-038`, `FR-7.2`).
//!
//! Algorithmic & Locking Highlights:
//! - Single `LEFT JOIN LATERAL` inbox projection (`O(log N + k)` keyset cursor pagination, zero N+1).
//! - Canonical lock ordering (`encounters FOR UPDATE` -> `follow_up_messages INSERT`) matching
//!   PostgreSQL trigger `trg_01_follow_up_messages_limits`.
//! - Batched single-statement read-receipt `UPDATE`.

use crate::db::map_sqlx_error;
use chrono::{DateTime, Utc};
use clinic_domain::consultations_media::follow_up::{
    compute_remaining_patient_messages, FollowUpThreadSummaryView,
};
use clinic_domain::identity_tenancy::patient_models::PatientSummaryView;
use clinic_domain::shared::{
    auth::ActorRole,
    error::DomainError,
    pagination::{clamp_cursor_limit, CursorPageMeta},
};
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};
use uuid::Uuid;

/// Encounter scope and follow-up quota metadata.
#[derive(Debug, Clone)]
pub struct EncounterFollowUpScope {
    pub encounter_id: Uuid,
    pub clinic_id: Uuid,
    pub patient_id: Uuid,
    pub doctor_id: Uuid,
    pub follow_up_chat_expires_at: Option<DateTime<Utc>>,
    pub follow_up_message_limit: i16,
}

/// Raw AEAD-encrypted follow-up message row returned for service-layer decryption.
#[derive(Debug, Clone)]
pub struct EncryptedFollowUpRow {
    pub id: Uuid,
    pub encounter_id: Uuid,
    pub sender_user_id: Uuid,
    pub sender_role: ActorRole,
    pub body_encrypted: Vec<u8>,
    pub encryption_key_version: i16,
    pub attachment_storage_key: Option<String>,
    pub read_at: Option<DateTime<Utc>>,
    pub sent_at: DateTime<Utc>,
}

const SCOPE_COLS: &str = r#"
    id AS encounter_id, clinic_id, patient_id, doctor_id,
    follow_up_chat_expires_at, follow_up_message_limit
"#;

const MESSAGE_COLS: &str = r#"
    id, encounter_id, sender_user_id, sender_role::TEXT AS sender_role,
    body_encrypted, encryption_key_version, attachment_storage_key,
    read_at, sent_at
"#;

pub async fn get_encounter_follow_up_scope(
    tx: &mut Transaction<'_, Postgres>,
    encounter_id: Uuid,
) -> Result<Option<EncounterFollowUpScope>, DomainError> {
    let sql = format!("SELECT {SCOPE_COLS} FROM encounters WHERE id = $1");
    let row = sqlx::query(&sql)
        .bind(encounter_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row.map(row_to_scope))
}

/// Serializes concurrent follow-up sends per encounter using a transaction-scoped advisory lock
/// before reading the encounter under `rls_select_encounters`.
///
/// Why not `SELECT ... FROM encounters FOR UPDATE`?
/// Under PostgreSQL 16 `NOBYPASSRLS`, `encounters` is clinician-only writable (`rls_update_encounters`
/// excludes `Patient`), and `SELECT ... FOR UPDATE` enforces `FOR UPDATE` RLS policies (causing
/// `Patient` senders to see 0 rows). Taking `pg_advisory_xact_lock` here serializes concurrent
/// sends cleanly with zero RLS conflict and zero `FOR SHARE -> FOR UPDATE` upgrade deadlock when
/// `SECURITY DEFINER` trigger `trg_01_follow_up_messages_limits` locks `encounters FOR UPDATE`.
pub async fn lock_encounter_for_follow_up(
    tx: &mut Transaction<'_, Postgres>,
    encounter_id: Uuid,
) -> Result<Option<EncounterFollowUpScope>, DomainError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text, 0))")
        .bind(encounter_id)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    get_encounter_follow_up_scope(tx, encounter_id).await
}

pub async fn count_patient_messages(
    tx: &mut Transaction<'_, Postgres>,
    encounter_id: Uuid,
) -> Result<i64, DomainError> {
    sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COUNT(*)::BIGINT
        FROM follow_up_messages
        WHERE encounter_id = $1 AND sender_role = 'Patient'::user_role
        "#,
    )
    .bind(encounter_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

/// Lists Doctor's post-visit follow-up inbox threads using a single `LEFT JOIN LATERAL`
/// aggregate and UUIDv7 keyset pagination (`O(log N + k)` time, `O(k)` space, zero N+1).
pub async fn list_doctor_follow_up_threads_keyset(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    doctor_id: Uuid,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<FollowUpThreadSummaryView>, CursorPageMeta), DomainError> {
    let limit = clamp_cursor_limit(limit);
    let fetch_limit = limit + 1;

    let rows = sqlx::query(
        r#"
        SELECT
            e.id AS encounter_id,
            e.follow_up_chat_expires_at,
            e.follow_up_message_limit,
            p.id AS p_id,
            p.mrn AS p_mrn,
            p.first_name AS p_first_name,
            p.last_name AS p_last_name,
            p.full_name_ar AS p_full_name_ar,
            p.date_of_birth AS p_date_of_birth,
            p.biological_sex::TEXT AS p_biological_sex,
            p.guardian_patient_id AS p_guardian_patient_id,
            p.guardian_relationship::TEXT AS p_guardian_relationship,
            COALESCE(agg.unread_count, 0)::BIGINT AS unread_count,
            COALESCE(agg.patient_sent_count, 0)::BIGINT AS patient_sent_count,
            agg.last_message_at
        FROM encounters e
        JOIN patients p ON p.id = e.patient_id
        LEFT JOIN LATERAL (
            SELECT
                COUNT(*) FILTER (
                    WHERE fm.sender_role = 'Patient'::user_role AND fm.read_at IS NULL
                ) AS unread_count,
                COUNT(*) FILTER (
                    WHERE fm.sender_role = 'Patient'::user_role
                ) AS patient_sent_count,
                MAX(fm.sent_at) AS last_message_at
            FROM follow_up_messages fm
            WHERE fm.encounter_id = e.id
        ) agg ON TRUE
        WHERE e.clinic_id = $1
          AND e.doctor_id = $2
          AND (
              e.follow_up_chat_expires_at IS NOT NULL
              OR agg.last_message_at IS NOT NULL
              OR e.status = 'Finalized'::encounter_status
          )
          AND ($3::uuid IS NULL OR e.id < $3)
        ORDER BY e.id DESC
        LIMIT $4
        "#,
    )
    .bind(clinic_id)
    .bind(doctor_id)
    .bind(cursor)
    .bind(fetch_limit)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let msg_limit: i16 = row.get("follow_up_message_limit");
        let patient_sent: i64 = row.get("patient_sent_count");
        items.push(FollowUpThreadSummaryView {
            encounter_id: row.get("encounter_id"),
            patient: PatientSummaryView {
                id: row.get("p_id"),
                mrn: row.get("p_mrn"),
                first_name: row.get("p_first_name"),
                last_name: row.get("p_last_name"),
                full_name_ar: row.get("p_full_name_ar"),
                date_of_birth: row.get("p_date_of_birth"),
                biological_sex: row.get("p_biological_sex"),
                guardian_patient_id: row.get("p_guardian_patient_id"),
                guardian_relationship: row.get("p_guardian_relationship"),
            },
            unread_count: row.get("unread_count"),
            remaining_patient_messages: compute_remaining_patient_messages(msg_limit, patient_sent),
            expires_at: row.get("follow_up_chat_expires_at"),
            last_message_at: row.get("last_message_at"),
        });
    }

    let meta = CursorPageMeta::from_items(&mut items, limit, |t| t.encounter_id);
    Ok((items, meta))
}

/// Keyset UUIDv7 cursor pagination over follow-up messages (`O(log N + k)` time, `O(k)` space).
pub async fn list_follow_up_messages_keyset(
    tx: &mut Transaction<'_, Postgres>,
    encounter_id: Uuid,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<EncryptedFollowUpRow>, CursorPageMeta), DomainError> {
    let limit = clamp_cursor_limit(limit);
    let fetch_limit = limit + 1;

    let sql = format!(
        r#"
        SELECT {MESSAGE_COLS}
        FROM follow_up_messages
        WHERE encounter_id = $1
          AND ($2::uuid IS NULL OR id < $2)
        ORDER BY id DESC
        LIMIT $3
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(encounter_id)
        .bind(cursor)
        .bind(fetch_limit)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        items.push(row_to_encrypted_message(row)?);
    }
    let meta = CursorPageMeta::from_items(&mut items, limit, |m| m.id);
    Ok((items, meta))
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_follow_up_message(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    encounter_id: Uuid,
    patient_id: Uuid,
    sender_user_id: Uuid,
    sender_role: ActorRole,
    body_encrypted: &[u8],
    encryption_key_version: i16,
    attachment_storage_key: Option<&str>,
) -> Result<EncryptedFollowUpRow, DomainError> {
    let sql = format!(
        r#"
        INSERT INTO follow_up_messages (
            clinic_id, encounter_id, patient_id, sender_user_id,
            sender_role, body_encrypted, encryption_key_version,
            attachment_storage_key
        )
        VALUES ($1, $2, $3, $4, $5::user_role, $6, $7, $8)
        RETURNING {MESSAGE_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(encounter_id)
        .bind(patient_id)
        .bind(sender_user_id)
        .bind(sender_role.as_pg_str())
        .bind(body_encrypted)
        .bind(encryption_key_version)
        .bind(attachment_storage_key)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row_to_encrypted_message(row)
}

/// Batched single-statement read-receipt update (`O(U)` where `U` = unread messages in thread).
pub async fn mark_unread_messages_read(
    tx: &mut Transaction<'_, Postgres>,
    encounter_id: Uuid,
    reader_user_id: Uuid,
) -> Result<u64, DomainError> {
    let res = sqlx::query(
        r#"
        UPDATE follow_up_messages
        SET read_at = now()
        WHERE encounter_id = $1
          AND sender_user_id <> $2
          AND read_at IS NULL
        "#,
    )
    .bind(encounter_id)
    .bind(reader_user_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(res.rows_affected())
}

fn row_to_scope(row: PgRow) -> EncounterFollowUpScope {
    EncounterFollowUpScope {
        encounter_id: row.get("encounter_id"),
        clinic_id: row.get("clinic_id"),
        patient_id: row.get("patient_id"),
        doctor_id: row.get("doctor_id"),
        follow_up_chat_expires_at: row.get("follow_up_chat_expires_at"),
        follow_up_message_limit: row.get("follow_up_message_limit"),
    }
}

fn row_to_encrypted_message(row: PgRow) -> Result<EncryptedFollowUpRow, DomainError> {
    let role_raw: String = row.get("sender_role");
    let sender_role = match role_raw.as_str() {
        "Patient" => ActorRole::Patient,
        "Doctor" => ActorRole::Doctor,
        "Nurse" => ActorRole::Nurse,
        "Receptionist" => ActorRole::Receptionist,
        "BillingSpecialist" => ActorRole::BillingSpecialist,
        "Admin" => ActorRole::Admin,
        other => {
            return Err(DomainError::Internal(format!(
                "invalid follow_up_messages.sender_role: {other}"
            )));
        }
    };
    Ok(EncryptedFollowUpRow {
        id: row.get("id"),
        encounter_id: row.get("encounter_id"),
        sender_user_id: row.get("sender_user_id"),
        sender_role,
        body_encrypted: row.get("body_encrypted"),
        encryption_key_version: row.get("encryption_key_version"),
        attachment_storage_key: row.get("attachment_storage_key"),
        read_at: row.get("read_at"),
        sent_at: row.get("sent_at"),
    })
}
