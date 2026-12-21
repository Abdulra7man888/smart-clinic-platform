//! Doctor Discovery, Published Reviews, and Slot Engine Read-Projection Repository (`SCR-011`, `SCR-012`).
//! Uses keyset cursor pagination (`O(log N + k)`), single-pass `LEFT JOIN LATERAL` fee lookup,
//! and batched `ANY($1::uuid[])` relation hydration (zero N+1 queries).

use crate::db::map_sqlx_error;
use crate::repos::org_repo::{row_to_branch, row_to_department};
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use clinic_domain::identity_tenancy::{
    doctor_staff_models::DoctorDetailView,
    org_models::{BranchView, DepartmentView},
};
use clinic_domain::scheduling::{
    fsm::VisitType,
    models::{DoctorDiscoveryCardView, DoctorDiscoveryFilter, ReviewView},
    slot_engine::{BusyInterval, OverrideRule, TemplateRule},
};
use clinic_domain::shared::{
    error::DomainError,
    pagination::{clamp_cursor_limit, CursorPageMeta},
};
use sqlx::{Postgres, Row, Transaction};
use std::collections::HashMap;
use std::str::FromStr;
use uuid::Uuid;

pub async fn list_active_branches(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Option<Uuid>,
    city: Option<&str>,
) -> Result<Vec<BranchView>, DomainError> {
    let city_pattern = city
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{s}%"));

    let rows = sqlx::query(
        r#"
        SELECT b.id, b.clinic_id, b.name, b.name_ar, b.code,
               b.branch_type::TEXT AS branch_type, b.address_line1, b.city,
               b.country_code::TEXT AS country_code, b.timezone, b.phone,
               b.operating_hours, b.is_active
        FROM branches b
        JOIN clinics c ON c.id = b.clinic_id
        WHERE b.is_active = TRUE
          AND c.status = 'Active'::clinic_status
          AND ($1::uuid IS NULL OR b.clinic_id = $1)
          AND ($2::text IS NULL OR COALESCE(b.city, '') ILIKE $2)
        ORDER BY b.name ASC
        "#,
    )
    .bind(clinic_id)
    .bind(city_pattern)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(rows.into_iter().map(row_to_branch).collect())
}

pub async fn list_active_departments(
    tx: &mut Transaction<'_, Postgres>,
    branch_id: Option<Uuid>,
) -> Result<Vec<DepartmentView>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT dep.id, dep.clinic_id, dep.branch_id, dep.name, dep.name_ar, dep.specialty_code,
               dep.description, dep.description_ar, dep.icon_name, dep.is_active
        FROM departments dep
        JOIN branches b ON b.id = dep.branch_id
        JOIN clinics c ON c.id = dep.clinic_id
        WHERE dep.is_active = TRUE
          AND b.is_active = TRUE
          AND c.status = 'Active'::clinic_status
          AND ($1::uuid IS NULL OR dep.branch_id = $1)
        ORDER BY dep.name ASC
        "#,
    )
    .bind(branch_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(rows.into_iter().map(row_to_department).collect())
}

