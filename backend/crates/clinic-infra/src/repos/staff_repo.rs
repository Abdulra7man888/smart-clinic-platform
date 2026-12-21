use crate::db::map_sqlx_error;
use clinic_domain::identity_tenancy::doctor_staff_models::{
    CreateStaffMemberRequest, StaffMemberView, UpdateStaffMemberRequest,
};
use clinic_domain::shared::{error::DomainError, pagination::HybridPageMeta};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

pub async fn list_staff_members(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    page: i64,
    per_page: i64,
) -> Result<(Vec<StaffMemberView>, HybridPageMeta), DomainError> {
    let p = page.max(1);
    let pp = per_page.clamp(1, 100);
    let offset = (p - 1) * pp;

    let total =
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM staff_members WHERE clinic_id = $1")
            .bind(clinic_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;

    let rows = sqlx::query(
        r#"
        SELECT sm.id, sm.user_id, sm.clinic_id, sm.branch_id,
               sm.staff_role::TEXT AS staff_role, sm.employee_code, sm.job_title,
               u.full_name, u.email::TEXT AS email, sm.permissions_override, sm.is_active
        FROM staff_members sm
        JOIN users u ON u.id = sm.user_id
        WHERE sm.clinic_id = $1
        ORDER BY sm.created_at DESC
        LIMIT $2 OFFSET $3
        "#,
    )
    .bind(clinic_id)
    .bind(pp)
    .bind(offset)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let data = rows.into_iter().map(row_to_staff).collect();
    Ok((data, HybridPageMeta::offset(p, pp, total)))
}

/// Atomically provisions `users` + `staff_members` with synchronized `role == staff_role`
/// (required by `trg_01_staff_members_role_sync`).
pub async fn provision_staff_member(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    req: &CreateStaffMemberRequest,
    initial_password_hash: &str,
) -> Result<StaffMemberView, DomainError> {
    let user_id = sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO users (
            email, phone, password_hash, role, full_name, full_name_ar, account_status
        )
        VALUES (
            $1::citext, $2, $3, $4::user_role, $5, $6, 'Active'::account_status
        )
        RETURNING id
        "#,
    )
    .bind(req.email.trim().to_ascii_lowercase())
    .bind(req.phone.as_deref())
    .bind(initial_password_hash)
    .bind(&req.staff_role)
    .bind(req.full_name.trim())
    .bind(req.full_name_ar.as_deref())
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let row = sqlx::query(
        r#"
        INSERT INTO staff_members (
            user_id, clinic_id, branch_id, staff_role, employee_code,
            job_title, nursing_license_number
        )
        VALUES ($1, $2, $3, $4::staff_role, $5, $6, $7)
        RETURNING id, user_id, clinic_id, branch_id, staff_role::TEXT AS staff_role,
                  employee_code, job_title, permissions_override, is_active
        "#,
    )
    .bind(user_id)
    .bind(clinic_id)
    .bind(req.branch_id)
    .bind(&req.staff_role)
    .bind(req.employee_code.trim())
    .bind(req.job_title.as_deref())
    .bind(req.nursing_license_number.as_deref())
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(StaffMemberView {
        id: row.get("id"),
        user_id: row.get("user_id"),
        clinic_id: row.get("clinic_id"),
        branch_id: row.get("branch_id"),
        staff_role: row.get("staff_role"),
        employee_code: row.get("employee_code"),
        job_title: row.get("job_title"),
        full_name: req.full_name.trim().to_string(),
        email: Some(req.email.trim().to_ascii_lowercase()),
        permissions_override: row.get("permissions_override"),
        is_active: row.get("is_active"),
    })
}

pub async fn update_staff_member(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    staff_id: Uuid,
    req: &UpdateStaffMemberRequest,
) -> Result<StaffMemberView, DomainError> {
    // Sync users.role first if staff_role is changing so trg_01_staff_members_role_sync succeeds
    if let Some(new_role) = req.staff_role.as_deref() {
        sqlx::query(
            r#"
            UPDATE users u
            SET role = $3::user_role
            FROM staff_members sm
            WHERE sm.id = $1 AND sm.clinic_id = $2 AND u.id = sm.user_id
            "#,
        )
        .bind(staff_id)
        .bind(clinic_id)
        .bind(new_role)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    }

    let row = sqlx::query(
        r#"
        UPDATE staff_members sm
        SET branch_id = COALESCE($3, sm.branch_id),
            staff_role = COALESCE($4::staff_role, sm.staff_role),
            job_title = COALESCE($5, sm.job_title),
            permissions_override = COALESCE($6, sm.permissions_override),
            is_active = COALESCE($7, sm.is_active)
        FROM users u
        WHERE sm.id = $1 AND sm.clinic_id = $2 AND u.id = sm.user_id
        RETURNING sm.id, sm.user_id, sm.clinic_id, sm.branch_id,
                  sm.staff_role::TEXT AS staff_role, sm.employee_code, sm.job_title,
                  u.full_name, u.email::TEXT AS email, sm.permissions_override, sm.is_active
        "#,
    )
    .bind(staff_id)
    .bind(clinic_id)
    .bind(req.branch_id)
    .bind(req.staff_role.as_deref())
    .bind(req.job_title.as_deref())
    .bind(req.permissions_override.as_ref())
    .bind(req.is_active)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Staff member not found".to_string()))?;

    Ok(row_to_staff(row))
}

fn row_to_staff(r: sqlx::postgres::PgRow) -> StaffMemberView {
    StaffMemberView {
        id: r.get("id"),
        user_id: r.get("user_id"),
        clinic_id: r.get("clinic_id"),
        branch_id: r.get("branch_id"),
        staff_role: r.get("staff_role"),
        employee_code: r.get("employee_code"),
        job_title: r.get("job_title"),
        full_name: r.get("full_name"),
        email: r.get("email"),
        permissions_override: r.get("permissions_override"),
        is_active: r.get("is_active"),
    }
}
