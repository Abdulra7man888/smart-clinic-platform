use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub fn clamp_cursor_limit(limit: i64) -> i64 {
    limit.clamp(1, 100)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CursorPageMeta {
    pub limit: i64,
    pub has_more: bool,
    pub next_cursor: Option<String>,
}

impl CursorPageMeta {
    pub fn from_items<T, F>(items: &mut Vec<T>, limit: i64, id_fn: F) -> Self
    where
        F: Fn(&T) -> Uuid,
    {
        let limit_usize = limit.max(1) as usize;
        let has_more = items.len() > limit_usize;
        if has_more {
            items.truncate(limit_usize);
        }
        let next_cursor = if has_more {
            items.last().map(|item| id_fn(item).to_string())
        } else {
            None
        };
        Self {
            limit,
            has_more,
            next_cursor,
        }
    }
}

/// Hybrid pagination metadata (AD-9): supports cursor feeds and bounded Admin/Billing tables (`per_page <= 100`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HybridPageMeta {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<i64>,
    pub has_more: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_page: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_items: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_pages: Option<i64>,
}

impl HybridPageMeta {
    pub fn cursor<T, F>(items: &mut Vec<T>, limit: i64, id_fn: F) -> Self
    where
        F: Fn(&T) -> Uuid,
    {
        let c = CursorPageMeta::from_items(items, clamp_cursor_limit(limit), id_fn);
        Self {
            limit: Some(c.limit),
            has_more: c.has_more,
            next_cursor: c.next_cursor,
            page: None,
            per_page: None,
            total_items: None,
            total_pages: None,
        }
    }

    pub fn offset(page: i64, per_page: i64, total_items: i64) -> Self {
        let clamped_page = page.max(1);
        let clamped_per_page = per_page.clamp(1, 100);
        let safe_total = total_items.max(0);
        let total_pages = if safe_total == 0 {
            0
        } else {
            (safe_total + clamped_per_page - 1) / clamped_per_page
        };
        Self {
            limit: None,
            has_more: clamped_page * clamped_per_page < safe_total,
            next_cursor: None,
            page: Some(clamped_page),
            per_page: Some(clamped_per_page),
            total_items: Some(safe_total),
            total_pages: Some(total_pages),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hybrid_page_meta_offset_computes_total_pages_and_has_more() {
        let m1 = HybridPageMeta::offset(1, 20, 45);
        assert_eq!(m1.total_items, Some(45));
        assert_eq!(m1.total_pages, Some(3));
        assert!(m1.has_more);

        let m3 = HybridPageMeta::offset(3, 20, 45);
        assert!(!m3.has_more);

        let empty = HybridPageMeta::offset(1, 20, 0);
        assert_eq!(empty.total_pages, Some(0));
        assert!(!empty.has_more);
    }
}