/// Searches verified, unexpired doctors using `LEFT JOIN LATERAL` fee projection (evaluated once per row)
/// and 2 batched `ANY($1::uuid[])` relation queries (`O(k)`, zero N+1).
pub async fn search_discovery_doctors(
    tx: &mut Transaction<'_, Postgres>,
    filter: &DoctorDiscoveryFilter,
) -> Result<(Vec<DoctorDiscoveryCardView>, CursorPageMeta), DomainError> {
    let limit = clamp_cursor_limit(filter.limit);
    let q_pattern = filter
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{s}%"));
    let lang = filter
        .language
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let visit_type_str = filter.visit_type.map(|v| v.as_pg_str().to_string());

    let mut rows = sqlx::query(
        r#"
        SELECT d.id, u.full_name, u.full_name_ar, u.avatar_url,
               d.license_number, d.verification_status::TEXT AS verification_status,
               d.years_of_experience, d.languages,
               d.average_rating::FLOAT8 AS average_rating, d.review_count,
               fee.starting_fee
        FROM doctors d
        JOIN users u ON u.id = d.user_id
        LEFT JOIN LATERAL (
            SELECT MIN(sp.unit_price)::FLOAT8 AS starting_fee
            FROM service_pricings sp
            WHERE sp.doctor_id = d.id AND sp.is_active = TRUE AND sp.deleted_at IS NULL
        ) fee ON TRUE
        WHERE d.verification_status = 'Approved'::doctor_verification_status
          AND d.license_expires_at >= CURRENT_DATE
          AND d.is_accepting_patients = TRUE
          AND u.account_status = 'Active'::account_status
          AND ($1::text IS NULL OR u.full_name ILIKE $1 OR COALESCE(u.full_name_ar, '') ILIKE $1 OR COALESCE(d.bio, '') ILIKE $1)
          AND ($2::uuid IS NULL OR EXISTS (
                SELECT 1 FROM department_doctors dd
                WHERE dd.doctor_id = d.id AND dd.department_id = $2
          ))
          AND ($3::uuid IS NULL OR EXISTS (
                SELECT 1 FROM clinic_doctors cd
                WHERE cd.doctor_id = d.id AND cd.branch_id = $3 AND cd.is_active = TRUE
          ))
          AND ($4::text IS NULL OR $4 = ANY(d.languages))
          AND ($5::text IS NULL OR EXISTS (
                SELECT 1 FROM schedule_templates st
                WHERE st.doctor_id = d.id AND st.is_active = TRUE AND st.deleted_at IS NULL
                  AND $5::visit_type = ANY(st.allowed_visit_types)
          ))
          AND ($6::float8 IS NULL OR COALESCE(fee.starting_fee, 0.0) <= $6)
          AND ($7::uuid IS NULL OR d.id < $7)
        ORDER BY d.id DESC
        LIMIT $8
        "#,
    )
    .bind(q_pattern)
    .bind(filter.department_id)
    .bind(filter.branch_id)
    .bind(lang)
    .bind(visit_type_str)
    .bind(filter.max_fee)
    .bind(filter.cursor)
    .bind(limit + 1)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let has_more = (rows.len() as i64) > limit;
    if has_more {
        rows.truncate(limit as usize);
    }

    let doctor_ids: Vec<Uuid> = rows.iter().map(|r| r.get("id")).collect();
    if doctor_ids.is_empty() {
        return Ok((
            Vec::new(),
            CursorPageMeta {
                limit,
                has_more: false,
                next_cursor: None,
            },
        ));
    }

    let (mut branches_by_doc, mut depts_by_doc) =
        hydrate_doctor_relations_batch(tx, &doctor_ids).await?;

    let mut cards = Vec::with_capacity(rows.len());
    for row in rows {
        let id: Uuid = row.get("id");
        cards.push(DoctorDiscoveryCardView {
            id,
            full_name: row.get("full_name"),
            full_name_ar: row.get("full_name_ar"),
            avatar_url: row.get("avatar_url"),
            license_number: row.get("license_number"),
            verification_status: row.get("verification_status"),
            years_of_experience: row.get("years_of_experience"),
            languages: row.get("languages"),
            average_rating: row.get("average_rating"),
            review_count: row.get("review_count"),
            starting_fee: row.get("starting_fee"),
            currency: "SAR".to_string(),
            departments: depts_by_doc.remove(&id).unwrap_or_default(),
            branches: branches_by_doc.remove(&id).unwrap_or_default(),
        });
    }

    let next_cursor = if has_more {
        cards.last().map(|c| c.id.to_string())
    } else {
        None
    };

    Ok((
        cards,
        CursorPageMeta {
            limit,
            has_more,
            next_cursor,
        },
    ))
}

