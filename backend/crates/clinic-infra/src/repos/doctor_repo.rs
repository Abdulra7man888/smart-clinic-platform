use crate::db::map_sqlx_error;
use crate::repos::org_repo::{row_to_branch, row_to_department};
use chrono::Utc;
use clinic_domain::identity_tenancy::doctor_staff_models::{
    AssignClinicDoctorRequest, ClinicDoctorAssignmentView, DoctorDashboardView, DoctorDetailView,
    SubmitDoctorCredentialsRequest, UpdateDoctorProfileRequest,
};
use clinic_domain::shared::{error::DomainError, pagination::HybridPageMeta};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

const DOCTOR_SELECT: &str = r#"
    d.id, u.full_name, u.full_name_ar, u.avatar_url,
    d.license_number, d.verification_status::TEXT AS verification_status,
    d.years_of_experience, d.languages,
    d.average_rating::FLOAT8 AS average_rating, d.review_count,
    d.primary_clinic_id, d.license_issuing_authority, d.license_expires_at,
    d.verification_rejection_reason, d.bio, d.bio_ar,
    d.compensation_model::TEXT AS compensation_model,
    d.commission_rate_percent::FLOAT8 AS commission_rate_percent,
    d.is_accepting_patients, d.is_available_now
"#;

pub async fn get_doctor_detail_by_id(
    tx: &mut Transaction<'_, Postgres>,
    doctor_id: Uuid,
) -> Result<Option<DoctorDetailView>, DomainError> {
    let sql = format!(
        "SELECT {DOCTOR_SELECT} FROM doctors d JOIN users u ON u.id = d.user_id WHERE d.id = $1"
    );
    let Some(row) = sqlx::query(&sql)
        .bind(doctor_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    else {
        return Ok(None);
    };
    Ok(Some(hydrate_doctor_detail(tx, row).await?))
}

async fn hydrate_doctor_detail(
    tx: &mut Transaction<'_, Postgres>,
    row: sqlx::postgres::PgRow,
) -> Result<DoctorDetailView, DomainError> {
    let doctor_id: Uuid = row.get("id");
    let branch_rows = sqlx::query(
        r#"
        SELECT b.id, b.clinic_id, b.name, b.name_ar, b.code, b.branch_type::TEXT AS branch_type,
               b.address_line1, b.city, b.country_code::TEXT AS country_code, b.timezone,
               b.phone, b.operating_hours, b.is_active
        FROM clinic_doctors cd
        JOIN branches b ON b.id = cd.branch_id
        WHERE cd.doctor_id = $1 AND cd.is_active = TRUE
        "#,
    )
    .bind(doctor_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let dept_rows = sqlx::query(
        r#"
        SELECT dep.id, dep.clinic_id, dep.branch_id, dep.name, dep.name_ar, dep.specialty_code,
               dep.description, dep.description_ar, dep.icon_name, dep.is_active
        FROM department_doctors dd
        JOIN departments dep ON dep.id = dd.department_id
        WHERE dd.doctor_id = $1
        "#,
    )
    .bind(doctor_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let starting_fee = sqlx::query_scalar::<_, Option<f64>>(
        "SELECT MIN(unit_price)::FLOAT8 FROM service_pricings WHERE doctor_id = $1 AND is_active = TRUE AND deleted_at IS NULL",
    )
    .bind(doctor_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(DoctorDetailView {
        id: doctor_id,
        full_name: row.get("full_name"),
        full_name_ar: row.get("full_name_ar"),
        avatar_url: row.get("avatar_url"),
        license_number: row.get("license_number"),
        verification_status: row.get("verification_status"),
        years_of_experience: row.get("years_of_experience"),
        languages: row.get("languages"),
        average_rating: row.get("average_rating"),
        review_count: row.get("review_count"),
        starting_fee,
        currency: "SAR".to_string(),
        departments: dept_rows.into_iter().map(row_to_department).collect(),
        branches: branch_rows.into_iter().map(row_to_branch).collect(),
        primary_clinic_id: row.get("primary_clinic_id"),
        license_issuing_authority: row.get("license_issuing_authority"),
        license_expires_at: row.get("license_expires_at"),
        verification_rejection_reason: row.get("verification_rejection_reason"),
        bio: row.get("bio"),
        bio_ar: row.get("bio_ar"),
        compensation_model: row.get("compensation_model"),
        commission_rate_percent: row.get("commission_rate_percent"),
        is_accepting_patients: row.get("is_accepting_patients"),
        is_available_now: row.get("is_available_now"),
    })
}

pub async fn update_doctor_self(
    tx: &mut Transaction<'_, Postgres>,
    doctor_id: Uuid,
    req: &UpdateDoctorProfileRequest,
) -> Result<DoctorDetailView, DomainError> {
    sqlx::query(
        r#"
        UPDATE doctors
        SET bio = COALESCE($2, bio),
            bio_ar = COALESCE($3, bio_ar),
            languages = COALESCE($4, languages),
            digital_signature_storage_key = COALESCE($5, digital_signature_storage_key),
            is_accepting_patients = COALESCE($6, is_accepting_patients),
            is_available_now = COALESCE($7, is_available_now)
        WHERE id = $1
        "#,
    )
    .bind(doctor_id)
    .bind(req.bio.as_deref())
    .bind(req.bio_ar.as_deref())
    .bind(req.languages.as_deref())
    .bind(req.digital_signature_storage_key.as_deref())
    .bind(req.is_accepting_patients)
    .bind(req.is_available_now)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    get_doctor_detail_by_id(tx, doctor_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Doctor profile not found".to_string()))
}

pub async fn submit_doctor_credentials(
    tx: &mut Transaction<'_, Postgres>,
    doctor_id: Uuid,
    req: &SubmitDoctorCredentialsRequest,
) -> Result<DoctorDetailView, DomainError> {
    sqlx::query(
        r#"
        UPDATE doctors
        SET license_number = $2,
            license_issuing_authority = $3,
            license_expires_at = $4,
            license_document_storage_key = $5,
            specialty_certificates = $6,
            verification_status = 'Pending'::doctor_verification_status,
            verification_rejection_reason = NULL
        WHERE id = $1
        "#,
    )
    .bind(doctor_id)
    .bind(req.license_number.trim())
    .bind(req.license_issuing_authority.trim())
    .bind(req.license_expires_at)
    .bind(req.license_document_storage_key.trim())
    .bind(serde_json::Value::Array(req.specialty_certificates.clone()))
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    get_doctor_detail_by_id(tx, doctor_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Doctor profile not found".to_string()))
}

pub async fn list_verification_queue(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    status_filter: Option<&str>,
    page: i64,
    per_page: i64,
) -> Result<(Vec<DoctorDetailView>, HybridPageMeta), DomainError> {
    let p = page.max(1);
    let pp = per_page.clamp(1, 100);
    let offset = (p - 1) * pp;

    let total = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COUNT(DISTINCT d.id)
        FROM doctors d
        LEFT JOIN clinic_doctors cd ON cd.doctor_id = d.id AND cd.is_active = TRUE
        WHERE (d.primary_clinic_id = $1 OR cd.clinic_id = $1)
          AND ($2::text IS NULL OR d.verification_status::TEXT = $2)
        "#,
    )
    .bind(clinic_id)
    .bind(status_filter)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let sql = format!(
        r#"
        SELECT DISTINCT {DOCTOR_SELECT}, d.created_at
        FROM doctors d
        JOIN users u ON u.id = d.user_id
        LEFT JOIN clinic_doctors cd ON cd.doctor_id = d.id AND cd.is_active = TRUE
        WHERE (d.primary_clinic_id = $1 OR cd.clinic_id = $1)
          AND ($2::text IS NULL OR d.verification_status::TEXT = $2)
        ORDER BY d.created_at DESC
        LIMIT $3 OFFSET $4
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(status_filter)
        .bind(pp)
        .bind(offset)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut data = Vec::with_capacity(rows.len());
    for row in rows {
        data.push(hydrate_doctor_detail(tx, row).await?);
    }
    Ok((data, HybridPageMeta::offset(p, pp, total)))
}

pub async fn doctor_belongs_to_clinic(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    doctor_id: Uuid,
) -> Result<bool, DomainError> {
    sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS(
            SELECT 1 FROM doctors d
            LEFT JOIN clinic_doctors cd ON cd.doctor_id = d.id AND cd.is_active = TRUE
            WHERE d.id = $2 AND (d.primary_clinic_id = $1 OR cd.clinic_id = $1)
        )
        "#,
    )
    .bind(clinic_id)
    .bind(doctor_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

pub async fn approve_doctor(
    tx: &mut Transaction<'_, Postgres>,
    doctor_id: Uuid,
    verified_by_user_id: Uuid,
) -> Result<DoctorDetailView, DomainError> {
    sqlx::query(
        r#"
        UPDATE doctors
        SET verification_status = 'Approved'::doctor_verification_status,
            verification_rejection_reason = NULL,
            verified_by_user_id = $2,
            verified_at = now()
        WHERE id = $1
        "#,
    )
    .bind(doctor_id)
    .bind(verified_by_user_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    get_doctor_detail_by_id(tx, doctor_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Doctor not found".to_string()))
}

pub async fn reject_doctor(
    tx: &mut Transaction<'_, Postgres>,
    doctor_id: Uuid,
    verified_by_user_id: Uuid,
    reason: &str,
) -> Result<DoctorDetailView, DomainError> {
    sqlx::query(
        r#"
        UPDATE doctors
        SET verification_status = 'Rejected'::doctor_verification_status,
            verification_rejection_reason = $3,
            verified_by_user_id = $2,
            verified_at = now()
        WHERE id = $1
        "#,
    )
    .bind(doctor_id)
    .bind(verified_by_user_id)
    .bind(reason.trim())
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    get_doctor_detail_by_id(tx, doctor_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Doctor not found".to_string()))
}

pub async fn list_clinic_doctors(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
) -> Result<Vec<ClinicDoctorAssignmentView>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT cd.id, cd.clinic_id, cd.branch_id, cd.doctor_id, cd.is_primary_branch,
               cd.is_active, cd.assigned_at,
               COALESCE(
                   ARRAY(
                       SELECT dd.department_id
                       FROM department_doctors dd
                       JOIN departments dep ON dep.id = dd.department_id
                       WHERE dd.doctor_id = cd.doctor_id AND dep.clinic_id = cd.clinic_id
                   ),
                   ARRAY[]::uuid[]
               ) AS department_ids
        FROM clinic_doctors cd
        WHERE cd.clinic_id = $1 AND cd.is_active = TRUE
        ORDER BY cd.assigned_at DESC
        "#,
    )
    .bind(clinic_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(rows
        .into_iter()
        .map(|r| ClinicDoctorAssignmentView {
            id: r.get("id"),
            clinic_id: r.get("clinic_id"),
            branch_id: r.get("branch_id"),
            doctor_id: r.get("doctor_id"),
            department_ids: r.get("department_ids"),
            is_primary_branch: r.get("is_primary_branch"),
            is_active: r.get("is_active"),
            assigned_at: r.get("assigned_at"),
        })
        .collect())
}

pub async fn assign_clinic_doctor(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    req: &AssignClinicDoctorRequest,
) -> Result<ClinicDoctorAssignmentView, DomainError> {
    let row = sqlx::query(
        r#"
        INSERT INTO clinic_doctors (clinic_id, branch_id, doctor_id, is_primary_branch, is_active)
        VALUES ($1, $2, $3, $4, TRUE)
        ON CONFLICT (clinic_id, branch_id, doctor_id)
        DO UPDATE SET is_active = TRUE, is_primary_branch = EXCLUDED.is_primary_branch
        RETURNING id, clinic_id, branch_id, doctor_id, is_primary_branch, is_active, assigned_at
        "#,
    )
    .bind(clinic_id)
    .bind(req.branch_id)
    .bind(req.doctor_id)
    .bind(req.is_primary_branch)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    for (idx, dept_id) in req.department_ids.iter().enumerate() {
        sqlx::query(
            r#"
            INSERT INTO department_doctors (department_id, doctor_id, is_primary_specialty)
            SELECT dep.id, $2, $3
            FROM departments dep
            WHERE dep.id = $1 AND dep.clinic_id = $4
            ON CONFLICT (department_id, doctor_id) DO NOTHING
            "#,
        )
        .bind(dept_id)
        .bind(req.doctor_id)
        .bind(idx == 0)
        .bind(clinic_id)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    }

    Ok(ClinicDoctorAssignmentView {
        id: row.get("id"),
        clinic_id: row.get("clinic_id"),
        branch_id: row.get("branch_id"),
        doctor_id: row.get("doctor_id"),
        department_ids: req.department_ids.clone(),
        is_primary_branch: row.get("is_primary_branch"),
        is_active: row.get("is_active"),
        assigned_at: row.get("assigned_at"),
    })
}

pub async fn unassign_clinic_doctor(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    assignment_id: Uuid,
) -> Result<bool, DomainError> {
    let done = sqlx::query(
        "UPDATE clinic_doctors SET is_active = FALSE WHERE id = $1 AND clinic_id = $2 AND is_active = TRUE",
    )
    .bind(assignment_id)
    .bind(clinic_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(done.rows_affected() == 1)
}

/// Lean CQRS dashboard projection for Doctor Console (`SCR-028`).
pub async fn get_doctor_dashboard(
    tx: &mut Transaction<'_, Postgres>,
    doctor_id: Uuid,
    clinic_id: Option<Uuid>,
) -> Result<DoctorDashboardView, DomainError> {
    let doc = sqlx::query(
        "SELECT license_expires_at, verification_status::TEXT AS verification_status FROM doctors WHERE id = $1",
    )
    .bind(doctor_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Doctor profile not found".to_string()))?;

    let today_appointments_count = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COUNT(*) FROM appointments
        WHERE doctor_id = $1
          AND ($2::uuid IS NULL OR clinic_id = $2)
          AND status IN ('Scheduled', 'CheckedIn', 'InProgress')
          AND scheduled_start_at >= date_trunc('day', now())
          AND scheduled_start_at < date_trunc('day', now()) + INTERVAL '1 day'
        "#,
    )
    .bind(doctor_id)
    .bind(clinic_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let waiting_room_count = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COUNT(*) FROM waiting_room_entries
        WHERE doctor_id = $1
          AND ($2::uuid IS NULL OR clinic_id = $2)
          AND status IN ('Waiting', 'TriageInProgress', 'DeviceIssue', 'ReadyForDoctor')
        "#,
    )
    .bind(doctor_id)
    .bind(clinic_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let urgent_abnormal_labs_count = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COUNT(DISTINCT lo.id)
        FROM lab_orders lo
        JOIN lab_results lr ON lr.lab_order_id = lo.id
        WHERE lo.doctor_id = $1
          AND ($2::uuid IS NULL OR lo.clinic_id = $2)
          AND lo.status = 'ResultReceived'
          AND lr.is_abnormal = TRUE
        "#,
    )
    .bind(doctor_id)
    .bind(clinic_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let async_evisits_pending_count = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COUNT(*) FROM async_consultations
        WHERE doctor_id = $1
          AND ($2::uuid IS NULL OR clinic_id = $2)
          AND status IN ('Submitted', 'UnderReview')
        "#,
    )
    .bind(doctor_id)
    .bind(clinic_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let license_expires_at: chrono::NaiveDate = doc.get("license_expires_at");
    let days_until_expiry = (license_expires_at - Utc::now().date_naive()).num_days();

    Ok(DoctorDashboardView {
        today_appointments_count,
        waiting_room_count,
        urgent_abnormal_labs_count,
        async_evisits_pending_count,
        license_expires_at,
        license_expiry_warning: days_until_expiry <= 30,
        verification_status: doc.get("verification_status"),
    })
}
