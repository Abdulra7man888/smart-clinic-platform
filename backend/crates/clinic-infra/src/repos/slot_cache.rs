//! 20-Second Redis Read-Through Slot Cache with Doctor-Scoped Prefix Invalidation
//! and Graceful PostgreSQL Fallback when Redis is unavailable.

use chrono::NaiveDate;
use clinic_domain::scheduling::{fsm::VisitType, models::AvailableSlotView};
use clinic_domain::shared::ports::CacheStore;
use uuid::Uuid;

pub const SLOT_CACHE_TTL_SECONDS: u64 = 20;

pub fn slot_cache_prefix(doctor_id: Uuid) -> String {
    format!("slots:v1:{doctor_id}:")
}

pub fn slot_cache_key(
    doctor_id: Uuid,
    branch_id: Uuid,
    visit_type: VisitType,
    date_from: NaiveDate,
    date_to: NaiveDate,
) -> String {
    format!(
        "slots:v1:{doctor_id}:{branch_id}:{}:{date_from}:{date_to}",
        visit_type.as_pg_str()
    )
}

pub async fn get_cached_slots(
    cache: &dyn CacheStore,
    key: &str,
) -> Option<(String, Vec<AvailableSlotView>)> {
    let raw = cache.get_string(key).await?;
    serde_json::from_str::<(String, Vec<AvailableSlotView>)>(&raw).ok()
}

pub async fn set_cached_slots(
    cache: &dyn CacheStore,
    key: &str,
    branch_timezone: &str,
    slots: &[AvailableSlotView],
) {
    if let Ok(serialized) = serde_json::to_string(&(branch_timezone, slots)) {
        cache
            .set_string(key, serialized, SLOT_CACHE_TTL_SECONDS)
            .await;
    }
}

pub async fn invalidate_doctor_slots_cache(cache: &dyn CacheStore, doctor_id: Uuid) {
    cache.delete_prefix(&slot_cache_prefix(doctor_id)).await;
}
