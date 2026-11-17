// [LAYER: CORE]
// @sovereign-ignore SPI-203
//! Stream delivery hub (`StreamHubDO`), dispatch queue (`DispatchQueue`), and chat broadcast signal.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use tokio::sync::broadcast;

use crate::domain::types::RunEvent;
use crate::infrastructure::{CloudflareQueueClient, RedisBus};
use crate::plumbing::sync::SharedState;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct QueueMessage {
    pub tenant_id: String,
    pub run_id: String,
}

type RunChannelKey = (String, String);
type ChannelMap = HashMap<RunChannelKey, broadcast::Sender<RunEvent>>;
type SequenceMap = HashMap<RunChannelKey, u64>;
type RedisPublishSender =
    Arc<std::sync::Mutex<Option<tokio::sync::mpsc::UnboundedSender<(String, Vec<u8>)>>>>;
type CfPublishSender =
    Arc<std::sync::Mutex<Option<tokio::sync::mpsc::UnboundedSender<(String, String, RunEvent)>>>>;

fn encode_url_seg(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Durable Object Stream Hub managing active subscriber channels and event replay from R2.
#[derive(Clone, Default)]
pub struct StreamHubDO {
    channels: SharedState<ChannelMap>,
    sequences: SharedState<SequenceMap>,
    redis: Option<Arc<RedisBus>>,
    redis_publish_tx: RedisPublishSender,
    cf_publish_url: Option<String>,
    cf_internal_secret: Option<String>,
    cf_publish_tx: CfPublishSender,
}

impl StreamHubDO {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_redis(redis: Arc<RedisBus>) -> Self {
        Self {
            channels: SharedState::default(),
            sequences: SharedState::default(),
            redis: Some(redis),
            redis_publish_tx: Arc::new(std::sync::Mutex::new(None)),
            cf_publish_url: None,
            cf_internal_secret: None,
            cf_publish_tx: Arc::new(std::sync::Mutex::new(None)),
        }
    }

    pub fn with_cloudflare_publish_url(url: impl Into<String>) -> Self {
        Self::with_cloudflare_publish_url_and_secret(url, None)
    }

    pub fn with_cloudflare_publish_url_and_secret(
        url: impl Into<String>,
        secret: Option<String>,
    ) -> Self {
        let trimmed = url.into().trim().trim_end_matches('/').to_string();
        let normalized = if trimmed.ends_with("/internal/stream") {
            trimmed
        } else {
            format!("{trimmed}/internal/stream")
        };
        let clean_secret = secret
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Self {
            channels: SharedState::default(),
            sequences: SharedState::default(),
            redis: None,
            redis_publish_tx: Arc::new(std::sync::Mutex::new(None)),
            cf_publish_url: Some(normalized),
            cf_internal_secret: clean_secret,
            cf_publish_tx: Arc::new(std::sync::Mutex::new(None)),
        }
    }

    pub fn next_sequence(&self, tenant_id: &str, run_id: &str) -> u64 {
        let mut guard = self.sequences.write();
        let entry = guard
            .entry((tenant_id.to_string(), run_id.to_string()))
            .or_insert(0);
        *entry += 1;
        *entry
    }

    pub fn publish_local(&self, tenant_id: &str, run_id: &str, event: RunEvent) {
        let mut guard = self.channels.write();
        let tx = guard
            .entry((tenant_id.to_string(), run_id.to_string()))
            .or_insert_with(|| {
                let (tx, _) = broadcast::channel(128);
                tx
            });
        let _ = tx.send(event);
    }

    pub fn publish(&self, tenant_id: &str, run_id: &str, event: RunEvent) {
        self.publish_local(tenant_id, run_id, event.clone());
        if let Some(ref base_url) = self.cf_publish_url {
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                let mut guard = match self.cf_publish_tx.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                if guard.is_none() {
                    let (tx, mut rx) =
                        tokio::sync::mpsc::unbounded_channel::<(String, String, RunEvent)>();
                    let base = base_url.clone();
                    let client = reqwest::Client::builder()
                        .timeout(std::time::Duration::from_secs(10))
                        .build()
                        .unwrap_or_default();
                    let secret = self.cf_internal_secret.clone().or_else(|| {
                        std::env::var("GALXAI_INTERNAL_SECRET")
                            .ok()
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                    });
                    handle.spawn(async move {
                        while let Some((tid, rid, ev)) = rx.recv().await {
                            let target = format!(
                                "{base}/{}/{}/publish",
                                encode_url_seg(&tid),
                                encode_url_seg(&rid)
                            );
                            let mut req = client.post(&target).json(&serde_json::json!({
                                "id": ev.id,
                                "event": ev.event,
                                "data": ev.data,
                                "created_at": ev.created_at.to_rfc3339(),
                            }));
                            if let Some(ref sec) = secret {
                                req = req.header("x-galxai-internal-secret", sec);
                            }
                            let _ = req.send().await;
                        }
                    });
                    *guard = Some(tx);
                }
                if let Some(ref tx) = *guard {
                    let _ = tx.send((tenant_id.to_string(), run_id.to_string(), event.clone()));
                }
            }
        }
        if let Some(ref redis) = self.redis {
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                let channel = format!("galxai:stream:{tenant_id}:{run_id}");
                if let Ok(payload) = serde_json::to_vec(&event) {
                    let mut guard = match self.redis_publish_tx.lock() {
                        Ok(g) => g,
                        Err(poisoned) => poisoned.into_inner(),
                    };
                    if guard.is_none() {
                        let (tx, mut rx) =
                            tokio::sync::mpsc::unbounded_channel::<(String, Vec<u8>)>();
                        let redis_client = Arc::clone(redis);
                        handle.spawn(async move {
                            while let Some((ch, bytes)) = rx.recv().await {
                                let _ = redis_client.publish(&ch, &bytes).await;
                            }
                        });
                        *guard = Some(tx);
                    }
                    if let Some(ref tx) = *guard {
                        let _ = tx.send((channel, payload));
                    }
                }
            }
        }
    }

    pub fn spawn_redis_subscriber(&self) -> Option<tokio::task::JoinHandle<()>> {
        let redis = self.redis.as_ref()?.clone();
        let hub = self.clone();
        Some(tokio::spawn(async move {
            let (tx, mut rx) = tokio::sync::mpsc::channel::<(String, Vec<u8>)>(4096);
            let redis_reader = Arc::clone(&redis);
            tokio::spawn(async move {
                loop {
                    let (raw_tx, mut raw_rx) =
                        tokio::sync::mpsc::unbounded_channel::<(String, Vec<u8>)>();
                    let tx_fwd = tx.clone();
                    let reader_fut = redis_reader.psubscribe_loop("galxai:stream:*", raw_tx);
                    let fwd_fut = async {
                        while let Some(item) = raw_rx.recv().await {
                            if tx_fwd.send(item).await.is_err() {
                                break;
                            }
                        }
                    };
                    let (reader_res, _) = tokio::join!(reader_fut, fwd_fut);
                    let _ = reader_res;
                    if tx.is_closed() {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                }
            });
            while let Some((channel, payload)) = rx.recv().await {
                if let Some(rest) = channel.strip_prefix("galxai:stream:") {
                    if let Some((tenant_id, run_id)) = rest.rsplit_once(':') {
                        if let Ok(event) = serde_json::from_slice::<RunEvent>(&payload) {
                            hub.publish_local(tenant_id, run_id, event);
                        }
                    }
                }
            }
        }))
    }

    pub fn subscribe(&self, tenant_id: &str, run_id: &str) -> broadcast::Receiver<RunEvent> {
        let mut guard = self.channels.write();
        if guard.len() > 2048 {
            guard.retain(|_, ch| ch.receiver_count() > 0);
        }
        let tx = guard
            .entry((tenant_id.to_string(), run_id.to_string()))
            .or_insert_with(|| {
                let (tx, _) = broadcast::channel(128);
                tx
            });
        tx.subscribe()
    }

    pub fn close_run(&self, tenant_id: &str, run_id: &str) {
        let key = (tenant_id.to_string(), run_id.to_string());
        self.channels.write().remove(&key);
        self.sequences.write().remove(&key);
    }
}