pub async fn get_public_doctor_profile(
    tx: &mut Transaction<'_, Postgres>,
    doctor_id: Uuid,
) -> Result<Option<DoctorDetailView>, DomainError> {
    let Some(row) = sqlx::query(
        r#"
        SELECT d.id, u.full_name, u.full_name_ar, u.avatar_url,
               d.license_number, d.verification_status::TEXT AS verification_status,
               d.years_of_experience, d.languages,
               d.average_rating::FLOAT8 AS average_rating, d.review_count,
               d.primary_clinic_id, d.license_issuing_authority, d.license_expires_at,
               d.verification_rejection_reason, d.bio, d.bio_ar,
               d.compensation_model::TEXT AS compensation_model,
               d.commission_rate_percent::FLOAT8 AS commission_rate_percent,
               d.is_accepting_patients, d.is_available_now,
               (
                   SELECT MIN(sp.unit_price)::FLOAT8
                   FROM service_pricings sp
                   WHERE sp.doctor_id = d.id AND sp.is_active = TRUE AND sp.deleted_at IS NULL
               ) AS starting_fee
        FROM doctors d
        JOIN users u ON u.id = d.user_id
        WHERE d.id = $1
          AND d.verification_status = 'Approved'::doctor_verification_status
          AND d.license_expires_at >= CURRENT_DATE
          AND u.account_status = 'Active'::account_status
        "#,
    )
    .bind(doctor_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    else {
        return Ok(None);
    };

    let (mut branches_map, mut depts_map) =
        hydrate_doctor_relations_batch(tx, &[doctor_id]).await?;

    Ok(Some(DoctorDetailView {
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
        starting_fee: row.get("starting_fee"),
        currency: "SAR".to_string(),
        departments: depts_map.remove(&doctor_id).unwrap_or_default(),
        branches: branches_map.remove(&doctor_id).unwrap_or_default(),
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
    }))
}

pub async fn list_published_doctor_reviews(
    tx: &mut Transaction<'_, Postgres>,
    doctor_id: Uuid,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<ReviewView>, CursorPageMeta), DomainError> {
    let limit = clamp_cursor_limit(limit);
    let mut rows = sqlx::query(
        r#"
        SELECT r.id, r.encounter_id, r.doctor_id, r.rating, r.comment,
               r.is_anonymous, r.is_published, r.created_at,
               CASE
                   WHEN r.is_anonymous THEN NULL
                   ELSE p.first_name || ' ' || LEFT(p.last_name, 1) || '.'
               END AS patient_display_name
        FROM reviews r
        JOIN patients p ON p.id = r.patient_id
        WHERE r.doctor_id = $1
          AND r.is_published = TRUE
          AND ($2::uuid IS NULL OR r.id < $2)
        ORDER BY r.id DESC
        LIMIT $3
        "#,
    )
    .bind(doctor_id)
    .bind(cursor)
    .bind(limit + 1)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let mut items: Vec<ReviewView> = rows
        .drain(..)
        .map(|r| ReviewView {
            id: r.get("id"),
            encounter_id: r.get("encounter_id"),
            doctor_id: r.get("doctor_id"),
            rating: r.get("rating"),
            comment: r.get("comment"),
            is_anonymous: r.get("is_anonymous"),
            is_published: r.get("is_published"),
            patient_display_name: r.get("patient_display_name"),
            created_at: r.get("created_at"),
        })
        .collect();
    let meta = CursorPageMeta::from_items(&mut items, limit, |r| r.id);
    Ok((items, meta))
}

pub async fn get_active_branch_timezone(
    tx: &mut Transaction<'_, Postgres>,
    branch_id: Uuid,
) -> Result<Option<(Uuid, String)>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT b.clinic_id, b.timezone
        FROM branches b
        JOIN clinics c ON c.id = b.clinic_id
        WHERE b.id = $1 AND b.is_active = TRUE AND c.status = 'Active'::clinic_status
        "#,
    )
    .bind(branch_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(row.map(|r| (r.get("clinic_id"), r.get("timezone"))))
}

