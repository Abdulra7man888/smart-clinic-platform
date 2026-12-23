//! SQL Repository for Patient Insurance Policies & NPHIES Eligibility Queue (`SCR-025`, `SCR-051`).
//! Encrypts `policy_number` and `member_id` via Cloud KMS AEAD (`FieldCipher`) + HMAC blind index.

use crate::adapters::FieldCipher;
use crate::db::map_sqlx_error;
use crate::repos::payment_repo::f64_to_decimal_2dp;
use chrono::{NaiveDate, Utc};
use clinic_domain::billing_insurance::insurance::{
    mask_sensitive_id, InsurancePolicyInput, InsurancePolicyView, ListEligibilityQueueQuery,
    VerifyEligibilityRequest,
};
use clinic_domain::shared::{error::DomainError, pagination::HybridPageMeta};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

const POLICY_COLS: &str = r#"
    id, patient_id, insurer_name, insurer_code,
    policy_number_encrypted, member_id_encrypted, encryption_key_version,
    plan_tier, copay_amount::FLOAT8 AS copay_amount, copay_percent::FLOAT8 AS copay_percent,
    annual_deductible::FLOAT8 AS annual_deductible, deductible_met::FLOAT8 AS deductible_met,
    coverage_start_date, coverage_end_date,
    eligibility_status::TEXT AS eligibility_status, eligibility_verified_at,
    is_primary, is_active
"#;

pub struct PolicyForVerification {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub insurer_code: String,
    pub decrypted_member_id: String,
    pub coverage_end_date: NaiveDate,
}

