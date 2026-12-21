use clinic_domain::shared::ports::{CacheStore, DomainFuture, RateLimitDecision, RateLimiter};
use redis::aio::ConnectionManager;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::warn;
use uuid::Uuid;

const MAX_FALLBACK_KEYS: usize = 10_000;

/// Lua-atomic GCRA (Generic Cell Rate Algorithm / virtual scheduling leaky bucket).
/// Complexity: O(1) time per request, O(1) space (1 float scalar per key in Redis).
const GCRA_LUA: &str = r#"
local key = KEYS[1]
local emission = tonumber(ARGV[1])
local tolerance = tonumber(ARGV[2])
local now = tonumber(ARGV[3])

local tat = tonumber(redis.call('GET', key)) or now
if tat < now then
    tat = now
end

local allow_at = tat - tolerance
if now < allow_at then
    return { 0, math.ceil(allow_at - now) }
end

local new_tat = tat + emission
local ttl_ms = math.max(1000, math.ceil((new_tat - now) + tolerance))
redis.call('SET', key, tostring(new_tat), 'PX', ttl_ms)
return { 1, 0 }
"#;

/// Resilient Redis 7 store with bounded in-memory GCRA & revocation fallback (Decision D5).
#[derive(Clone)]
pub struct ResilientRedisStore {
    conn: Option<ConnectionManager>,
    fallback_gcra: Arc<RwLock<HashMap<String, f64>>>,
    fallback_kv: Arc<RwLock<HashMap<String, (String, u64)>>>,
}

impl ResilientRedisStore {
    pub async fn connect(redis_url: &str) -> Self {
        let conn = match redis::Client::open(redis_url) {
            Ok(client) => match ConnectionManager::new(client).await {
                Ok(cm) => Some(cm),
                Err(err) => {
                    warn!(error = %err, "Redis unreachable at startup; running in resilient fallback mode");
                    None
                }
            },
            Err(err) => {
                warn!(error = %err, "Invalid REDIS_URL; running in resilient fallback mode");
                None
            }
        };

        Self {
            conn,
            fallback_gcra: Arc::new(RwLock::new(HashMap::new())),
            fallback_kv: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn in_memory_for_test() -> Self {
        Self {
            conn: None,
            fallback_gcra: Arc::new(RwLock::new(HashMap::new())),
            fallback_kv: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    fn now_ms() -> f64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64() * 1000.0)
            .unwrap_or(0.0)
    }

    fn now_secs() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }

    async fn set_flag(&self, key: String, ttl_seconds: u64) {
        let ttl = ttl_seconds.max(1);
        if let Some(mut cm) = self.conn.clone() {
            let _: Result<(), _> = redis::cmd("SET")
                .arg(&key)
                .arg("1")
                .arg("EX")
                .arg(ttl)
                .query_async(&mut cm)
                .await;
        }
        if let Ok(mut map) = self.fallback_kv.write() {
            if map.len() >= MAX_FALLBACK_KEYS {
                let now = Self::now_secs();
                map.retain(|_, (_, exp)| *exp >= now);
            }
            map.insert(key, ("1".to_string(), Self::now_secs() + ttl));
        }
    }

    async fn check_flag(&self, key: String) -> Option<bool> {
        if let Some(mut cm) = self.conn.clone() {
            let res: Result<Option<String>, _> =
                redis::cmd("GET").arg(&key).query_async(&mut cm).await;
            if let Ok(val) = res {
                return Some(val.is_some());
            }
        }
        if let Ok(map) = self.fallback_kv.read() {
            if let Some((_, exp)) = map.get(&key) {
                if *exp >= Self::now_secs() {
                    return Some(true);
                }
            }
        }
        None
    }

    fn check_gcra_memory(
        &self,
        key: &str,
        rate_per_window: u64,
        window_seconds: u64,
        burst: u64,
    ) -> RateLimitDecision {
        let rate = rate_per_window.max(1) as f64;
        let window_ms = (window_seconds.max(1) as f64) * 1000.0;
        let emission = window_ms / rate;
        let tolerance = emission * (burst.saturating_sub(1) as f64);
        let now = Self::now_ms();

        let Ok(mut map) = self.fallback_gcra.write() else {
            return RateLimitDecision {
                allowed: true,
                retry_after_seconds: 0,
            };
        };

        if map.len() >= MAX_FALLBACK_KEYS {
            map.retain(|_, tat| *tat > now);
            if map.len() >= MAX_FALLBACK_KEYS {
                map.clear();
            }
        }

        let tat = map.get(key).copied().unwrap_or(now).max(now);
        let allow_at = tat - tolerance;
        if now < allow_at {
            let retry_ms = (allow_at - now).ceil() as u64;
            return RateLimitDecision {
                allowed: false,
                retry_after_seconds: retry_ms.div_ceil(1000).max(1),
            };
        }

        map.insert(key.to_string(), tat + emission);
        RateLimitDecision {
            allowed: true,
            retry_after_seconds: 0,
        }
    }
}

impl RateLimiter for ResilientRedisStore {
    fn check_gcra<'a>(
        &'a self,
        key: &'a str,
        rate_per_window: u64,
        window_seconds: u64,
        burst: u64,
    ) -> DomainFuture<'a, RateLimitDecision> {
        let key_owned = format!("gcra:{key}");
        Box::pin(async move {
            if let Some(mut cm) = self.conn.clone() {
                let rate = rate_per_window.max(1) as f64;
                let emission = ((window_seconds.max(1) as f64) * 1000.0) / rate;
                let tolerance = emission * (burst.saturating_sub(1) as f64);
                let now = Self::now_ms();
                let script = redis::Script::new(GCRA_LUA);
                let res: Result<(i64, i64), _> = script
                    .key(&key_owned)
                    .arg(emission)
                    .arg(tolerance)
                    .arg(now)
                    .invoke_async(&mut cm)
                    .await;
                if let Ok((allowed, retry_ms)) = res {
                    return RateLimitDecision {
                        allowed: allowed == 1,
                        retry_after_seconds: if allowed == 1 {
                            0
                        } else {
                            (retry_ms.max(1) as u64).div_ceil(1000)
                        },
                    };
                }
            }
            self.check_gcra_memory(&key_owned, rate_per_window, window_seconds, burst)
        })
    }
}