pub async fn is_doctor_bookable(
    tx: &mut Transaction<'_, Postgres>,
    doctor_id: Uuid,
) -> Result<bool, DomainError> {
    sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM doctors d
            JOIN users u ON u.id = d.user_id
            WHERE d.id = $1
              AND d.verification_status = 'Approved'::doctor_verification_status
              AND d.license_expires_at >= CURRENT_DATE
              AND d.is_accepting_patients = TRUE
              AND u.account_status = 'Active'::account_status
        )
        "#,
    )
    .bind(doctor_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

pub async fn load_doctor_templates_and_overrides(
    tx: &mut Transaction<'_, Postgres>,
    doctor_id: Uuid,
    branch_id: Uuid,
    date_from: NaiveDate,
    date_to: NaiveDate,
) -> Result<(Vec<TemplateRule>, Vec<OverrideRule>), DomainError> {
    let tmpl_rows = sqlx::query(
        r#"
        SELECT branch_id, day_of_week, start_time_local, end_time_local,
               slot_duration_minutes, buffer_minutes,
               allowed_visit_types::TEXT[] AS allowed_visit_types,
               is_active, effective_from, effective_until
        FROM schedule_templates
        WHERE doctor_id = $1 AND branch_id = $2
          AND is_active = TRUE AND deleted_at IS NULL
          AND effective_from <= $4
          AND (effective_until IS NULL OR effective_until >= $3)
        ORDER BY day_of_week ASC, start_time_local ASC
        "#,
    )
    .bind(doctor_id)
    .bind(branch_id)
    .bind(date_from)
    .bind(date_to)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let templates = tmpl_rows
        .into_iter()
        .map(|r| {
            let raw_vts: Vec<String> = r.get("allowed_visit_types");
            TemplateRule {
                branch_id: r.get("branch_id"),
                day_of_week: r.get("day_of_week"),
                start_time_local: r.get::<NaiveTime, _>("start_time_local"),
                end_time_local: r.get::<NaiveTime, _>("end_time_local"),
                slot_duration_minutes: r.get("slot_duration_minutes"),
                buffer_minutes: r.get("buffer_minutes"),
                allowed_visit_types: raw_vts
                    .iter()
                    .filter_map(|s| VisitType::from_str(s).ok())
                    .collect(),
                is_active: r.get("is_active"),
                effective_from: r.get("effective_from"),
                effective_until: r.get("effective_until"),
            }
        })
        .collect();

    let ov_rows = sqlx::query(
        r#"
        SELECT branch_id, override_date, start_time_local, end_time_local, is_available
        FROM schedule_overrides
        WHERE doctor_id = $1
          AND (branch_id IS NULL OR branch_id = $2)
          AND override_date BETWEEN $3 AND $4
        ORDER BY override_date ASC, start_time_local ASC NULLS FIRST
        "#,
    )
    .bind(doctor_id)
    .bind(branch_id)
    .bind(date_from)
    .bind(date_to)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let overrides = ov_rows
        .into_iter()
        .map(|r| OverrideRule {
            branch_id: r.get("branch_id"),
            override_date: r.get("override_date"),
            start_time_local: r.get("start_time_local"),
            end_time_local: r.get("end_time_local"),
            is_available: r.get("is_available"),
        })
        .collect();

    Ok((templates, overrides))
}

/// Strictly non-PHI active booking intervals (`scheduled_start_at`, `buffer_end_at`).
pub async fn load_doctor_busy_intervals(
    tx: &mut Transaction<'_, Postgres>,
    doctor_id: Uuid,
    range_start: DateTime<Utc>,
    range_end: DateTime<Utc>,
) -> Result<Vec<BusyInterval>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT scheduled_start_at, buffer_end_at
        FROM appointments
        WHERE doctor_id = $1
          AND status IN (
              'PendingPayment'::appointment_status,
              'Scheduled'::appointment_status,
              'CheckedIn'::appointment_status,
              'InProgress'::appointment_status
          )
          AND occupied_range && tstzrange($2, $3, '[)')
        ORDER BY scheduled_start_at ASC
        "#,
    )
    .bind(doctor_id)
    .bind(range_start)
    .bind(range_end)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(rows
        .into_iter()
        .map(|r| BusyInterval {
            start_at: r.get("scheduled_start_at"),
            end_at: r.get("buffer_end_at"),
        })
        .collect())
}

async fn hydrate_doctor_relations_batch(
    tx: &mut Transaction<'_, Postgres>,
    doctor_ids: &[Uuid],
) -> Result<
    (
        HashMap<Uuid, Vec<BranchView>>,
        HashMap<Uuid, Vec<DepartmentView>>,
    ),
    DomainError,
> {
    let branch_rows = sqlx::query(
        r#"
        SELECT cd.doctor_id, b.id, b.clinic_id, b.name, b.name_ar, b.code,
               b.branch_type::TEXT AS branch_type, b.address_line1, b.city,
               b.country_code::TEXT AS country_code, b.timezone, b.phone,
               b.operating_hours, b.is_active
        FROM clinic_doctors cd
        JOIN branches b ON b.id = cd.branch_id
        WHERE cd.doctor_id = ANY($1::uuid[]) AND cd.is_active = TRUE AND b.is_active = TRUE
        ORDER BY cd.is_primary_branch DESC, b.name ASC
        "#,
    )
    .bind(doctor_ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let mut branches_by_doc: HashMap<Uuid, Vec<BranchView>> = HashMap::new();
    for r in branch_rows {
        let doc_id: Uuid = r.get("doctor_id");
        branches_by_doc
            .entry(doc_id)
            .or_default()
            .push(row_to_branch(r));
    }

    let dept_rows = sqlx::query(
        r#"
        SELECT dd.doctor_id, dep.id, dep.clinic_id, dep.branch_id, dep.name, dep.name_ar,
               dep.specialty_code, dep.description, dep.description_ar, dep.icon_name, dep.is_active
        FROM department_doctors dd
        JOIN departments dep ON dep.id = dd.department_id
        WHERE dd.doctor_id = ANY($1::uuid[]) AND dep.is_active = TRUE
        ORDER BY dd.is_primary_specialty DESC, dep.name ASC
        "#,
    )
    .bind(doctor_ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let mut depts_by_doc: HashMap<Uuid, Vec<DepartmentView>> = HashMap::new();
    for r in dept_rows {
        let doc_id: Uuid = r.get("doctor_id");
        depts_by_doc
            .entry(doc_id)
            .or_default()
            .push(row_to_department(r));
    }

    Ok((branches_by_doc, depts_by_doc))
}