/// Cloudflare Queue abstraction carrying only the run reference (`tenant_id`, `run_id`).
#[derive(Clone, Default)]
pub struct DispatchQueue {
    items: SharedState<VecDeque<QueueMessage>>,
    notify: Arc<tokio::sync::Notify>,
    redis: Option<Arc<RedisBus>>,
    cloudflare: Option<Arc<CloudflareQueueClient>>,
}

impl DispatchQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_redis(redis: Arc<RedisBus>) -> Self {
        Self {
            items: SharedState::default(),
            notify: Arc::new(tokio::sync::Notify::new()),
            redis: Some(redis),
            cloudflare: None,
        }
    }

    pub fn with_cloudflare(cloudflare: Arc<CloudflareQueueClient>) -> Self {
        Self {
            items: SharedState::default(),
            notify: Arc::new(tokio::sync::Notify::new()),
            redis: None,
            cloudflare: Some(cloudflare),
        }
    }

    pub fn has_redis(&self) -> bool {
        self.redis.is_some()
    }

    pub fn has_cloudflare(&self) -> bool {
        self.cloudflare.is_some()
    }

    pub fn is_distributed(&self) -> bool {
        self.redis.is_some() || self.cloudflare.is_some()
    }

    pub fn contains_run(&self, tenant_id: &str, run_id: &str) -> bool {
        self.items
            .read()
            .iter()
            .any(|m| m.tenant_id == tenant_id && m.run_id == run_id)
    }

    pub fn enqueue(&self, msg: QueueMessage) {
        if let Some(ref cf) = self.cloudflare {
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                if let Ok(payload) = serde_json::to_value(&msg) {
                    let cf = Arc::clone(cf);
                    let notify = Arc::clone(&self.notify);
                    handle.spawn(async move {
                        let _ = cf.push_message(&payload).await;
                        notify.notify_one();
                    });
                    return;
                }
            }
        }
        if let Some(ref redis) = self.redis {
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                if let Ok(payload) = serde_json::to_vec(&msg) {
                    let redis = Arc::clone(redis);
                    let notify = Arc::clone(&self.notify);
                    handle.spawn(async move {
                        let _ = redis.rpush("galxai:dispatch_queue", &payload).await;
                        notify.notify_one();
                    });
                    return;
                }
            }
        }
        self.items.write().push_back(msg);
        self.notify.notify_one();
    }

    pub async fn enqueue_async(&self, msg: QueueMessage) {
        if let Some(ref cf) = self.cloudflare {
            if let Ok(payload) = serde_json::to_value(&msg) {
                if cf.push_message(&payload).await.is_ok() {
                    self.notify.notify_one();
                    return;
                }
            }
        }
        if let Some(ref redis) = self.redis {
            if let Ok(payload) = serde_json::to_vec(&msg) {
                if redis.rpush("galxai:dispatch_queue", &payload).await.is_ok() {
                    self.notify.notify_one();
                    return;
                }
            }
        }
        self.items.write().push_back(msg);
        self.notify.notify_one();
    }

    pub fn dequeue(&self) -> Option<QueueMessage> {
        self.items.write().pop_front()
    }

    pub async fn dequeue_async(&self) -> Option<QueueMessage> {
        self.dequeue_with_lease_async().await.map(|(m, _)| m)
    }

    pub async fn dequeue_with_lease_async(&self) -> Option<(QueueMessage, Option<String>)> {
        if let Some(ref cf) = self.cloudflare {
            if let Ok(mut msgs) = cf.pull_messages(1, 60_000).await {
                if let Some(pulled) = msgs.pop() {
                    if let Ok(msg) = serde_json::from_value::<QueueMessage>(pulled.body) {
                        return Some((msg, Some(pulled.lease_id)));
                    }
                }
            }
            return None;
        }
        if let Some(ref redis) = self.redis {
            if let Ok(Some(bytes)) = redis.lpop("galxai:dispatch_queue").await {
                if let Ok(msg) = serde_json::from_slice::<QueueMessage>(&bytes) {
                    return Some((msg, None));
                }
            }
            return None;
        }
        self.dequeue().map(|m| (m, None))
    }

    pub async fn ack_async(&self, lease_id: Option<String>) {
        if let (Some(ref cf), Some(lease)) = (&self.cloudflare, lease_id) {
            let _ = cf.ack_messages(&[lease]).await;
        }
    }

    pub async fn notified(&self) {
        self.notify.notified().await;
    }

    pub fn len(&self) -> usize {
        self.items.read().len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.read().is_empty()
    }
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CmsChatSignal {
    Message {
        app_id: String,
        message: crate::domain::types::CmsChatMessage,
    },
    Typing {
        app_id: String,
        thread_id: String,
        sender_role: crate::domain::types::ChatSenderRole,
        is_typing: bool,
    },
    Seen {
        app_id: String,
        thread_id: String,
        viewer_role: crate::domain::types::ChatSenderRole,
    },
    Status {
        app_id: String,
        thread_id: String,
        status: String,
    },
    Csat {
        app_id: String,
        thread_id: String,
        rating: u8,
        comment: Option<String>,
    },
    Presence {
        app_id: String,
        online: bool,
    },
}

impl CmsChatSignal {
    pub fn app_id(&self) -> &str {
        match self {
            Self::Message { app_id, .. }
            | Self::Typing { app_id, .. }
            | Self::Seen { app_id, .. }
            | Self::Status { app_id, .. }
            | Self::Csat { app_id, .. }
            | Self::Presence { app_id, .. } => app_id,
        }
    }

    pub fn thread_id(&self) -> Option<&str> {
        match self {
            Self::Message { message, .. } => Some(&message.thread_id),
            Self::Typing { thread_id, .. }
            | Self::Seen { thread_id, .. }
            | Self::Status { thread_id, .. }
            | Self::Csat { thread_id, .. } => Some(thread_id),
            Self::Presence { .. } => None,
        }
    }
}
