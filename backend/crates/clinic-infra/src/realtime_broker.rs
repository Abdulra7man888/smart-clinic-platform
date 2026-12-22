//! Real-Time WebSocket Event Broker (`Observer/Pub-Sub` + Bounded 5-Min Replay Streams).
//!
//! Primary path: Redis Pub/Sub (`ws:pubsub:<channel>`) for sub-millisecond cross-pod fan-out
//! and bounded per-channel Redis Streams (`XADD ws:stream:<channel> MAXLEN ~ 200 * ...`, `EXPIRE 300`).
//!
//! Resilient fallback: bounded per-channel `VecDeque` (`<= 200` events, 300s TTL) + Tokio broadcast hub
//! so offline unit/integration tests and degraded-Redis environments work deterministically.

use chrono::{DateTime, Duration, Utc};
use clinic_domain::consultations_media::realtime::WsEventEnvelope;
use futures_util::StreamExt;
use redis::aio::ConnectionManager;
use std::collections::{HashMap, VecDeque};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, RwLock,
};
use tokio::sync::broadcast;
use tracing::{debug, warn};
use uuid::Uuid;

/// Bounded per-channel replay stream capacity (`api/asyncapi.yaml` v1.1.1).
pub const REPLAY_STREAM_MAX_LEN: usize = 200;
/// Replay stream retention window (5 minutes = 300 seconds).
pub const REPLAY_STREAM_TTL_SECONDS: u64 = 300;
/// Bounded broadcast fan-out channel capacity per subscribed topic.
const LOCAL_HUB_BROADCAST_CAP: usize = 128;
/// Cap on distinct local fallback replay channels to bound memory in O(1) worst-case.
const MAX_LOCAL_REPLAY_CHANNELS: usize = 2_048;

const PUBSUB_PREFIX: &str = "ws:pubsub:";
const STREAM_PREFIX: &str = "ws:stream:";

type RedisStreamRange = Vec<(String, Vec<(String, String)>)>;

#[derive(Clone)]
pub struct RealtimeBroker {
    conn: Option<ConnectionManager>,
    pubsub_ready: Arc<AtomicBool>,
    hub: Arc<RwLock<HashMap<String, broadcast::Sender<WsEventEnvelope>>>>,
    local_replay: Arc<RwLock<HashMap<String, VecDeque<WsEventEnvelope>>>>,
}

impl RealtimeBroker {
    /// Connects to Redis Pub/Sub + Streams with automatic background fan-out listener and
    /// resilient in-memory fallback when Redis is unreachable.
    pub async fn connect(redis_url: &str) -> Self {
        let client = match redis::Client::open(redis_url) {
            Ok(c) => c,
            Err(err) => {
                warn!(error = %err, "Invalid REDIS_URL for realtime broker; using local hub");
                return Self::in_memory_for_test();
            }
        };

        let conn = match ConnectionManager::new(client.clone()).await {
            Ok(cm) => Some(cm),
            Err(err) => {
                warn!(error = %err, "Redis unreachable for realtime broker; using local hub");
                None
            }
        };

        let broker = Self {
            conn: conn.clone(),
            pubsub_ready: Arc::new(AtomicBool::new(false)),
            hub: Arc::new(RwLock::new(HashMap::new())),
            local_replay: Arc::new(RwLock::new(HashMap::new())),
        };

        if conn.is_some() {
            let hub_clone = broker.hub.clone();
            let ready_clone = broker.pubsub_ready.clone();
            tokio::spawn(async move {
                run_redis_pubsub_loop(client, hub_clone, ready_clone).await;
            });
        }

        broker
    }

