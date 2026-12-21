use crate::db::map_sqlx_error;
use crate::security::cipher::sha256_hex;
use clinic_domain::identity_tenancy::{
    consent_models::ConsentTemplateView,
    org_models::{
        BranchInput, BranchView, ClinicInput, ClinicSettingsUpdate, ClinicView,
        ConsentTemplateInput, DepartmentInput, DepartmentView, RoomInput, RoomView,
    },
};
use clinic_domain::shared::{auth::Locale, error::DomainError};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

const CLINIC_COLS: &str = r#"
    id, name, name_ar, slug::TEXT AS slug, logo_url, primary_color,
    tax_registration_number, commercial_registration_number,
    default_currency::TEXT AS default_currency, default_timezone,
    default_locale::TEXT AS default_locale, cancellation_free_window_hours,
    no_show_grace_minutes, late_cancel_fee_percent::FLOAT8 AS late_cancel_fee_percent,
    break_glass_ttl_minutes, retention_years_clinical, retention_years_financial,
    notification_channels_config, status::TEXT AS status
"#;

fn row_to_clinic(r: sqlx::postgres::PgRow) -> ClinicView {
    let loc: String = r.get("default_locale");
    ClinicView {
        id: r.get("id"),
        name: r.get("name"),
        name_ar: r.get("name_ar"),
        slug: r.get("slug"),
        logo_url: r.get("logo_url"),
        primary_color: r.get("primary_color"),
        tax_registration_number: r.get("tax_registration_number"),
        commercial_registration_number: r.get("commercial_registration_number"),
        default_currency: r.get("default_currency"),
        default_timezone: r.get("default_timezone"),
        default_locale: if loc == "ar" { Locale::Ar } else { Locale::En },
        cancellation_free_window_hours: r.get("cancellation_free_window_hours"),
        no_show_grace_minutes: r.get("no_show_grace_minutes"),
        late_cancel_fee_percent: r.get("late_cancel_fee_percent"),
        break_glass_ttl_minutes: r.get("break_glass_ttl_minutes"),
        retention_years_clinical: r.get("retention_years_clinical"),
        retention_years_financial: r.get("retention_years_financial"),
        notification_channels_config: r.get("notification_channels_config"),
        status: r.get("status"),
    }
}

pub async fn list_clinics(
    tx: &mut Transaction<'_, Postgres>,
    is_platform_admin: bool,
    allowed_clinic_ids: &[Uuid],
) -> Result<Vec<ClinicView>, DomainError> {
    let rows = if is_platform_admin {
        let sql = format!("SELECT {CLINIC_COLS} FROM clinics ORDER BY created_at DESC");
        sqlx::query(&sql)
            .fetch_all(&mut **tx)
            .await
            .map_err(map_sqlx_error)?
    } else {
        let sql = format!(
            "SELECT {CLINIC_COLS} FROM clinics WHERE id = ANY($1::uuid[]) ORDER BY created_at DESC"
        );
        sqlx::query(&sql)
            .bind(allowed_clinic_ids)
            .fetch_all(&mut **tx)
            .await
            .map_err(map_sqlx_error)?
    };
    Ok(rows.into_iter().map(row_to_clinic).collect())
}

pub async fn create_clinic(
    tx: &mut Transaction<'_, Postgres>,
    input: &ClinicInput,
) -> Result<ClinicView, DomainError> {
    let sql = format!(
        r#"
        INSERT INTO clinics (
            name, name_ar, slug, logo_url, primary_color,
            tax_registration_number, commercial_registration_number
        )
        VALUES ($1, $2, $3::citext, $4, $5, $6, $7)
        RETURNING {CLINIC_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(input.name.trim())
        .bind(input.name_ar.trim())
        .bind(input.slug.trim())
        .bind(input.logo_url.as_deref())
        .bind(input.primary_color.trim())
        .bind(input.tax_registration_number.as_deref())
        .bind(input.commercial_registration_number.as_deref())
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_clinic(row))
}

pub async fn get_clinic_by_id(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
) -> Result<Option<ClinicView>, DomainError> {
    let sql = format!("SELECT {CLINIC_COLS} FROM clinics WHERE id = $1");
    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row.map(row_to_clinic))
}

