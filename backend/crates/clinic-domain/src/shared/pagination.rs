use serde::{Deserialize, Serialize};
use uuid::Uuid;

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
