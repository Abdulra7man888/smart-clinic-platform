use crate::db::map_sqlx_error;
use clinic_domain::identity_tenancy::consent_models::{ConsentRecordView, ConsentTemplateView};
use clinic_domain::shared::{error::DomainError, pagination::CursorPageMeta};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

/// Returns active mandatory `ConsentTemplate` versions (global + active clinic)
/// not yet signed with an unrevoked `accepted = true` `ConsentRecord` for `patient_id`.
pub async fn get_pending_mandatory_consents(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    clinic_id: Option<Uuid>,
) -> Result<Vec<ConsentTemplateView>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT ct.id, ct.clinic_id, ct.consent_type::TEXT AS consent_type,
               ct.version, ct.title, ct.title_ar, ct.body_markdown, ct.body_markdown_ar,
               ct.document_hash, ct.is_active, ct.is_mandatory, ct.effective_from
        FROM consent_templates ct
        WHERE ct.is_active = TRUE
          AND ct.is_mandatory = TRUE
          AND ct.effective_from <= now()
          AND (ct.clinic_id IS NULL OR ct.clinic_id = $2)
          AND NOT EXISTS (
              SELECT 1
              FROM consent_records cr
              WHERE cr.patient_id = $1
                AND cr.accepted = TRUE
                AND cr.revoked_at IS NULL
                AND (
                    cr.consent_template_id = ct.id
                    OR (cr.consent_type = ct.consent_type AND cr.policy_version = ct.version)
                )
          )
        ORDER BY ct.consent_type ASC, ct.effective_from DESC
        "#,
    )
    .bind(patient_id)
    .bind(clinic_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(rows
        .into_iter()
        .map(|r| ConsentTemplateView {
            id: r.get("id"),
            clinic_id: r.get("clinic_id"),
            consent_type: r.get("consent_type"),
            version: r.get("version"),
            title: r.get("title"),
            title_ar: r.get("title_ar"),
            body_markdown: r.get("body_markdown"),
            body_markdown_ar: r.get("body_markdown_ar"),
            document_hash: r.get("document_hash"),
            is_active: r.get("is_active"),
            is_mandatory: r.get("is_mandatory"),
            effective_from: r.get("effective_from"),
        })
        .collect())
}

pub async fn list_consent_records(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<ConsentRecordView>, CursorPageMeta), DomainError> {
    let clamped = limit.clamp(1, 100);
    let fetch_limit = clamped + 1;

    let rows = sqlx::query(
        r#"
        SELECT id, clinic_id, patient_id, signed_by_user_id, consent_template_id,
               consent_type::TEXT AS consent_type, policy_version, accepted,
               signed_at, revoked_at, document_hash
        FROM consent_records
        WHERE patient_id = $1
          AND ($2::uuid IS NULL OR id < $2)
        ORDER BY id DESC
        LIMIT $3
        "#,
    )
    .bind(patient_id)
    .bind(cursor)
    .bind(fetch_limit)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let mut items: Vec<ConsentRecordView> = rows.into_iter().map(row_to_consent_record).collect();
    let meta = CursorPageMeta::from_items(&mut items, clamped, |r| r.id);
    Ok((items, meta))
}

#[allow(clippy::too_many_arguments)]
pub async fn create_consent_record(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Option<Uuid>,
    patient_id: Uuid,
    signed_by_user_id: Uuid,
    consent_template_id: Uuid,
    accepted: bool,
    ip_address: Option<&str>,
    user_agent: Option<&str>,
) -> Result<ConsentRecordView, DomainError> {
    let tpl = sqlx::query(
        r#"
        SELECT id, clinic_id, consent_type::TEXT AS consent_type, version, document_hash
        FROM consent_templates
        WHERE id = $1 AND is_active = TRUE
        "#,
    )
    .bind(consent_template_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Consent template not found or inactive".to_string()))?;

    let effective_clinic_id: Option<Uuid> = clinic_id.or_else(|| tpl.get("clinic_id"));
    let consent_type: String = tpl.get("consent_type");
    let version: String = tpl.get("version");
    let document_hash: String = tpl.get("document_hash");

    let row = sqlx::query(
        r#"
        INSERT INTO consent_records (
            clinic_id, patient_id, signed_by_user_id, consent_template_id,
            consent_type, policy_version, accepted, ip_address, user_agent, document_hash
        )
        VALUES (
            $1, $2, $3, $4, $5::consent_type, $6, $7, NULLIF($8, '')::inet, $9, $10
        )
        RETURNING id, clinic_id, patient_id, signed_by_user_id, consent_template_id,
                  consent_type::TEXT AS consent_type, policy_version, accepted,
                  signed_at, revoked_at, document_hash
        "#,
    )
    .bind(effective_clinic_id)
    .bind(patient_id)
    .bind(signed_by_user_id)
    .bind(consent_template_id)
    .bind(&consent_type)
    .bind(&version)
    .bind(accepted)
    .bind(ip_address)
    .bind(user_agent)
    .bind(&document_hash)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(row_to_consent_record(row))
}

pub async fn revoke_consent_record(
    tx: &mut Transaction<'_, Postgres>,
    record_id: Uuid,
) -> Result<ConsentRecordView, DomainError> {
    let existing = sqlx::query("SELECT revoked_at FROM consent_records WHERE id = $1 FOR UPDATE")
        .bind(record_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
        .ok_or_else(|| DomainError::NotFound("Consent record not found".to_string()))?;

    let revoked_at: Option<chrono::DateTime<chrono::Utc>> = existing.get("revoked_at");
    if revoked_at.is_some() {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Consent record has already been revoked".to_string(),
            internal_detail: format!("consent_records {record_id} already revoked"),
        });
    }

    let row = sqlx::query(
        r#"
        UPDATE consent_records
        SET revoked_at = now()
        WHERE id = $1
        RETURNING id, clinic_id, patient_id, signed_by_user_id, consent_template_id,
                  consent_type::TEXT AS consent_type, policy_version, accepted,
                  signed_at, revoked_at, document_hash
        "#,
    )
    .bind(record_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(row_to_consent_record(row))
}

fn row_to_consent_record(r: sqlx::postgres::PgRow) -> ConsentRecordView {
    ConsentRecordView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        patient_id: r.get("patient_id"),
        signed_by_user_id: r.get("signed_by_user_id"),
        consent_template_id: r.get("consent_template_id"),
        consent_type: r.get("consent_type"),
        policy_version: r.get("policy_version"),
        accepted: r.get("accepted"),
        signed_at: r.get("signed_at"),
        revoked_at: r.get("revoked_at"),
        document_hash: r.get("document_hash"),
    }
}