pub async fn update_clinic_settings(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    req: &ClinicSettingsUpdate,
) -> Result<ClinicView, DomainError> {
    let sql = format!(
        r#"
        UPDATE clinics
        SET name = COALESCE($2, name),
            name_ar = COALESCE($3, name_ar),
            logo_url = COALESCE($4, logo_url),
            primary_color = COALESCE($5, primary_color),
            default_locale = COALESCE($6::locale_code, default_locale),
            cancellation_free_window_hours = COALESCE($7, cancellation_free_window_hours),
            no_show_grace_minutes = COALESCE($8, no_show_grace_minutes),
            late_cancel_fee_percent = COALESCE($9::numeric(5,2), late_cancel_fee_percent),
            break_glass_ttl_minutes = COALESCE($10, break_glass_ttl_minutes),
            retention_years_clinical = COALESCE($11, retention_years_clinical),
            retention_years_financial = COALESCE($12, retention_years_financial),
            notification_channels_config = COALESCE($13, notification_channels_config)
        WHERE id = $1
        RETURNING {CLINIC_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(req.name.as_deref())
        .bind(req.name_ar.as_deref())
        .bind(req.logo_url.as_deref())
        .bind(req.primary_color.as_deref())
        .bind(req.default_locale.map(|l| l.as_pg_str()))
        .bind(req.cancellation_free_window_hours)
        .bind(req.no_show_grace_minutes)
        .bind(req.late_cancel_fee_percent)
        .bind(req.break_glass_ttl_minutes)
        .bind(req.retention_years_clinical)
        .bind(req.retention_years_financial)
        .bind(req.notification_channels_config.as_ref())
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
        .ok_or_else(|| DomainError::NotFound("Clinic not found".to_string()))?;
    Ok(row_to_clinic(row))
}

pub async fn list_branches(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
) -> Result<Vec<BranchView>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT id, clinic_id, name, name_ar, code, branch_type::TEXT AS branch_type,
               address_line1, city, country_code::TEXT AS country_code, timezone,
               phone, operating_hours, is_active
        FROM branches
        WHERE clinic_id = $1
        ORDER BY created_at ASC
        "#,
    )
    .bind(clinic_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(rows.into_iter().map(row_to_branch).collect())
}

pub async fn create_branch(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    input: &BranchInput,
) -> Result<BranchView, DomainError> {
    let row = sqlx::query(
        r#"
        INSERT INTO branches (
            clinic_id, name, name_ar, code, branch_type,
            address_line1, city, timezone, phone, operating_hours, is_active
        )
        VALUES (
            $1, $2, $3, $4, $5::branch_type,
            $6, $7, $8, $9, COALESCE($10, '{}'::jsonb), $11
        )
        RETURNING id, clinic_id, name, name_ar, code, branch_type::TEXT AS branch_type,
                  address_line1, city, country_code::TEXT AS country_code, timezone,
                  phone, operating_hours, is_active
        "#,
    )
    .bind(clinic_id)
    .bind(input.name.trim())
    .bind(input.name_ar.trim())
    .bind(input.code.trim())
    .bind(&input.branch_type)
    .bind(input.address_line1.as_deref())
    .bind(input.city.as_deref())
    .bind(input.timezone.trim())
    .bind(input.phone.as_deref())
    .bind(input.operating_hours.as_ref())
    .bind(input.is_active)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(row_to_branch(row))
}

pub async fn update_branch(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    branch_id: Uuid,
    input: &BranchInput,
) -> Result<BranchView, DomainError> {
    let row = sqlx::query(
        r#"
        UPDATE branches
        SET name = $3, name_ar = $4, code = $5, branch_type = $6::branch_type,
            address_line1 = $7, city = $8, timezone = $9, phone = $10,
            operating_hours = COALESCE($11, operating_hours), is_active = $12
        WHERE id = $1 AND clinic_id = $2
        RETURNING id, clinic_id, name, name_ar, code, branch_type::TEXT AS branch_type,
                  address_line1, city, country_code::TEXT AS country_code, timezone,
                  phone, operating_hours, is_active
        "#,
    )
    .bind(branch_id)
    .bind(clinic_id)
    .bind(input.name.trim())
    .bind(input.name_ar.trim())
    .bind(input.code.trim())
    .bind(&input.branch_type)
    .bind(input.address_line1.as_deref())
    .bind(input.city.as_deref())
    .bind(input.timezone.trim())
    .bind(input.phone.as_deref())
    .bind(input.operating_hours.as_ref())
    .bind(input.is_active)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Branch not found".to_string()))?;
    Ok(row_to_branch(row))
}

pub async fn list_departments(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    branch_id: Option<Uuid>,
) -> Result<Vec<DepartmentView>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT id, clinic_id, branch_id, name, name_ar, specialty_code,
               description, description_ar, icon_name, is_active
        FROM departments
        WHERE clinic_id = $1 AND ($2::uuid IS NULL OR branch_id = $2)
        ORDER BY name ASC
        "#,
    )
    .bind(clinic_id)
    .bind(branch_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(rows.into_iter().map(row_to_department).collect())
}