impl CacheStore for ResilientRedisStore {
    fn is_healthy<'a>(&'a self) -> DomainFuture<'a, bool> {
        Box::pin(async move {
            let Some(mut cm) = self.conn.clone() else {
                return false;
            };
            redis::cmd("PING")
                .query_async::<String>(&mut cm)
                .await
                .map(|r| r.eq_ignore_ascii_case("PONG"))
                .unwrap_or(false)
        })
    }

    fn revoke_jti<'a>(&'a self, jti: Uuid, ttl_seconds: u64) -> DomainFuture<'a, ()> {
        let key = format!("revoked:jti:{jti}");
        Box::pin(async move { self.set_flag(key, ttl_seconds).await })
    }

    fn is_jti_revoked<'a>(&'a self, jti: Uuid) -> DomainFuture<'a, Option<bool>> {
        let key = format!("revoked:jti:{jti}");
        Box::pin(async move { self.check_flag(key).await })
    }

    fn revoke_session<'a>(&'a self, session_id: Uuid, ttl_seconds: u64) -> DomainFuture<'a, ()> {
        let key = format!("revoked:sid:{session_id}");
        Box::pin(async move { self.set_flag(key, ttl_seconds).await })
    }

    fn is_session_revoked<'a>(&'a self, session_id: Uuid) -> DomainFuture<'a, Option<bool>> {
        let key = format!("revoked:sid:{session_id}");
        Box::pin(async move { self.check_flag(key).await })
    }

    fn mark_break_glass_revoked<'a>(
        &'a self,
        break_glass_id: Uuid,
        ttl_seconds: u64,
    ) -> DomainFuture<'a, ()> {
        let key = format!("revoked:bg:{break_glass_id}");
        Box::pin(async move { self.set_flag(key, ttl_seconds).await })
    }

    fn is_break_glass_revoked<'a>(
        &'a self,
        break_glass_id: Uuid,
    ) -> DomainFuture<'a, Option<bool>> {
        let key = format!("revoked:bg:{break_glass_id}");
        Box::pin(async move { self.check_flag(key).await })
    }

    fn get_string<'a>(&'a self, key: &'a str) -> DomainFuture<'a, Option<String>> {
        let key_owned = key.to_string();
        Box::pin(async move {
            if let Some(mut cm) = self.conn.clone() {
                if let Ok(val) = redis::cmd("GET")
                    .arg(&key_owned)
                    .query_async::<Option<String>>(&mut cm)
                    .await
                {
                    return val;
                }
            }
            if let Ok(map) = self.fallback_kv.read() {
                if let Some((v, exp)) = map.get(&key_owned) {
                    if *exp >= Self::now_secs() {
                        return Some(v.clone());
                    }
                }
            }
            None
        })
    }

    fn set_string<'a>(
        &'a self,
        key: &'a str,
        value: String,
        ttl_seconds: u64,
    ) -> DomainFuture<'a, ()> {
        let key_owned = key.to_string();
        let ttl = ttl_seconds.max(1);
        Box::pin(async move {
            if let Some(mut cm) = self.conn.clone() {
                let _: Result<(), _> = redis::cmd("SET")
                    .arg(&key_owned)
                    .arg(&value)
                    .arg("EX")
                    .arg(ttl)
                    .query_async(&mut cm)
                    .await;
            }
            if let Ok(mut map) = self.fallback_kv.write() {
                if map.len() >= MAX_FALLBACK_KEYS {
                    let now = Self::now_secs();
                    map.retain(|_, (_, exp)| *exp >= now);
                }
                map.insert(key_owned, (value, Self::now_secs() + ttl));
            }
        })
    }

    /// Non-blocking cursor `SCAN` deletion (never blocks Redis with `KEYS *`).
    fn delete_prefix<'a>(&'a self, prefix: &'a str) -> DomainFuture<'a, ()> {
        let pattern = format!("{prefix}*");
        let prefix_owned = prefix.to_string();
        Box::pin(async move {
            if let Some(mut cm) = self.conn.clone() {
                let mut cursor: u64 = 0;
                loop {
                    let scan_res: Result<(u64, Vec<String>), _> = redis::cmd("SCAN")
                        .arg(cursor)
                        .arg("MATCH")
                        .arg(&pattern)
                        .arg("COUNT")
                        .arg(100)
                        .query_async(&mut cm)
                        .await;
                    let Ok((next_cursor, keys)) = scan_res else {
                        break;
                    };
                    if !keys.is_empty() {
                        let _: Result<(), _> =
                            redis::cmd("DEL").arg(keys).query_async(&mut cm).await;
                    }
                    cursor = next_cursor;
                    if cursor == 0 {
                        break;
                    }
                }
            }
            if let Ok(mut map) = self.fallback_kv.write() {
                map.retain(|k, _| !k.starts_with(&prefix_owned));
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn memory_gcra_enforces_exact_burst_and_returns_retry_after() {
        let store = ResilientRedisStore::in_memory_for_test();
        let d1 = store.check_gcra("test:ip", 2, 60, 2).await;
        let d2 = store.check_gcra("test:ip", 2, 60, 2).await;
        let d3 = store.check_gcra("test:ip", 2, 60, 2).await;
        assert!(d1.allowed);
        assert!(d2.allowed);
        assert!(!d3.allowed);
        assert!(d3.retry_after_seconds >= 1);
    }

    #[tokio::test]
    async fn revoked_jti_and_session_remembered_in_fallback_mode() {
        let store = ResilientRedisStore::in_memory_for_test();
        let jti = Uuid::now_v7();
        let sid = Uuid::now_v7();
        assert_eq!(store.is_jti_revoked(jti).await, None);
        store.revoke_jti(jti, 60).await;
        assert_eq!(store.is_jti_revoked(jti).await, Some(true));

        assert_eq!(store.is_session_revoked(sid).await, None);
        store.revoke_session(sid, 60).await;
        assert_eq!(store.is_session_revoked(sid).await, Some(true));
    }
}
