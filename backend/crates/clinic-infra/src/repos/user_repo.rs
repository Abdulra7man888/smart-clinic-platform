use crate::db::map_sqlx_error;
use chrono::{DateTime, Utc};
use clinic_domain::identity_tenancy::auth_models::{
    derive_is_platform_admin, UpdateCurrentUserRequest, UserProfile, ACCOUNT_LOCKOUT_MINUTES,
    MAX_FAILED_LOGIN_ATTEMPTS,
};
use clinic_domain::shared::{
    auth::{ActorRole, Locale},
    error::DomainError,
};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct UserAuthRecord {
    pub id: Uuid,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub password_hash: Option<String>,
    pub sso_provider: String,
    pub role: ActorRole,
    pub full_name: String,
    pub full_name_ar: Option<String>,
    pub avatar_url: Option<String>,
    pub preferred_locale: Locale,
    pub preferred_timezone: String,
    pub theme_preference: String,
    pub notification_preferences: serde_json::Value,
    pub mfa_enabled: bool,
    pub mfa_secret_encrypted: Option<Vec<u8>>,
    pub mfa_backup_codes_encrypted: Option<Vec<u8>>,
    pub encryption_key_version: i16,
    pub failed_login_attempts: i16,
    pub locked_until: Option<DateTime<Utc>>,
    pub account_status: String,
    pub last_login_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub struct ResolvedLoginContext {
    pub patient_id: Option<Uuid>,
    pub doctor_id: Option<Uuid>,
    pub clinic_ids: Vec<Uuid>,
    pub is_platform_admin: bool,
}

const USER_SELECT_COLS: &str = r#"
    id, email::TEXT AS email, phone, password_hash, sso_provider::TEXT AS sso_provider,
    role::TEXT AS role, full_name, full_name_ar, avatar_url,
    preferred_locale::TEXT AS preferred_locale, preferred_timezone,
    theme_preference::TEXT AS theme_preference, notification_preferences,
    mfa_enabled, mfa_secret_encrypted, mfa_backup_codes_encrypted,
    encryption_key_version, failed_login_attempts, locked_until,
    account_status::TEXT AS account_status, last_login_at
"#;

fn row_to_user_auth(row: &sqlx::postgres::PgRow) -> Result<UserAuthRecord, DomainError> {
    let role_str: String = row.get("role");
    let role = ActorRole::parse_pg_str(&role_str)
        .ok_or_else(|| DomainError::Internal(format!("unknown user role: {role_str}")))?;
    let locale_str: String = row.get("preferred_locale");
    let preferred_locale = if locale_str == "ar" {
        Locale::Ar
    } else {
        Locale::En
    };

    Ok(UserAuthRecord {
        id: row.get("id"),
        email: row.get("email"),
        phone: row.get("phone"),
        password_hash: row.get("password_hash"),
        sso_provider: row.get("sso_provider"),
        role,
        full_name: row.get("full_name"),
        full_name_ar: row.get("full_name_ar"),
        avatar_url: row.get("avatar_url"),
        preferred_locale,
        preferred_timezone: row.get("preferred_timezone"),
        theme_preference: row.get("theme_preference"),
        notification_preferences: row.get("notification_preferences"),
        mfa_enabled: row.get("mfa_enabled"),
        mfa_secret_encrypted: row.get("mfa_secret_encrypted"),
        mfa_backup_codes_encrypted: row.get("mfa_backup_codes_encrypted"),
        encryption_key_version: row.get("encryption_key_version"),
        failed_login_attempts: row.get("failed_login_attempts"),
        locked_until: row.get("locked_until"),
        account_status: row.get("account_status"),
        last_login_at: row.get("last_login_at"),
    })
}

pub fn user_record_to_profile(
    user: &UserAuthRecord,
    ctx: Option<&ResolvedLoginContext>,
) -> UserProfile {
    UserProfile {
        id: user.id,
        email: user.email.clone(),
        phone: user.phone.clone(),
        sso_provider: user.sso_provider.clone(),
        role: user.role,
        full_name: user.full_name.clone(),
        full_name_ar: user.full_name_ar.clone(),
        avatar_url: user.avatar_url.clone(),
        preferred_locale: user.preferred_locale,
        preferred_timezone: user.preferred_timezone.clone(),
        theme_preference: user.theme_preference.clone(),
        notification_preferences: user.notification_preferences.clone(),
        mfa_enabled: user.mfa_enabled,
        account_status: user.account_status.clone(),
        last_login_at: user.last_login_at,
        is_platform_admin: ctx.map(|c| c.is_platform_admin),
        clinic_ids: ctx.map(|c| c.clinic_ids.clone()),
        patient_id: ctx.and_then(|c| c.patient_id),
        doctor_id: ctx.and_then(|c| c.doctor_id),
    }
}

pub async fn find_user_by_identifier(
    tx: &mut Transaction<'_, Postgres>,
    identifier: &str,
) -> Result<Option<UserAuthRecord>, DomainError> {
    let sql = format!(
        "SELECT {USER_SELECT_COLS} FROM users WHERE account_status <> 'Anonymized' AND (email = $1::citext OR phone = $1) LIMIT 1"
    );
    let row = sqlx::query(&sql)
        .bind(identifier.trim())
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.as_ref().map(row_to_user_auth).transpose()
}

pub async fn find_user_by_id(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
) -> Result<Option<UserAuthRecord>, DomainError> {
    let sql = format!("SELECT {USER_SELECT_COLS} FROM users WHERE id = $1");
    let row = sqlx::query(&sql)
        .bind(user_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.as_ref().map(row_to_user_auth).transpose()
}

/// Locks the user row `FOR UPDATE` to prevent TOCTOU races on single-use MFA backup-code consumption.
pub async fn find_user_by_id_for_update(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
) -> Result<Option<UserAuthRecord>, DomainError> {
    let sql = format!("SELECT {USER_SELECT_COLS} FROM users WHERE id = $1 FOR UPDATE");
    let row = sqlx::query(&sql)
        .bind(user_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.as_ref().map(row_to_user_auth).transpose()
}

pub async fn find_user_by_sso(
    tx: &mut Transaction<'_, Postgres>,
    provider: &str,
    subject_id: &str,
) -> Result<Option<UserAuthRecord>, DomainError> {
    let sql = format!(
        "SELECT {USER_SELECT_COLS} FROM users WHERE sso_provider = $1::sso_provider AND sso_subject_id = $2 LIMIT 1"
    );
    let row = sqlx::query(&sql)
        .bind(provider)
        .bind(subject_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.as_ref().map(row_to_user_auth).transpose()
}

#[allow(clippy::too_many_arguments)]
pub async fn create_patient_user(
    tx: &mut Transaction<'_, Postgres>,
    email: Option<&str>,
    phone: Option<&str>,
    password_hash: Option<&str>,
    sso_provider: &str,
    sso_subject_id: Option<&str>,
    full_name: &str,
    full_name_ar: Option<&str>,
    preferred_locale: Locale,
    preferred_timezone: &str,
    account_status: &str,
) -> Result<UserAuthRecord, DomainError> {
    let sql = format!(
        r#"
        INSERT INTO users (
            email, phone, password_hash, sso_provider, sso_subject_id,
            role, full_name, full_name_ar, preferred_locale, preferred_timezone, account_status,
            email_verified_at
        )
        VALUES (
            $1::citext, $2, $3, $4::sso_provider, $5,
            'Patient'::user_role, $6, $7, $8::locale_code, $9, $10::account_status,
            CASE WHEN $10 = 'Active' AND $1 IS NOT NULL THEN now() ELSE NULL END
        )
        RETURNING {USER_SELECT_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(email)
        .bind(phone)
        .bind(password_hash)
        .bind(sso_provider)
        .bind(sso_subject_id)
        .bind(full_name)
        .bind(full_name_ar)
        .bind(preferred_locale.as_pg_str())
        .bind(preferred_timezone)
        .bind(account_status)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row_to_user_auth(&row)
}

/// Resolves patient/doctor/staff memberships via `0012` SECURITY DEFINER `auth_resolve_login_context()`.
pub async fn resolve_login_context(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    role: ActorRole,
) -> Result<ResolvedLoginContext, DomainError> {
    let rows = sqlx::query(
        "SELECT patient_id, doctor_id, staff_member_id, staff_clinic_id FROM auth_resolve_login_context($1)",
    )
    .bind(user_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let mut patient_id: Option<Uuid> = None;
    let mut doctor_id: Option<Uuid> = None;
    let mut has_active_staff = false;
    let mut clinic_ids: Vec<Uuid> = Vec::new();

    for row in rows {
        if patient_id.is_none() {
            patient_id = row.get("patient_id");
        }
        if doctor_id.is_none() {
            doctor_id = row.get("doctor_id");
        }
        if row.get::<Option<Uuid>, _>("staff_member_id").is_some() {
            has_active_staff = true;
        }
        if let Some(cid) = row.get::<Option<Uuid>, _>("staff_clinic_id") {
            if !clinic_ids.contains(&cid) {
                clinic_ids.push(cid);
            }
        }
    }

    if let Some(doc_id) = doctor_id {
        let doc_clinics = sqlx::query_scalar::<_, Uuid>(
            r#"
            SELECT primary_clinic_id FROM doctors WHERE id = $1
            UNION
            SELECT clinic_id FROM clinic_doctors WHERE doctor_id = $1 AND is_active = TRUE
            "#,
        )
        .bind(doc_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

        for cid in doc_clinics {
            if !clinic_ids.contains(&cid) {
                clinic_ids.push(cid);
            }
        }
    }

    Ok(ResolvedLoginContext {
        patient_id,
        doctor_id,
        clinic_ids,
        is_platform_admin: derive_is_platform_admin(role, has_active_staff),
    })
}

/// Ensures a Patient user has a linked `patients` row (tries walk-in claim first via `0012`).
pub async fn ensure_or_claim_patient_profile(
    tx: &mut Transaction<'_, Postgres>,
    user: &UserAuthRecord,
) -> Result<Uuid, DomainError> {
    if let Some(existing) =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM patients WHERE user_id = $1 LIMIT 1")
            .bind(user.id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(map_sqlx_error)?
    {
        return Ok(existing);
    }

    if let Some(claimed) =
        sqlx::query_scalar::<_, Option<Uuid>>("SELECT auth_claim_walkin_patient($1, $2, NULL)")
            .bind(user.id)
            .bind(user.phone.as_deref())
            .fetch_one(&mut **tx)
            .await
            .map_err(map_sqlx_error)?
    {
        return Ok(claimed);
    }

    let mut parts = user.full_name.trim().splitn(2, ' ');
    let first_name = parts.next().unwrap_or("Patient").to_string();
    let last_name = parts.next().unwrap_or("-").trim().to_string();
    let last_name = if last_name.is_empty() {
        "-".to_string()
    } else {
        last_name
    };
    let mrn = format!(
        "MRN-{}",
        Uuid::now_v7().simple().to_string()[..12].to_ascii_uppercase()
    );

    sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO patients (
            user_id, guardian_relationship, mrn, first_name, last_name, full_name_ar,
            date_of_birth, contact_email, contact_phone
        )
        VALUES ($1, 'Self'::guardian_relationship, $2, $3, $4, $5, DATE '1990-01-01', $6::citext, $7)
        RETURNING id
        "#,
    )
    .bind(user.id)
    .bind(&mrn)
    .bind(&first_name)
    .bind(&last_name)
    .bind(&user.full_name_ar)
    .bind(user.email.as_deref())
    .bind(user.phone.as_deref())
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

pub async fn record_failed_login(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
) -> Result<(i16, Option<DateTime<Utc>>), DomainError> {
    let row = sqlx::query(
        r#"
        UPDATE users
        SET failed_login_attempts = failed_login_attempts + 1,
            locked_until = CASE
                WHEN failed_login_attempts + 1 >= $2
                THEN now() + ($3 * INTERVAL '1 minute')
                ELSE locked_until
            END
        WHERE id = $1
        RETURNING failed_login_attempts, locked_until
        "#,
    )
    .bind(user_id)
    .bind(MAX_FAILED_LOGIN_ATTEMPTS)
    .bind(ACCOUNT_LOCKOUT_MINUTES)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok((row.get("failed_login_attempts"), row.get("locked_until")))
}

pub async fn record_successful_login(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
) -> Result<(), DomainError> {
    sqlx::query(
        "UPDATE users SET failed_login_attempts = 0, locked_until = NULL, last_login_at = now() WHERE id = $1",
    )
    .bind(user_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(())
}

pub async fn activate_user_account(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    channel: &str,
) -> Result<(), DomainError> {
    sqlx::query(
        r#"
        UPDATE users
        SET account_status = 'Active'::account_status,
            email_verified_at = CASE WHEN $2 = 'Email' THEN COALESCE(email_verified_at, now()) ELSE email_verified_at END,
            phone_verified_at = CASE WHEN $2 = 'SMS' THEN COALESCE(phone_verified_at, now()) ELSE phone_verified_at END,
            last_login_at = now()
        WHERE id = $1
        "#,
    )
    .bind(user_id)
    .bind(channel)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(())
}

pub async fn update_current_user(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    req: &UpdateCurrentUserRequest,
) -> Result<UserAuthRecord, DomainError> {
    let sql = format!(
        r#"
        UPDATE users
        SET full_name = COALESCE($2, full_name),
            full_name_ar = COALESCE($3, full_name_ar),
            preferred_locale = COALESCE($4::locale_code, preferred_locale),
            preferred_timezone = COALESCE($5, preferred_timezone),
            theme_preference = COALESCE($6::theme_mode, theme_preference),
            notification_preferences = COALESCE($7, notification_preferences)
        WHERE id = $1
        RETURNING {USER_SELECT_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(user_id)
        .bind(req.full_name.as_deref())
        .bind(req.full_name_ar.as_deref())
        .bind(req.preferred_locale.map(|l| l.as_pg_str()))
        .bind(req.preferred_timezone.as_deref())
        .bind(req.theme_preference.as_deref())
        .bind(req.notification_preferences.as_ref())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row_to_user_auth(&row)
}

pub async fn update_user_password(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    new_password_hash: &str,
) -> Result<(), DomainError> {
    sqlx::query(
        "UPDATE users SET password_hash = $2, failed_login_attempts = 0, locked_until = NULL WHERE id = $1",
    )
    .bind(user_id)
    .bind(new_password_hash)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(())
}

pub async fn store_mfa_enrollment(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    secret_encrypted: &[u8],
    backup_codes_encrypted: &[u8],
    key_version: i16,
) -> Result<(), DomainError> {
    sqlx::query(
        "UPDATE users SET mfa_secret_encrypted = $2, mfa_backup_codes_encrypted = $3, encryption_key_version = $4 WHERE id = $1",
    )
    .bind(user_id)
    .bind(secret_encrypted)
    .bind(backup_codes_encrypted)
    .bind(key_version)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(())
}

pub async fn set_mfa_enabled(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    enabled: bool,
) -> Result<(), DomainError> {
    if enabled {
        sqlx::query("UPDATE users SET mfa_enabled = TRUE WHERE id = $1")
            .bind(user_id)
            .execute(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
    } else {
        sqlx::query(
            "UPDATE users SET mfa_enabled = FALSE, mfa_secret_encrypted = NULL, mfa_backup_codes_encrypted = NULL WHERE id = $1",
        )
        .bind(user_id)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    }
    Ok(())
}

pub async fn update_mfa_backup_codes(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    backup_codes_encrypted: &[u8],
) -> Result<(), DomainError> {
    sqlx::query("UPDATE users SET mfa_backup_codes_encrypted = $2 WHERE id = $1")
        .bind(user_id)
        .bind(backup_codes_encrypted)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(())
}