pub async fn create_department(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    input: &DepartmentInput,
) -> Result<DepartmentView, DomainError> {
    let row = sqlx::query(
        r#"
        INSERT INTO departments (
            clinic_id, branch_id, name, name_ar, specialty_code,
            description, description_ar, is_active
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id, clinic_id, branch_id, name, name_ar, specialty_code,
                  description, description_ar, icon_name, is_active
        "#,
    )
    .bind(clinic_id)
    .bind(input.branch_id)
    .bind(input.name.trim())
    .bind(input.name_ar.trim())
    .bind(input.specialty_code.trim())
    .bind(input.description.as_deref())
    .bind(input.description_ar.as_deref())
    .bind(input.is_active)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(row_to_department(row))
}

pub async fn update_department(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    dept_id: Uuid,
    input: &DepartmentInput,
) -> Result<DepartmentView, DomainError> {
    let row = sqlx::query(
        r#"
        UPDATE departments
        SET branch_id = $3, name = $4, name_ar = $5, specialty_code = $6,
            description = $7, description_ar = $8, is_active = $9
        WHERE id = $1 AND clinic_id = $2
        RETURNING id, clinic_id, branch_id, name, name_ar, specialty_code,
                  description, description_ar, icon_name, is_active
        "#,
    )
    .bind(dept_id)
    .bind(clinic_id)
    .bind(input.branch_id)
    .bind(input.name.trim())
    .bind(input.name_ar.trim())
    .bind(input.specialty_code.trim())
    .bind(input.description.as_deref())
    .bind(input.description_ar.as_deref())
    .bind(input.is_active)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Department not found".to_string()))?;
    Ok(row_to_department(row))
}

pub async fn list_rooms(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    branch_id: Option<Uuid>,
) -> Result<Vec<RoomView>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT id, clinic_id, branch_id, department_id, room_number, name, name_ar,
               floor, room_type, equipment_tags, operational_status::TEXT AS operational_status,
               is_active, updated_at
        FROM rooms
        WHERE clinic_id = $1 AND deleted_at IS NULL AND ($2::uuid IS NULL OR branch_id = $2)
        ORDER BY room_number ASC
        "#,
    )
    .bind(clinic_id)
    .bind(branch_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(rows.into_iter().map(row_to_room).collect())
}

async fn ensure_department_in_branch(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    branch_id: Uuid,
    department_id: Option<Uuid>,
) -> Result<(), DomainError> {
    let Some(dept_id) = department_id else {
        return Ok(());
    };
    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM departments WHERE id = $1 AND clinic_id = $2 AND branch_id = $3)",
    )
    .bind(dept_id)
    .bind(clinic_id)
    .bind(branch_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    if !exists {
        return Err(DomainError::validation_field(
            "department_id",
            "INVALID_DEPARTMENT_SCOPE",
            "department_id must belong to the specified clinic and branch",
        ));
    }
    Ok(())
}