    pub fn in_memory_for_test() -> Self {
        Self {
            conn: None,
            pubsub_ready: Arc::new(AtomicBool::new(false)),
            hub: Arc::new(RwLock::new(HashMap::new())),
            local_replay: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Publishes an event to Redis Stream (for `last_event_id` replay) and fans out via Redis Pub/Sub
    /// (or local hub when Pub/Sub listener is inactive).
    /// Complexity: O(1) Redis XADD + O(S) local subscriber broadcast, O(1) bounded memory per channel.
    pub async fn publish(&self, event: WsEventEnvelope) {
        let channel = event.channel.clone();
        let serialized = match serde_json::to_string(&event) {
            Ok(s) => s,
            Err(err) => {
                warn!(error = %err, channel = %channel, "failed to serialize WS event");
                return;
            }
        };

        self.append_local_replay(&channel, event.clone());

        let mut published_via_redis = false;
        if let Some(mut cm) = self.conn.clone() {
            let stream_key = format!("{STREAM_PREFIX}{channel}");
            let pubsub_key = format!("{PUBSUB_PREFIX}{channel}");

            let mut pipe = redis::pipe();
            pipe.cmd("XADD")
                .arg(&stream_key)
                .arg("MAXLEN")
                .arg("~")
                .arg(REPLAY_STREAM_MAX_LEN)
                .arg("*")
                .arg("event_id")
                .arg(event.event_id.to_string())
                .arg("json")
                .arg(&serialized)
                .ignore()
                .cmd("EXPIRE")
                .arg(&stream_key)
                .arg(REPLAY_STREAM_TTL_SECONDS)
                .ignore()
                .cmd("PUBLISH")
                .arg(&pubsub_key)
                .arg(&serialized)
                .ignore();

            match pipe.query_async::<()>(&mut cm).await {
                Ok(()) => {
                    published_via_redis = self.pubsub_ready.load(Ordering::Acquire);
                }
                Err(err) => {
                    warn!(error = %err, channel = %channel, "Redis realtime publish failed; falling back locally");
                }
            }
        }

        // If Redis Pub/Sub loop is not active (e.g., offline tests or reconnect window),
        // fan out directly to local subscribers so zero events are lost.
        if !published_via_redis {
            broadcast_local(&self.hub, event);
        }
    }

    /// Subscribes to live events for `channel`.
    /// Complexity: O(1) amortized HashMap lookup/insert.
    pub fn subscribe(&self, channel: &str) -> broadcast::Receiver<WsEventEnvelope> {
        let mut guard = self.hub.write().unwrap_or_else(|e| e.into_inner());
        // Opportunistically prune idle channels with zero subscribers to keep memory bounded.
        if guard.len() >= MAX_LOCAL_REPLAY_CHANNELS {
            guard.retain(|_, tx| tx.receiver_count() > 0);
        }
        guard
            .entry(channel.to_string())
            .or_insert_with(|| broadcast::channel(LOCAL_HUB_BROADCAST_CAP).0)
            .subscribe()
    }

    /// Replays missed events strictly after `last_event_id` (time-ordered UUIDv7) from the
    /// bounded 5-minute Redis Stream (falling back to local ring buffer).
    /// Complexity: O(R) read where R <= 200 (O(1) bounded) + O(log R) binary search partition point.
    pub async fn replay_since(&self, channel: &str, last_event_id: Uuid) -> Vec<WsEventEnvelope> {
        if let Some(mut cm) = self.conn.clone() {
            let stream_key = format!("{STREAM_PREFIX}{channel}");
            let res: Result<RedisStreamRange, _> = redis::cmd("XRANGE")
                .arg(&stream_key)
                .arg("-")
                .arg("+")
                .arg("COUNT")
                .arg(REPLAY_STREAM_MAX_LEN)
                .query_async(&mut cm)
                .await;

            if let Ok(entries) = res {
                let mut parsed = Vec::with_capacity(entries.len());
                for (_entry_id, fields) in entries {
                    if let Some((_, raw_json)) = fields.into_iter().find(|(k, _)| k == "json") {
                        if let Ok(ev) = serde_json::from_str::<WsEventEnvelope>(&raw_json) {
                            parsed.push(ev);
                        }
                    }
                }
                if !parsed.is_empty() {
                    return filter_after_uuidv7(parsed, last_event_id);
                }
            }
        }

        let cutoff = Utc::now() - Duration::seconds(REPLAY_STREAM_TTL_SECONDS as i64);
        let snapshot: Vec<WsEventEnvelope> = {
            let guard = self.local_replay.read().unwrap_or_else(|e| e.into_inner());
            guard
                .get(channel)
                .map(|dq| {
                    dq.iter()
                        .filter(|e| e.timestamp >= cutoff)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default()
        };
        filter_after_uuidv7(snapshot, last_event_id)
    }

    fn append_local_replay(&self, channel: &str, event: WsEventEnvelope) {
        let mut guard = self.local_replay.write().unwrap_or_else(|e| e.into_inner());
        let cutoff = Utc::now() - Duration::seconds(REPLAY_STREAM_TTL_SECONDS as i64);
        if guard.len() >= MAX_LOCAL_REPLAY_CHANNELS {
            guard.retain(|_, dq| dq.back().is_some_and(|e| e.timestamp >= cutoff));
        }
        let dq = guard.entry(channel.to_string()).or_default();
        while dq.front().is_some_and(|e| e.timestamp < cutoff) {
            dq.pop_front();
        }
        if dq.len() >= REPLAY_STREAM_MAX_LEN {
            dq.pop_front();
        }
        dq.push_back(event);
    }
}

/// Binary-search UUIDv7 cursor filter (`O(log R + K)` where `R <= 200`).
fn filter_after_uuidv7(
    mut events: Vec<WsEventEnvelope>,
    last_event_id: Uuid,
) -> Vec<WsEventEnvelope> {
    if !events.is_sorted_by_key(|e| e.event_id) {
        events.sort_by_key(|e| e.event_id);
    }
    let idx = events.partition_point(|e| e.event_id <= last_event_id);
    events.split_off(idx)
}

fn broadcast_local(
    hub: &Arc<RwLock<HashMap<String, broadcast::Sender<WsEventEnvelope>>>>,
    event: WsEventEnvelope,
) {
    let tx_opt = {
        let guard = hub.read().unwrap_or_else(|e| e.into_inner());
        guard.get(&event.channel).cloned()
    };
    if let Some(tx) = tx_opt {
        let _ = tx.send(event);
    }
}

async fn run_redis_pubsub_loop(
    client: redis::Client,
    hub: Arc<RwLock<HashMap<String, broadcast::Sender<WsEventEnvelope>>>>,
    pubsub_ready: Arc<AtomicBool>,
) {
    let mut backoff_ms: u64 = 500;
    loop {
        match client.get_async_pubsub().await {
            Ok(mut pubsub) => {
                if let Err(err) = pubsub.psubscribe(format!("{PUBSUB_PREFIX}*")).await {
                    warn!(error = %err, "Redis PSUBSCRIBE failed; retrying");
                    pubsub_ready.store(false, Ordering::Release);
                } else {
                    debug!("Redis realtime PSUBSCRIBE connected");
                    pubsub_ready.store(true, Ordering::Release);
                    backoff_ms = 500;

                    let mut stream = pubsub.into_on_message();
                    while let Some(msg) = stream.next().await {
                        if let Ok(payload_str) = msg.get_payload::<String>() {
                            if let Ok(ev) = serde_json::from_str::<WsEventEnvelope>(&payload_str) {
                                broadcast_local(&hub, ev);
                            }
                        }
                    }
                    pubsub_ready.store(false, Ordering::Release);
                    warn!("Redis PSUBSCRIBE stream closed; reconnecting");
                }
            }
            Err(err) => {
                pubsub_ready.store(false, Ordering::Release);
                warn!(error = %err, "Redis Pub/Sub connection failed; retrying");
            }
        }

        tokio::time::sleep(std::time::Duration::from_millis(backoff_ms)).await;
        backoff_ms = (backoff_ms * 2).min(10_000);
    }
}

/// Helper used by tests to inspect stream TTL expiration semantics cleanly.
#[allow(dead_code)]
fn is_expired(ts: DateTime<Utc>, now: DateTime<Utc>) -> bool {
    now - ts > Duration::seconds(REPLAY_STREAM_TTL_SECONDS as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clinic_domain::consultations_media::realtime::{event_types, WsChannel};
    use serde_json::json;

    #[tokio::test]
    async fn local_broker_fans_out_live_and_replays_strictly_after_last_event_id() {
        let broker = RealtimeBroker::in_memory_for_test();
        let appt_id = Uuid::now_v7();
        let ch = WsChannel::WaitingRoom {
            appointment_id: appt_id,
        };
        let addr = ch.address();

        let mut rx = broker.subscribe(&addr);

        let e1 = WsEventEnvelope::new(
            ch,
            event_types::WAITING_ROOM_QUEUE_UPDATED,
            None,
            json!({"n": 1}),
        );
        tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        let e2 = WsEventEnvelope::new(
            ch,
            event_types::WAITING_ROOM_QUEUE_UPDATED,
            None,
            json!({"n": 2}),
        );
        tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        let e3 = WsEventEnvelope::new(
            ch,
            event_types::WAITING_ROOM_PATIENT_ADMITTED,
            None,
            json!({"n": 3}),
        );

        broker.publish(e1.clone()).await;
        broker.publish(e2.clone()).await;
        broker.publish(e3.clone()).await;

        assert_eq!(rx.recv().await.unwrap().event_id, e1.event_id);
        assert_eq!(rx.recv().await.unwrap().event_id, e2.event_id);
        assert_eq!(rx.recv().await.unwrap().event_id, e3.event_id);

        let replayed = broker.replay_since(&addr, e1.event_id).await;
        assert_eq!(replayed.len(), 2);
        assert_eq!(replayed[0].event_id, e2.event_id);
        assert_eq!(replayed[1].event_id, e3.event_id);

        let replayed_end = broker.replay_since(&addr, e3.event_id).await;
        assert!(replayed_end.is_empty());
    }

    #[tokio::test]
    async fn local_replay_ring_is_strictly_bounded_to_max_len() {
        let broker = RealtimeBroker::in_memory_for_test();
        let ch = WsChannel::DoctorQueue {
            doctor_id: Uuid::now_v7(),
        };
        let addr = ch.address();
        let zero_uuid = Uuid::nil();

        for i in 0..(REPLAY_STREAM_MAX_LEN + 25) {
            let ev = WsEventEnvelope::new(
                ch,
                event_types::DOCTOR_QUEUE_REORDERED,
                None,
                json!({ "seq": i }),
            );
            broker.publish(ev).await;
        }

        let all = broker.replay_since(&addr, zero_uuid).await;
        assert_eq!(all.len(), REPLAY_STREAM_MAX_LEN);
    }
}
