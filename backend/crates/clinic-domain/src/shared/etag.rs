use chrono::{DateTime, Utc};

/// Formats a weak RFC 7232 ETag from a mutable row's `updated_at` timestamp (`W/"<epoch_ms>"`).
/// Complexity: O(1) time, O(1) space.
pub fn format_weak_etag(updated_at: DateTime<Utc>) -> String {
    format!("W/\"{}\"", updated_at.timestamp_millis())
}

/// Parses an `If-Match` weak or strong ETag (`W/"1700000000000"` or `"1700000000000"`) into epoch ms.
pub fn parse_etag_millis(header_val: &str) -> Option<i64> {
    let trimmed = header_val.trim();
    if trimmed == "*" {
        return None;
    }
    let stripped = trimmed
        .strip_prefix("W/")
        .or_else(|| trimmed.strip_prefix("w/"))
        .unwrap_or(trimmed);
    let inner = stripped.strip_prefix('"')?.strip_suffix('"')?;
    inner.parse::<i64>().ok()
}

/// Checks whether a client's `If-Match` header matches the current row timestamp.
pub fn matches_if_match(if_match: Option<&str>, current_updated_at: DateTime<Utc>) -> bool {
    let Some(raw) = if_match else {
        return true;
    };
    if raw.trim() == "*" {
        return true;
    }
    parse_etag_millis(raw)
        .map(|ms| ms == current_updated_at.timestamp_millis())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn etag_round_trip_and_matching() {
        let ts = Utc.timestamp_millis_opt(1_766_300_000_123).unwrap();
        let tag = format_weak_etag(ts);
        assert_eq!(tag, "W/\"1766300000123\"");
        assert!(matches_if_match(Some(&tag), ts));
        assert!(matches_if_match(Some("\"1766300000123\""), ts));
        assert!(!matches_if_match(Some("W/\"1766300000999\""), ts));
        assert!(matches_if_match(None, ts));
    }
}