pub async fn create_room(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    input: &RoomInput,
) -> Result<RoomView, DomainError> {
    ensure_department_in_branch(tx, clinic_id, input.branch_id, input.department_id).await?;
    let row = sqlx::query(
        r#"
        INSERT INTO rooms (
            clinic_id, branch_id, department_id, room_number, name, name_ar,
            floor, room_type, equipment_tags
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        RETURNING id, clinic_id, branch_id, department_id, room_number, name, name_ar,
                  floor, room_type, equipment_tags, operational_status::TEXT AS operational_status,
                  is_active, updated_at
        "#,
    )
    .bind(clinic_id)
    .bind(input.branch_id)
    .bind(input.department_id)
    .bind(input.room_number.trim())
    .bind(input.name.trim())
    .bind(input.name_ar.as_deref())
    .bind(input.floor.as_deref())
    .bind(input.room_type.trim())
    .bind(&input.equipment_tags)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(row_to_room(row))
}

pub async fn update_room(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    room_id: Uuid,
    input: &RoomInput,
) -> Result<RoomView, DomainError> {
    ensure_department_in_branch(tx, clinic_id, input.branch_id, input.department_id).await?;
    let row = sqlx::query(
        r#"
        UPDATE rooms
        SET branch_id = $3, department_id = $4, room_number = $5, name = $6,
            name_ar = $7, floor = $8, room_type = $9, equipment_tags = $10
        WHERE id = $1 AND clinic_id = $2 AND deleted_at IS NULL
        RETURNING id, clinic_id, branch_id, department_id, room_number, name, name_ar,
                  floor, room_type, equipment_tags, operational_status::TEXT AS operational_status,
                  is_active, updated_at
        "#,
    )
    .bind(room_id)
    .bind(clinic_id)
    .bind(input.branch_id)
    .bind(input.department_id)
    .bind(input.room_number.trim())
    .bind(input.name.trim())
    .bind(input.name_ar.as_deref())
    .bind(input.floor.as_deref())
    .bind(input.room_type.trim())
    .bind(&input.equipment_tags)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Room not found".to_string()))?;
    Ok(row_to_room(row))
}

pub async fn soft_delete_room(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    room_id: Uuid,
) -> Result<bool, DomainError> {
    let done = sqlx::query(
        "UPDATE rooms SET deleted_at = now(), is_active = FALSE WHERE id = $1 AND clinic_id = $2 AND deleted_at IS NULL",
    )
    .bind(room_id)
    .bind(clinic_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(done.rows_affected() == 1)
}

pub async fn list_consent_templates(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Option<Uuid>,
) -> Result<Vec<ConsentTemplateView>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT id, clinic_id, consent_type::TEXT AS consent_type, version,
               title, title_ar, body_markdown, body_markdown_ar,
               document_hash, is_active, is_mandatory, effective_from
        FROM consent_templates
        WHERE clinic_id IS NULL OR clinic_id = $1
        ORDER BY consent_type ASC, effective_from DESC
        "#,
    )
    .bind(clinic_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(rows.into_iter().map(row_to_consent_template).collect())
}

pub async fn publish_consent_template(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Option<Uuid>,
    created_by_user_id: Uuid,
    input: &ConsentTemplateInput,
) -> Result<ConsentTemplateView, DomainError> {
    let hash = sha256_hex(&format!(
        "{}:{}:{}:{}",
        input.consent_type, input.version, input.body_markdown, input.body_markdown_ar
    ));
    let row = sqlx::query(
        r#"
        INSERT INTO consent_templates (
            clinic_id, consent_type, version, title, title_ar,
            body_markdown, body_markdown_ar, document_hash,
            is_mandatory, effective_from, created_by_user_id
        )
        VALUES (
            $1, $2::consent_type, $3, $4, $5,
            $6, $7, $8, $9, COALESCE($10, now()), $11
        )
        RETURNING id, clinic_id, consent_type::TEXT AS consent_type, version,
                  title, title_ar, body_markdown, body_markdown_ar,
                  document_hash, is_active, is_mandatory, effective_from
        "#,
    )
    .bind(clinic_id)
    .bind(&input.consent_type)
    .bind(input.version.trim())
    .bind(input.title.trim())
    .bind(input.title_ar.trim())
    .bind(&input.body_markdown)
    .bind(&input.body_markdown_ar)
    .bind(&hash)
    .bind(input.is_mandatory)
    .bind(input.effective_from)
    .bind(created_by_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(row_to_consent_template(row))
}

pub(crate) fn row_to_branch(r: sqlx::postgres::PgRow) -> BranchView {
    BranchView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        name: r.get("name"),
        name_ar: r.get("name_ar"),
        code: r.get("code"),
        branch_type: r.get("branch_type"),
        address_line1: r.get("address_line1"),
        city: r.get("city"),
        country_code: r.get("country_code"),
        timezone: r.get("timezone"),
        phone: r.get("phone"),
        operating_hours: r.get("operating_hours"),
        is_active: r.get("is_active"),
    }
}

pub(crate) fn row_to_department(r: sqlx::postgres::PgRow) -> DepartmentView {
    DepartmentView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        branch_id: r.get("branch_id"),
        name: r.get("name"),
        name_ar: r.get("name_ar"),
        specialty_code: r.get("specialty_code"),
        description: r.get("description"),
        description_ar: r.get("description_ar"),
        icon_name: r.get("icon_name"),
        is_active: r.get("is_active"),
    }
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

fn row_to_consent_template(r: sqlx::postgres::PgRow) -> ConsentTemplateView {
    ConsentTemplateView {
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
    }
}