pub async fn resolve_staff_member_id(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    clinic_id: Uuid,
) -> Result<Option<Uuid>, DomainError> {
    sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM staff_members WHERE user_id = $1 AND clinic_id = $2 AND is_active = TRUE LIMIT 1",
    )
    .bind(user_id)
    .bind(clinic_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

pub async fn list_patient_policies(
    tx: &mut Transaction<'_, Postgres>,
    cipher: &dyn FieldCipher,
    patient_id: Uuid,
) -> Result<Vec<InsurancePolicyView>, DomainError> {
    let sql = format!(
        "SELECT {POLICY_COLS} FROM insurance_policies WHERE patient_id = $1 AND anonymized_at IS NULL ORDER BY is_primary DESC, created_at DESC"
    );
    let rows = sqlx::query(&sql)
        .bind(patient_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    rows.into_iter().map(|r| row_to_policy(r, cipher)).collect()
}

pub async fn create_policy(
    tx: &mut Transaction<'_, Postgres>,
    cipher: &dyn FieldCipher,
    patient_id: Uuid,
    input: &InsurancePolicyInput,
) -> Result<InsurancePolicyView, DomainError> {
    let pol_ct = cipher.encrypt(input.policy_number.trim().as_bytes(), 1)?;
    let pol_hash = cipher.blind_index_hmac(&input.policy_number.trim().to_ascii_uppercase())?;
    let mem_ct = cipher.encrypt(input.member_id.trim().as_bytes(), 1)?;
    let mem_hash = cipher.blind_index_hmac(&input.member_id.trim().to_ascii_uppercase())?;

    if input.is_primary {
        sqlx::query(
            "UPDATE insurance_policies SET is_primary = FALSE WHERE patient_id = $1 AND is_primary = TRUE",
        )
        .bind(patient_id)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    }

    let sql = format!(
        r#"
        INSERT INTO insurance_policies (
            patient_id, insurer_name, insurer_code,
            policy_number_encrypted, policy_number_hash,
            member_id_encrypted, member_id_hash, encryption_key_version,
            plan_tier, coverage_start_date, coverage_end_date,
            card_front_storage_key, card_back_storage_key, is_primary
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, 1, $8, $9, $10, $11, $12, $13)
        RETURNING {POLICY_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(patient_id)
        .bind(input.insurer_name.trim())
        .bind(input.insurer_code.as_deref().map(str::trim))
        .bind(&pol_ct)
        .bind(&pol_hash)
        .bind(&mem_ct)
        .bind(&mem_hash)
        .bind(input.plan_tier.as_deref().map(str::trim))
        .bind(input.coverage_start_date)
        .bind(input.coverage_end_date)
        .bind(input.card_front_storage_key.as_deref())
        .bind(input.card_back_storage_key.as_deref())
        .bind(input.is_primary)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row_to_policy(row, cipher)
}

pub async fn update_policy(
    tx: &mut Transaction<'_, Postgres>,
    cipher: &dyn FieldCipher,
    patient_id: Uuid,
    policy_id: Uuid,
    input: &InsurancePolicyInput,
) -> Result<Option<InsurancePolicyView>, DomainError> {
    let pol_ct = cipher.encrypt(input.policy_number.trim().as_bytes(), 1)?;
    let pol_hash = cipher.blind_index_hmac(&input.policy_number.trim().to_ascii_uppercase())?;
    let mem_ct = cipher.encrypt(input.member_id.trim().as_bytes(), 1)?;
    let mem_hash = cipher.blind_index_hmac(&input.member_id.trim().to_ascii_uppercase())?;

    if input.is_primary {
        sqlx::query(
            "UPDATE insurance_policies SET is_primary = FALSE WHERE patient_id = $1 AND id <> $2 AND is_primary = TRUE",
        )
        .bind(patient_id)
        .bind(policy_id)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    }

    let sql = format!(
        r#"
        UPDATE insurance_policies
        SET insurer_name = $3, insurer_code = $4,
            policy_number_encrypted = $5, policy_number_hash = $6,
            member_id_encrypted = $7, member_id_hash = $8, encryption_key_version = 1,
            plan_tier = $9, coverage_start_date = $10, coverage_end_date = $11,
            card_front_storage_key = COALESCE($12, card_front_storage_key),
            card_back_storage_key = COALESCE($13, card_back_storage_key),
            is_primary = $14,
            eligibility_status = 'Unverified'::insurance_eligibility_status,
            eligibility_verified_at = NULL,
            eligibility_verified_by_staff_id = NULL
        WHERE id = $1 AND patient_id = $2 AND anonymized_at IS NULL
        RETURNING {POLICY_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(policy_id)
        .bind(patient_id)
        .bind(input.insurer_name.trim())
        .bind(input.insurer_code.as_deref().map(str::trim))
        .bind(&pol_ct)
        .bind(&pol_hash)
        .bind(&mem_ct)
        .bind(&mem_hash)
        .bind(input.plan_tier.as_deref().map(str::trim))
        .bind(input.coverage_start_date)
        .bind(input.coverage_end_date)
        .bind(input.card_front_storage_key.as_deref())
        .bind(input.card_back_storage_key.as_deref())
        .bind(input.is_primary)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.map(|r| row_to_policy(r, cipher)).transpose()
}

pub async fn list_eligibility_queue(
    tx: &mut Transaction<'_, Postgres>,
    cipher: &dyn FieldCipher,
    query: &ListEligibilityQueueQuery,
) -> Result<(Vec<InsurancePolicyView>, HybridPageMeta), DomainError> {
    let page = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(20).clamp(1, 100);
    let offset = (page - 1) * per_page;

    let total: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*) FROM insurance_policies
        WHERE is_active = TRUE AND anonymized_at IS NULL
          AND ($1::text IS NULL OR eligibility_status = $1::insurance_eligibility_status)
        "#,
    )
    .bind(query.eligibility_status.as_deref())
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let sql = format!(
        r#"
        SELECT {POLICY_COLS} FROM insurance_policies
        WHERE is_active = TRUE AND anonymized_at IS NULL
          AND ($1::text IS NULL OR eligibility_status = $1::insurance_eligibility_status)
        ORDER BY (eligibility_status = 'Unverified'::insurance_eligibility_status) DESC, created_at DESC
        LIMIT $2 OFFSET $3
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(query.eligibility_status.as_deref())
        .bind(per_page)
        .bind(offset)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let data = rows
        .into_iter()
        .map(|r| row_to_policy(r, cipher))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((data, HybridPageMeta::offset(page, per_page, total)))
}

pub async fn get_policy_for_verification(
    tx: &mut Transaction<'_, Postgres>,
    cipher: &dyn FieldCipher,
    policy_id: Uuid,
) -> Result<Option<PolicyForVerification>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT id, patient_id, COALESCE(insurer_code, insurer_name) AS insurer_code,
               member_id_encrypted, encryption_key_version, coverage_end_date
        FROM insurance_policies
        WHERE id = $1 AND anonymized_at IS NULL
        "#,
    )
    .bind(policy_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let Some(r) = row else {
        return Ok(None);
    };
    let key_ver: i16 = r.get("encryption_key_version");
    let mem_bytes: Option<Vec<u8>> = r.get("member_id_encrypted");
    let decrypted_member_id = match mem_bytes {
        Some(ct) => String::from_utf8(cipher.decrypt(&ct, key_ver)?).unwrap_or_default(),
        None => String::new(),
    };
    Ok(Some(PolicyForVerification {
        id: r.get("id"),
        patient_id: r.get("patient_id"),
        insurer_code: r.get("insurer_code"),
        decrypted_member_id,
        coverage_end_date: r.get("coverage_end_date"),
    }))
}

pub async fn apply_eligibility_result(
    tx: &mut Transaction<'_, Postgres>,
    cipher: &dyn FieldCipher,
    policy_id: Uuid,
    verified_by_staff_id: Option<Uuid>,
    resolved_status: &str,
    req: &VerifyEligibilityRequest,
) -> Result<Option<InsurancePolicyView>, DomainError> {
    let copay_amt = req.copay_amount.map(f64_to_decimal_2dp).transpose()?;
    let copay_pct = req.copay_percent.map(f64_to_decimal_2dp).transpose()?;
    let annual_ded = req.annual_deductible.map(f64_to_decimal_2dp).transpose()?;
    let ded_met = req.deductible_met.map(f64_to_decimal_2dp).transpose()?;

    let sql = format!(
        r#"
        UPDATE insurance_policies
        SET eligibility_status = $2::insurance_eligibility_status,
            eligibility_verified_at = $3,
            eligibility_verified_by_staff_id = $4,
            copay_amount = COALESCE($5, copay_amount),
            copay_percent = COALESCE($6, copay_percent),
            annual_deductible = COALESCE($7, annual_deductible),
            deductible_met = COALESCE($8, deductible_met)
        WHERE id = $1 AND anonymized_at IS NULL
        RETURNING {POLICY_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(policy_id)
        .bind(resolved_status)
        .bind(Utc::now())
        .bind(verified_by_staff_id)
        .bind(copay_amt)
        .bind(copay_pct)
        .bind(annual_ded)
        .bind(ded_met)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.map(|r| row_to_policy(r, cipher)).transpose()
}

fn row_to_policy(
    r: sqlx::postgres::PgRow,
    cipher: &dyn FieldCipher,
) -> Result<InsurancePolicyView, DomainError> {
    let key_ver: i16 = r.get("encryption_key_version");
    let pol_masked = r
        .get::<Option<Vec<u8>>, _>("policy_number_encrypted")
        .and_then(|ct| cipher.decrypt(&ct, key_ver).ok())
        .and_then(|pt| String::from_utf8(pt).ok())
        .map(|s| mask_sensitive_id(&s));
    let mem_masked = r
        .get::<Option<Vec<u8>>, _>("member_id_encrypted")
        .and_then(|ct| cipher.decrypt(&ct, key_ver).ok())
        .and_then(|pt| String::from_utf8(pt).ok())
        .map(|s| mask_sensitive_id(&s));

    Ok(InsurancePolicyView {
        id: r.get("id"),
        patient_id: r.get("patient_id"),
        insurer_name: r.get("insurer_name"),
        insurer_code: r.get("insurer_code"),
        policy_number_masked: pol_masked,
        member_id_masked: mem_masked,
        plan_tier: r.get("plan_tier"),
        copay_amount: r.get("copay_amount"),
        copay_percent: r.get("copay_percent"),
        annual_deductible: r.get("annual_deductible"),
        deductible_met: r.get("deductible_met"),
        coverage_start_date: r.get("coverage_start_date"),
        coverage_end_date: r.get("coverage_end_date"),
        eligibility_status: r.get("eligibility_status"),
        eligibility_verified_at: r.get("eligibility_verified_at"),
        is_primary: r.get("is_primary"),
        is_active: r.get("is_active"),
    })
}
