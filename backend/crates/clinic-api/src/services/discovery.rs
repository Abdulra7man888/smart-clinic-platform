//! Public & Authenticated Doctor Discovery and Cached Slot Availability Service (`SCR-011`, `SCR-012`).

use crate::state::AppState;
use chrono::{DateTime, Duration, NaiveDate, TimeZone, Utc};
use clinic_domain::identity_tenancy::{
    doctor_staff_models::DoctorDetailView,
    org_models::{BranchView, DepartmentView},
};
use clinic_domain::scheduling::{
    fsm::VisitType,
    models::{
        AvailableSlotView, AvailableSlotsResponse, DoctorDiscoveryCardView, DoctorDiscoveryFilter,
        ReviewView,
    },
    slot_engine::{compute_available_slots, SlotComputeInput},
};
use clinic_domain::shared::{error::DomainError, pagination::CursorPageMeta};
use clinic_infra::repos::{discovery_repo, slot_cache};
use serde_json::Value;
use uuid::Uuid;

pub async fn list_branches(
    state: &AppState,
    clinic_id: Option<Uuid>,
    city: Option<&str>,
) -> Result<Vec<BranchView>, DomainError> {
    let mut tx = state.db.begin_public_tx().await?;
    let items = discovery_repo::list_active_branches(&mut tx, clinic_id, city).await?;
    let _ = tx.rollback().await;
    Ok(items)
}

pub async fn list_departments(
    state: &AppState,
    branch_id: Option<Uuid>,
) -> Result<Vec<DepartmentView>, DomainError> {
    let mut tx = state.db.begin_public_tx().await?;
    let items = discovery_repo::list_active_departments(&mut tx, branch_id).await?;
    let _ = tx.rollback().await;
    Ok(items)
}

pub async fn search_doctors(
    state: &AppState,
    filter: &DoctorDiscoveryFilter,
) -> Result<(Vec<DoctorDiscoveryCardView>, CursorPageMeta), DomainError> {
    let mut tx = state.db.begin_public_tx().await?;
    let res = discovery_repo::search_discovery_doctors(&mut tx, filter).await?;
    let _ = tx.rollback().await;
    Ok(res)
}

pub async fn get_doctor_profile(
    state: &AppState,
    doctor_id: Uuid,
) -> Result<DoctorDetailView, DomainError> {
    let mut tx = state.db.begin_public_tx().await?;
    let doc = discovery_repo::get_public_doctor_profile(&mut tx, doctor_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Verified doctor profile not found".to_string()))?;
    let _ = tx.rollback().await;
    Ok(doc)
}

pub async fn list_doctor_reviews(
    state: &AppState,
    doctor_id: Uuid,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<ReviewView>, CursorPageMeta), DomainError> {
    // Strictly read-only public transaction: selects only `is_published = TRUE` with masked names.
    let mut tx = state.db.begin_public_read_only_tx().await?;
    let res =
        discovery_repo::list_published_doctor_reviews(&mut tx, doctor_id, cursor, limit).await?;
    let _ = tx.rollback().await;
    Ok(res)
}

/// Computes available UTC slots with a 20s Redis read-through cache and graceful PostgreSQL fallback.
pub async fn get_doctor_available_slots(
    state: &AppState,
    doctor_id: Uuid,
    branch_id: Uuid,
    visit_type: VisitType,
    date_from: NaiveDate,
    date_to: NaiveDate,
) -> Result<AvailableSlotsResponse, DomainError> {
    let cache_key =
        slot_cache::slot_cache_key(doctor_id, branch_id, visit_type, date_from, date_to);
    if let Some((branch_timezone, cached_slots)) =
        slot_cache::get_cached_slots(state.cache.as_ref(), &cache_key).await
    {
        let now = Utc::now();
        let fresh_slots: Vec<AvailableSlotView> = cached_slots
            .into_iter()
            .filter(|s| s.start_at >= now)
            .collect();
        return Ok(AvailableSlotsResponse {
            doctor_id,
            branch_timezone,
            slots: fresh_slots,
        });
    }

    let mut tx = state.db.begin_public_read_only_tx().await?;
    let (_, branch_timezone) = discovery_repo::get_active_branch_timezone(&mut tx, branch_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Active branch not found".to_string()))?;

    let bookable = discovery_repo::is_doctor_bookable(&mut tx, doctor_id).await?;
    if !bookable {
        let _ = tx.rollback().await;
        return Ok(AvailableSlotsResponse {
            doctor_id,
            branch_timezone,
            slots: Vec::new(),
        });
    }

    let (templates, overrides) = discovery_repo::load_doctor_templates_and_overrides(
        &mut tx, doctor_id, branch_id, date_from, date_to,
    )
    .await?;

    // Expand UTC query bounds by +/- 1 day to cover every IANA timezone offset safely.
    let range_start = Utc.from_utc_datetime(
        &(date_from - Duration::days(1))
            .and_hms_opt(0, 0, 0)
            .unwrap_or_default(),
    );
    let range_end = Utc.from_utc_datetime(
        &(date_to + Duration::days(2))
            .and_hms_opt(0, 0, 0)
            .unwrap_or_default(),
    );

    let busy_intervals =
        discovery_repo::load_doctor_busy_intervals(&mut tx, doctor_id, range_start, range_end)
            .await?;
    let _ = tx.rollback().await;

    let slots = compute_available_slots(&SlotComputeInput {
        branch_id,
        branch_timezone: &branch_timezone,
        visit_type,
        date_from,
        date_to,
        now_utc: Utc::now(),
        templates: &templates,
        overrides: &overrides,
        busy_intervals: &busy_intervals,
    })?;

    slot_cache::set_cached_slots(state.cache.as_ref(), &cache_key, &branch_timezone, &slots).await;

    Ok(AvailableSlotsResponse {
        doctor_id,
        branch_timezone,
        slots,
    })
}

/// Computes up to 5 alternative bookable slots over the next 7 days for `409 SLOT_CONFLICT` responses.
pub async fn compute_suggested_slots(
    state: &AppState,
    doctor_id: Uuid,
    branch_id: Uuid,
    visit_type: VisitType,
    around: DateTime<Utc>,
) -> Vec<Value> {
    let today = Utc::now().date_naive();
    let base_date = around.date_naive().max(today);
    let date_to = base_date + Duration::days(7);

    let Ok(resp) =
        get_doctor_available_slots(state, doctor_id, branch_id, visit_type, base_date, date_to)
            .await
    else {
        return Vec::new();
    };

    resp.slots
        .into_iter()
        .take(5)
        .filter_map(|slot| serde_json::to_value(slot).ok())
        .collect()
}
