//! SQL-only repository for chronological patient EHR timeline (`SCR-020`).
//! Uses a single pruned `UNION ALL` + composite keyset cursor `(occurred_at, entity_id)`
//! for `O(log N + k)` time and `O(k)` memory with zero `OFFSET` degradation.

use crate::db::map_sqlx_error;
use chrono::{DateTime, Utc};
use clinic_domain::{
    ehr_clinical::chart::{
        PatientTimelineItemView, PatientTimelineResponse, TimelineCursor, TimelineItemType,
    },
    shared::{error::DomainError, pagination::CursorPageMeta},
};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

pub async fn get_patient_timeline(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    item_type: Option<TimelineItemType>,
    cursor: Option<TimelineCursor>,
    limit: i64,
) -> Result<PatientTimelineResponse, DomainError> {
    let clamped = limit.clamp(1, 100);
    let filter_str = item_type.map(TimelineItemType::as_str);
    let cursor_ts = cursor.map(|c| c.occurred_at);
    let cursor_id = cursor.map(|c| c.entity_id);

    // Complexity: O(log N + k) per active branch via patient_id + timestamp indexes;
    // O(k) memory bounded by limit + 1.
    let rows = sqlx::query(
        r#"
        WITH timeline_union AS (
            SELECT
                'Encounter'::TEXT AS item_type,
                e.started_at AS occurred_at,
                e.id AS entity_id,
                (e.encounter_type::TEXT || ' visit (' || e.encounter_number || ') — ' || e.status::TEXT) AS summary,
                jsonb_build_object(
                    'encounter_number', e.encounter_number,
                    'encounter_type', e.encounter_type::TEXT,
                    'status', e.status::TEXT,
                    'doctor_id', e.doctor_id,
                    'clinic_id', e.clinic_id,
                    'started_at', e.started_at,
                    'ended_at', e.ended_at
                ) AS payload
            FROM encounters e
            WHERE e.patient_id = $1
              AND ($2::TEXT IS NULL OR $2 = 'Encounter')

            UNION ALL

            SELECT
                'Diagnosis'::TEXT AS item_type,
                d.created_at AS occurred_at,
                d.id AS entity_id,
                (d.icd10_code || ' — ' || d.icd10_description) AS summary,
                jsonb_build_object(
                    'encounter_id', d.encounter_id,
                    'icd10_code', d.icd10_code,
                    'icd10_description', d.icd10_description,
                    'diagnosis_type', d.diagnosis_type::TEXT,
                    'clinical_status', d.clinical_status::TEXT,
                    'onset_date', d.onset_date
                ) AS payload
            FROM diagnoses d
            WHERE d.patient_id = $1
              AND ($2::TEXT IS NULL OR $2 = 'Diagnosis')

            UNION ALL

            SELECT
                'Allergy'::TEXT AS item_type,
                a.created_at AS occurred_at,
                a.id AS entity_id,
                (a.allergen_name || ' (' || a.severity::TEXT || ') — ' || a.reaction) AS summary,
                jsonb_build_object(
                    'allergen_name', a.allergen_name,
                    'allergen_type', a.allergen_type::TEXT,
                    'severity', a.severity::TEXT,
                    'status', a.status::TEXT,
                    'reaction', a.reaction,
                    'rxnorm_or_atc_code', a.rxnorm_or_atc_code
                ) AS payload
            FROM allergies a
            WHERE a.patient_id = $1
              AND ($2::TEXT IS NULL OR $2 = 'Allergy')

            UNION ALL

            SELECT
                'Referral'::TEXT AS item_type,
                r.created_at AS occurred_at,
                r.id AS entity_id,
                (r.referral_type::TEXT || ' referral (' || r.urgency::TEXT || ') — ' || r.reason_for_referral) AS summary,
                jsonb_build_object(
                    'encounter_id', r.encounter_id,
                    'referral_type', r.referral_type::TEXT,
                    'urgency', r.urgency::TEXT,
                    'status', r.status::TEXT,
                    'external_facility_name', r.external_facility_name,
                    'external_specialist_name', r.external_specialist_name,
                    'reason_for_referral', r.reason_for_referral
                ) AS payload
            FROM referrals r
            WHERE r.patient_id = $1
              AND ($2::TEXT IS NULL OR $2 = 'Referral')

            UNION ALL

            SELECT
                'Attachment'::TEXT AS item_type,
                m.created_at AS occurred_at,
                m.id AS entity_id,
                (m.category::TEXT || ': ' || m.file_name) AS summary,
                jsonb_build_object(
                    'category', m.category::TEXT,
                    'file_name', m.file_name,
                    'mime_type', m.mime_type,
                    'file_size_bytes', m.file_size_bytes,
                    'scan_status', m.scan_status::TEXT,
                    'ocr_status', m.ocr_status::TEXT,
                    'encounter_id', m.encounter_id
                ) AS payload
            FROM medical_attachments m
            WHERE m.patient_id = $1
              AND ($2::TEXT IS NULL OR $2 = 'Attachment')
        )
        SELECT item_type, occurred_at, entity_id, summary, payload
        FROM timeline_union
        WHERE (
            $3::TIMESTAMPTZ IS NULL
            OR (occurred_at, entity_id) < ($3::TIMESTAMPTZ, $4::UUID)
        )
        ORDER BY occurred_at DESC, entity_id DESC
        LIMIT $5
        "#,
    )
    .bind(patient_id)
    .bind(filter_str)
    .bind(cursor_ts)
    .bind(cursor_id)
    .bind(clamped + 1)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let raw_type: String = row.get("item_type");
        items.push(PatientTimelineItemView {
            item_type: TimelineItemType::parse_filter(&raw_type)?,
            occurred_at: row.get::<DateTime<Utc>, _>("occurred_at"),
            entity_id: row.get("entity_id"),
            summary: row.get("summary"),
            payload: row.get("payload"),
        });
    }

    let limit_usize = clamped as usize;
    let has_more = items.len() > limit_usize;
    if has_more {
        items.truncate(limit_usize);
    }
    let next_cursor = if has_more {
        items.last().map(|last| {
            TimelineCursor {
                occurred_at: last.occurred_at,
                entity_id: last.entity_id,
            }
            .encode()
        })
    } else {
        None
    };

    Ok(PatientTimelineResponse {
        data: items,
        meta: CursorPageMeta {
            limit: clamped,
            has_more,
            next_cursor,
        },
    })
}
