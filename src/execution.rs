// [LAYER: CORE]
// @sovereign-ignore SPI-203
use chrono::Utc;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use tokio::sync::broadcast;

use crate::core::joyride::{
    ExecutionIdentityV1, FlightJoinResult, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability,
    JoyRideEngine, JoyRideInvalidationReason, JoyRideSafetyClassification, JoyRideSetMetadata,
    SingleFlightCoordinator, TokenCompressionService,
};
use crate::domain::{
    ExecutionRun, FabricError, ICmsBridge, ICmsOpsBridge, InfrastructureEfficiencyMetrics,
    NormalizedResult, ProviderKind, RunEvent, RunStatus, RunSubmissionRequest,
    RunSubmissionResponse,
};
use crate::federation::{FederationRouter, ShardRegistry};
use crate::infrastructure::{CloudflareQueueClient, RedisBus};
use crate::ledger::D1Ledger;
use crate::plumbing::sync::SharedState;
use crate::providers::{ProviderAdapterRegistry, ProviderRequest, ProviderStreamChunk};
use crate::storage::R2ObjectStore;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct QueueMessage {
    pub tenant_id: String,
    pub run_id: String,
}

type RunChannelKey = (String, String);
type ChannelMap = HashMap<RunChannelKey, broadcast::Sender<RunEvent>>;
type SequenceMap = HashMap<RunChannelKey, u64>;

/// Durable Object Stream Hub managing active subscriber channels and event replay from R2.
#[derive(Clone, Default)]
pub struct StreamHubDO {
    channels: SharedState<ChannelMap>,
    sequences: SharedState<SequenceMap>,
    redis: Option<Arc<RedisBus>>,
    cf_publish_url: Option<String>,
    cf_publish_tx: Arc<
        std::sync::Mutex<Option<tokio::sync::mpsc::UnboundedSender<(String, String, RunEvent)>>>,
    >,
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
            cf_publish_url: None,
            cf_publish_tx: Arc::new(std::sync::Mutex::new(None)),
        }
    }

    pub fn with_cloudflare_publish_url(url: impl Into<String>) -> Self {
        Self {
            channels: SharedState::default(),
            sequences: SharedState::default(),
            redis: None,
            cf_publish_url: Some(url.into().trim_end_matches('/').to_string()),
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
                    let client = reqwest::Client::new();
                    let secret = std::env::var("GALXAI_INTERNAL_SECRET")
                        .ok()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    handle.spawn(async move {
                        while let Some((tid, rid, ev)) = rx.recv().await {
                            let target = format!("{base}/{tid}/{rid}/publish");
                            let mut req = client
                                .post(&target)
                                .json(&serde_json::json!({ "event": ev.event, "data": ev.data }));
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
                let redis = Arc::clone(redis);
                let channel = format!("galxai:stream:{tenant_id}:{run_id}");
                if let Ok(payload) = serde_json::to_vec(&event) {
                    handle.spawn(async move {
                        let _ = redis.publish(&channel, &payload).await;
                    });
                }
            }
        }
    }

    pub fn spawn_redis_subscriber(&self) -> Option<tokio::task::JoinHandle<()>> {
        let redis = self.redis.as_ref()?.clone();
        let hub = self.clone();
        Some(tokio::spawn(async move {
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(String, Vec<u8>)>();
            let redis_reader = Arc::clone(&redis);
            tokio::spawn(async move {
                loop {
                    let _ = redis_reader
                        .psubscribe_loop("galxai:stream:*", tx.clone())
                        .await;
                    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                }
            });
            while let Some((channel, payload)) = rx.recv().await {
                if let Some(rest) = channel.strip_prefix("galxai:stream:") {
                    if let Some((tenant_id, run_id)) = rest.split_once(':') {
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

/// Complete HEAV3NS Federated Inference Fabric Engine combining Control, Execution, Durability,
/// In-Process JoyRide Execution Reuse, and Single-Flight Coordination Planes.
#[derive(Clone)]
pub struct HeavensFabric {
    pub ledger: D1Ledger,
    pub shard_registry: ShardRegistry,
    pub router: FederationRouter,
    pub r2: R2ObjectStore,
    pub stream_hub: StreamHubDO,
    pub queue: DispatchQueue,
    pub providers: ProviderAdapterRegistry,
    pub joyride: Arc<JoyRideEngine>,
    pub efficiency_metrics: SharedState<InfrastructureEfficiencyMetrics>,
    pub single_flight: Arc<SingleFlightCoordinator>,
    pub cms_bridge: Arc<dyn ICmsBridge>,
    pub cms_ops: Arc<dyn ICmsOpsBridge>,
    pub cms_chat_tx: tokio::sync::broadcast::Sender<CmsChatSignal>,
}

impl HeavensFabric {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        ledger: D1Ledger,
        shard_registry: ShardRegistry,
        router: FederationRouter,
        r2: R2ObjectStore,
        stream_hub: StreamHubDO,
        queue: DispatchQueue,
        providers: ProviderAdapterRegistry,
        joyride: Arc<JoyRideEngine>,
        efficiency_metrics: SharedState<InfrastructureEfficiencyMetrics>,
        single_flight: Arc<SingleFlightCoordinator>,
        cms_bridge: Arc<dyn ICmsBridge>,
        cms_ops: Arc<dyn ICmsOpsBridge>,
    ) -> Self {
        let (cms_chat_tx, _) = tokio::sync::broadcast::channel(256);
        Self {
            ledger,
            shard_registry,
            router,
            r2,
            stream_hub,
            queue,
            providers,
            joyride,
            efficiency_metrics,
            single_flight,
            cms_bridge,
            cms_ops,
            cms_chat_tx,
        }
    }

    pub fn broadcast_cms_chat(&self, app_id: &str, message: crate::domain::types::CmsChatMessage) {
        let _ = self.cms_chat_tx.send(CmsChatSignal::Message {
            app_id: app_id.to_string(),
            message,
        });
    }

    pub fn broadcast_cms_chat_signal(&self, signal: CmsChatSignal) {
        let _ = self.cms_chat_tx.send(signal);
    }

    pub fn subscribe_cms_chat(&self) -> tokio::sync::broadcast::Receiver<CmsChatSignal> {
        self.cms_chat_tx.subscribe()
    }

    /// End-to-end submission flow:
    /// 1. Authenticate / verify tenant
    /// 2. Create or retrieve idempotent run
    /// 3. Persist input to R2
    /// 4. Validate & route via FederationRouter + PoolCoordinatorDO to acquire lease on eligible shard
    /// 5. Commit reservation + transactional outbox entry in D1
    /// 6. Flush outbox to DispatchQueue (carrying only run reference)
    pub fn submit_run(
        &self,
        tenant_id: &str,
        idempotency_key: Option<String>,
        req: RunSubmissionRequest,
    ) -> Result<RunSubmissionResponse, FabricError> {
        if req.model.trim().is_empty() {
            return Err(FabricError::BadRequest(
                "model must not be empty".to_string(),
            ));
        }
        if req.input.is_empty() {
            return Err(FabricError::BadRequest(
                "input messages must not be empty".to_string(),
            ));
        }
        if req.input.iter().all(|m| m.content.trim().is_empty()) {
            return Err(FabricError::BadRequest(
                "input message contents must not be entirely empty".to_string(),
            ));
        }

        // Canonical token and payload compression pass
        let (optimized_input, compression_metrics) =
            TokenCompressionService::optimize_chat_messages(&req.input);

        if compression_metrics.bytes_saved > 0 || compression_metrics.tokens_saved > 0 {
            let mut m = self.efficiency_metrics.write();
            m.bytes_reduced_compression += compression_metrics.bytes_saved as u64;
            m.tokens_estimated_saved += compression_metrics.tokens_saved as u64;
        }

        let mut req = req;
        req.input = optimized_input;

        let (run, is_new) = self.ledger.create_or_get_idempotent_run(
            tenant_id,
            idempotency_key,
            req.model.clone(),
            req.provider,
            req.required_capabilities.clone(),
        );

        if !is_new {
            return Ok(Self::build_submission_response(&run));
        }

        if let Err(err) = self.ledger.check_tenant_inference_quota(tenant_id) {
            let _ = self.ledger.transition_run_status(
                tenant_id,
                &run.run_id,
                RunStatus::Rejected,
                Some(err.to_string()),
            );
            return Err(err);
        }

        // Check in-process JoyRide Execution Cache for reusable work results.
        // If a valid matching result is found in memory, satisfy the operation immediately,
        // avoiding repeated pool routing, worker queueing, external provider invocation, and external costs.
        let identity = ExecutionIdentityV1::from_submission(tenant_id, &req);
        let work_key = identity.compute_cache_key();

        if let Some(cached_val) = self.joyride.get_for_tenant(tenant_id, &work_key.key, None) {
            if let Ok(cached_res) = serde_json::from_value::<NormalizedResult>(cached_val) {
                // Fail closed: only reuse if execution is pure and free of side effects
                if ExecutionIdentityV1::is_result_safe_for_reuse(&cached_res) {
                    // Store input payload in R2 for auditability
                    let _ = self.r2.store_input(tenant_id, &run.run_id, &req.input);

                    let mut run_res = cached_res.clone();
                    run_res.run_id = run.run_id.clone();
                    run_res.completed_at = Utc::now();

                    let mut segment_keys = Vec::new();

                    // Emit and store run.started event
                    let started_ev = RunEvent {
                        id: self.stream_hub.next_sequence(tenant_id, &run.run_id),
                        event: "run.started".to_string(),
                        data: serde_json::json!({ "run_id": run.run_id }),
                        created_at: Utc::now(),
                    };
                    segment_keys.push(self.r2.store_event_segment(
                        tenant_id,
                        &run.run_id,
                        &started_ev,
                    )?);
                    self.stream_hub.publish(tenant_id, &run.run_id, started_ev);

                    // Emit and store response.delta event containing cached response text
                    if !run_res.output_text.is_empty() {
                        let delta_ev = RunEvent {
                            id: self.stream_hub.next_sequence(tenant_id, &run.run_id),
                            event: "response.delta".to_string(),
                            data: serde_json::json!({ "text": run_res.output_text }),
                            created_at: Utc::now(),
                        };
                        segment_keys.push(self.r2.store_event_segment(
                            tenant_id,
                            &run.run_id,
                            &delta_ev,
                        )?);
                        self.stream_hub.publish(tenant_id, &run.run_id, delta_ev);
                    }

                    // Emit and store run.completed event
                    let completed_ev = RunEvent {
                        id: self.stream_hub.next_sequence(tenant_id, &run.run_id),
                        event: "run.completed".to_string(),
                        data: serde_json::json!({
                            "result_url": format!("/v1/runs/{}/result", run.run_id),
                            "reused_from_cache": true,
                        }),
                        created_at: Utc::now(),
                    };
                    segment_keys.push(self.r2.store_event_segment(
                        tenant_id,
                        &run.run_id,
                        &completed_ev,
                    )?);
                    self.stream_hub
                        .publish(tenant_id, &run.run_id, completed_ev);
                    self.stream_hub.close_run(tenant_id, &run.run_id);

                    let manifest = self.r2.store_result_and_manifest(
                        tenant_id,
                        &run.run_id,
                        run_res.provider,
                        &run_res.model,
                        &run_res,
                        segment_keys,
                        run_res.usage.clone(),
                        RunStatus::Succeeded,
                    )?;

                    let manifest_key = R2ObjectStore::manifest_key(tenant_id, &run.run_id);
                    self.ledger.transition_run_status(
                        tenant_id,
                        &run.run_id,
                        RunStatus::Validating,
                        None,
                    )?;
                    self.ledger.transition_run_status(
                        tenant_id,
                        &run.run_id,
                        RunStatus::Routing,
                        None,
                    )?;
                    self.ledger.transition_run_status(
                        tenant_id,
                        &run.run_id,
                        RunStatus::Reserved,
                        None,
                    )?;
                    self.ledger.transition_run_status(
                        tenant_id,
                        &run.run_id,
                        RunStatus::Dispatched,
                        None,
                    )?;
                    self.ledger.transition_run_status(
                        tenant_id,
                        &run.run_id,
                        RunStatus::Finalizing,
                        None,
                    )?;
                    let settled_run = self.ledger.commit_terminal_success(
                        tenant_id,
                        &run.run_id,
                        manifest_key,
                        manifest.usage,
                    )?;

                    // Record economic and infrastructure efficiency attribution
                    let output_bytes = run_res.output_text.len();
                    let prompt_tokens = run_res.usage.prompt_tokens as u64;
                    let completion_tokens = run_res.usage.completion_tokens as u64;
                    let total_tokens = prompt_tokens + completion_tokens;
                    let saved_cents = Self::calculate_estimated_cost_cents(
                        &req.model,
                        prompt_tokens,
                        completion_tokens,
                    );

                    {
                        let mut m = self.efficiency_metrics.write();
                        m.operations_avoided += 1;
                        m.bytes_served_from_memory += output_bytes as u64;
                        m.bytes_avoided_through_reuse += output_bytes as u64;
                        m.tokens_saved += total_tokens;
                        m.estimated_cost_cents_avoided += saved_cents;
                        m.measured_latency_avoided_ms += 250;
                    }

                    return Ok(Self::build_submission_response(&settled_run));
                }
            }
        }

        // Transition CREATED -> VALIDATING
        self.ledger
            .transition_run_status(tenant_id, &run.run_id, RunStatus::Validating, None)?;

        // Store input payload in R2
        self.r2.store_input(tenant_id, &run.run_id, &req.input)?;

        // Transition VALIDATING -> ROUTING
        self.ledger
            .transition_run_status(tenant_id, &run.run_id, RunStatus::Routing, None)?;

        // Request shard reservation from FederationRouter & PoolCoordinatorDO
        let route_result = self.router.route_and_reserve(
            tenant_id,
            &run.run_id,
            req.pool_id.as_deref(),
            &req.model,
            req.provider,
            &req.required_capabilities,
        );

        let (pool, lease, shard) = match route_result {
            Ok(tuple) => tuple,
            Err(FabricError::UnsupportedCapability {
                model,
                capabilities,
            }) => {
                let _ = self.ledger.transition_run_status(
                    tenant_id,
                    &run.run_id,
                    RunStatus::Rejected,
                    Some(format!("unsupported capability for model {model}")),
                );
                return Err(FabricError::UnsupportedCapability {
                    model,
                    capabilities,
                });
            }
            Err(FabricError::NoAvailableCapacity { pool_id }) => {
                let _ = self.ledger.transition_run_status(
                    tenant_id,
                    &run.run_id,
                    RunStatus::Unavailable,
                    Some(format!("no capacity in pool {pool_id}")),
                );
                return Err(FabricError::NoAvailableCapacity { pool_id });
            }
            Err(e) => {
                let _ = self.ledger.transition_run_status(
                    tenant_id,
                    &run.run_id,
                    RunStatus::Rejected,
                    Some(e.to_string()),
                );
                return Err(e);
            }
        };

        if let Err(err) = self
            .ledger
            .check_shard_inference_quota(tenant_id, &shard.shard_id)
        {
            let coord = self
                .router
                .get_or_create_coordinator(tenant_id, &pool.pool_id);
            let _ = coord.release_lease(tenant_id, &lease.lease_id);
            let _ = self.ledger.transition_run_status(
                tenant_id,
                &run.run_id,
                RunStatus::Rejected,
                Some(err.to_string()),
            );
            return Err(err);
        }

        // Commit reservation and transactional outbox intent
        let (_, outbox_entry) = self.ledger.commit_reservation_and_outbox(
            tenant_id,
            &run.run_id,
            &pool.pool_id,
            &shard.shard_id,
            &lease.lease_id,
            shard.provider,
        )?;

        // Claim outbox entry before enqueuing so concurrent flush_pending_outbox cannot double-enqueue
        let updated_run =
            match self
                .ledger
                .mark_outbox_dispatched(tenant_id, &run.run_id, &outbox_entry.entry_id)
            {
                Ok(r) => {
                    self.queue.enqueue(QueueMessage {
                        tenant_id: tenant_id.to_string(),
                        run_id: run.run_id.clone(),
                    });
                    r
                }
                Err(FabricError::DuplicateExecutionClaim { .. }) => {
                    self.ledger.get_run_for_tenant(tenant_id, &run.run_id)?
                }
                Err(e) => return Err(e),
            };

        Ok(Self::build_submission_response(&updated_run))
    }

    /// Flushes any uncommitted transactional outbox entries into the dispatch queue
    /// (for recovery if a worker crashed between DB commit and queue enqueue).
    pub fn flush_pending_outbox(&self) -> Result<usize, FabricError> {
        let pending = self.ledger.pending_outbox_entries();
        let mut count = 0;
        for entry in pending {
            if self
                .ledger
                .mark_outbox_dispatched(&entry.tenant_id, &entry.run_id, &entry.entry_id)
                .is_ok()
            {
                self.queue.enqueue(QueueMessage {
                    tenant_id: entry.tenant_id.clone(),
                    run_id: entry.run_id.clone(),
                });
                count += 1;
            }
        }
        Ok(count)
    }

    /// Processes the next message on the queue using the Runner Worker logic.
    pub fn process_next_queue_item(&self) -> Result<Option<ExecutionRun>, FabricError> {
        if let Some(msg) = self.queue.dequeue() {
            let run = self.execute_queued_run(&msg.tenant_id, &msg.run_id)?;
            Ok(Some(run))
        } else {
            Ok(None)
        }
    }

    pub(crate) fn handle_provider_call_error(
        &self,
        tenant_id: &str,
        run_id: &str,
        pool_id: &str,
        shard_id: &str,
        lease_id: &str,
        err: FabricError,
    ) -> FabricError {
        let coord = self.router.get_or_create_coordinator(tenant_id, pool_id);
        let _ = coord.release_lease(tenant_id, lease_id);

        match &err {
            FabricError::ProviderError {
                message,
                rate_limited,
                timeout,
                ..
            } => {
                if *rate_limited {
                    let _ = coord.report_shard_rate_limit(tenant_id, shard_id, 60, message, false);
                    let _ = self.ledger.transition_run_status(
                        tenant_id,
                        run_id,
                        RunStatus::Failed,
                        Some(format!("rate limited: {message}")),
                    );
                } else if *timeout {
                    // Crucial GALX execution-authority requirement:
                    // If a provider times out after potentially accepting a request, the run becomes UNKNOWN
                    // until reconciled. We do NOT blindly submit the same paid inference request again.
                    let _ = self.ledger.transition_run_status(
                        tenant_id,
                        run_id,
                        RunStatus::Unknown,
                        Some(format!(
                            "provider timeout (awaiting reconciliation): {message}"
                        )),
                    );
                } else {
                    let _ = self.ledger.transition_run_status(
                        tenant_id,
                        run_id,
                        RunStatus::Failed,
                        Some(message.clone()),
                    );
                }
            }
            other => {
                let _ = self.ledger.transition_run_status(
                    tenant_id,
                    run_id,
                    RunStatus::Failed,
                    Some(other.to_string()),
                );
            }
        }
        err
    }

    fn execute_provider_call(
        &self,
        tenant_id: &str,
        run_id: &str,
        pool_id: &str,
        shard_id: &str,
        lease_id: &str,
        provider_req: &ProviderRequest,
    ) -> Result<crate::providers::ProviderExecutionOutcome, FabricError> {
        self.providers.execute(provider_req).map_err(|err| {
            self.handle_provider_call_error(tenant_id, run_id, pool_id, shard_id, lease_id, err)
        })
    }

    /// Runner Worker execution of a queued run reference (`tenant_id`, `run_id`).
    /// Protects against duplicate queue delivery via `claim_execution`.
    /// If provider times out after potentially accepting the request, transitions to `UNKNOWN`
    /// without retrying paid inference!
    pub fn execute_queued_run(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<ExecutionRun, FabricError> {
        // 1. Claim execution atomically
        let (run, _attempt_id) = self.ledger.claim_execution(tenant_id, run_id)?;
        let pool_id = run.pool_id.clone().ok_or_else(|| {
            FabricError::BadRequest("missing pool_id on reserved run".to_string())
        })?;
        let shard_id = run.shard_id.clone().ok_or_else(|| {
            FabricError::BadRequest("missing shard_id on reserved run".to_string())
        })?;
        let lease_id = run.lease_id.clone().ok_or_else(|| {
            FabricError::BadRequest("missing lease_id on reserved run".to_string())
        })?;
        let provider = run.provider.unwrap_or(ProviderKind::OpenAI);

        // 2. Fetch input from R2 and decrypt tenant credential
        let input = self.r2.load_input(tenant_id, run_id)?;
        let api_key = match self
            .shard_registry
            .decrypt_authorized_credential(tenant_id, &shard_id)
        {
            Ok(k) => k,
            Err(e) => {
                let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
                let _ = coord.release_lease(tenant_id, &lease_id);
                let _ = self.ledger.transition_run_status(
                    tenant_id,
                    run_id,
                    RunStatus::Failed,
                    Some(e.to_string()),
                );
                return Err(e);
            }
        };

        // 3. Emit `run.started` event to R2 and StreamHub
        let mut segment_keys = Vec::new();
        let started_ev = RunEvent {
            id: self.stream_hub.next_sequence(tenant_id, run_id),
            event: "run.started".to_string(),
            data: serde_json::json!({ "run_id": run_id }),
            created_at: Utc::now(),
        };
        segment_keys.push(
            self.r2
                .store_event_segment(tenant_id, run_id, &started_ev)?,
        );
        self.stream_hub.publish(tenant_id, run_id, started_ev);

        // 4. Canonical Execution Identity and Pre-Execution Reuse Check
        let req_for_id = RunSubmissionRequest {
            model: run.model.clone(),
            provider: run.provider,
            pool_id: run.pool_id.clone(),
            required_capabilities: run.required_capabilities.clone(),
            input: input.clone(),
            stream: true,
        };
        let identity = ExecutionIdentityV1::from_submission(tenant_id, &req_for_id);
        let work_key = identity.compute_cache_key();

        // 4a. Check if another run completed while this one was queued
        if let Some(cached_val) = self.joyride.get_for_tenant(tenant_id, &work_key.key, None) {
            if let Ok(cached_res) = serde_json::from_value::<NormalizedResult>(cached_val) {
                if ExecutionIdentityV1::is_result_safe_for_reuse(&cached_res) {
                    let mut run_res = cached_res.clone();
                    run_res.run_id = run_id.to_string();
                    run_res.completed_at = Utc::now();

                    if !run_res.output_text.is_empty() {
                        let delta_ev = RunEvent {
                            id: self.stream_hub.next_sequence(tenant_id, run_id),
                            event: "response.delta".to_string(),
                            data: serde_json::json!({ "text": run_res.output_text }),
                            created_at: Utc::now(),
                        };
                        segment_keys
                            .push(self.r2.store_event_segment(tenant_id, run_id, &delta_ev)?);
                        self.stream_hub.publish(tenant_id, run_id, delta_ev);
                    }

                    let completed_ev = RunEvent {
                        id: self.stream_hub.next_sequence(tenant_id, run_id),
                        event: "run.completed".to_string(),
                        data: serde_json::json!({
                            "result_url": format!("/v1/runs/{run_id}/result"),
                            "reused_from_cache": true,
                        }),
                        created_at: Utc::now(),
                    };
                    segment_keys.push(self.r2.store_event_segment(
                        tenant_id,
                        run_id,
                        &completed_ev,
                    )?);

                    let manifest = self.r2.store_result_and_manifest(
                        tenant_id,
                        run_id,
                        run_res.provider,
                        &run_res.model,
                        &run_res,
                        segment_keys,
                        run_res.usage.clone(),
                        RunStatus::Succeeded,
                    )?;
                    let manifest_key = R2ObjectStore::manifest_key(tenant_id, run_id);
                    let settled_run = self.ledger.commit_terminal_success(
                        tenant_id,
                        run_id,
                        manifest_key,
                        manifest.usage,
                    )?;
                    let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
                    let _ = coord.release_lease(tenant_id, &lease_id);
                    self.stream_hub.publish(tenant_id, run_id, completed_ev);
                    self.stream_hub.close_run(tenant_id, run_id);

                    let output_bytes = run_res.output_text.len();
                    let prompt_tokens = run_res.usage.prompt_tokens as u64;
                    let completion_tokens = run_res.usage.completion_tokens as u64;
                    let total_tokens = prompt_tokens + completion_tokens;
                    let saved_cents = Self::calculate_estimated_cost_cents(
                        &run.model,
                        prompt_tokens,
                        completion_tokens,
                    );

                    {
                        let mut m = self.efficiency_metrics.write();
                        m.operations_avoided += 1;
                        m.bytes_served_from_memory += output_bytes as u64;
                        m.bytes_avoided_through_reuse += output_bytes as u64;
                        m.tokens_saved += total_tokens;
                        m.estimated_cost_cents_avoided += saved_cents;
                        m.measured_latency_avoided_ms += 250;
                    }

                    return Ok(settled_run);
                }
            }
        }

        // 4b. Single-Flight Execution Coordination
        let provider_req = ProviderRequest {
            provider,
            model: run.model.clone(),
            api_key,
            input: input.clone(),
            stream: true,
        };

        let flight_join = self.single_flight.enter_or_wait(
            tenant_id,
            &work_key.key,
            run_id,
            std::time::Duration::from_secs(15),
        );

        let (outcome, leader_guard) = match flight_join {
            FlightJoinResult::WaitSuccess(coalesced_res) => {
                let mut run_res = coalesced_res.clone();
                run_res.run_id = run_id.to_string();
                run_res.completed_at = Utc::now();

                if !run_res.output_text.is_empty() {
                    let delta_ev = RunEvent {
                        id: self.stream_hub.next_sequence(tenant_id, run_id),
                        event: "response.delta".to_string(),
                        data: serde_json::json!({ "text": run_res.output_text }),
                        created_at: Utc::now(),
                    };
                    segment_keys.push(self.r2.store_event_segment(tenant_id, run_id, &delta_ev)?);
                    self.stream_hub.publish(tenant_id, run_id, delta_ev);
                }

                let completed_ev = RunEvent {
                    id: self.stream_hub.next_sequence(tenant_id, run_id),
                    event: "run.completed".to_string(),
                    data: serde_json::json!({
                        "result_url": format!("/v1/runs/{run_id}/result"),
                        "single_flight_coalesced": true,
                    }),
                    created_at: Utc::now(),
                };
                segment_keys.push(
                    self.r2
                        .store_event_segment(tenant_id, run_id, &completed_ev)?,
                );

                let manifest = self.r2.store_result_and_manifest(
                    tenant_id,
                    run_id,
                    run_res.provider,
                    &run_res.model,
                    &run_res,
                    segment_keys,
                    run_res.usage.clone(),
                    RunStatus::Succeeded,
                )?;
                let manifest_key = R2ObjectStore::manifest_key(tenant_id, run_id);
                let settled_run = self.ledger.commit_terminal_success(
                    tenant_id,
                    run_id,
                    manifest_key,
                    manifest.usage,
                )?;
                let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
                let _ = coord.release_lease(tenant_id, &lease_id);
                self.stream_hub.publish(tenant_id, run_id, completed_ev);
                self.stream_hub.close_run(tenant_id, run_id);

                let output_bytes = run_res.output_text.len();
                let prompt_tokens = run_res.usage.prompt_tokens as u64;
                let completion_tokens = run_res.usage.completion_tokens as u64;
                let total_tokens = prompt_tokens + completion_tokens;
                let saved_cents = Self::calculate_estimated_cost_cents(
                    &run.model,
                    prompt_tokens,
                    completion_tokens,
                );

                {
                    let mut m = self.efficiency_metrics.write();
                    m.operations_avoided += 1;
                    m.single_flight_coalesced += 1;
                    m.bytes_served_from_memory += output_bytes as u64;
                    m.bytes_avoided_through_reuse += output_bytes as u64;
                    m.tokens_saved += total_tokens;
                    m.estimated_cost_cents_avoided += saved_cents;
                    m.measured_latency_avoided_ms += 250;
                }

                return Ok(settled_run);
            }
            FlightJoinResult::Leader(mut guard) => {
                let out = match self.execute_provider_call(
                    tenant_id,
                    run_id,
                    &pool_id,
                    &shard_id,
                    &lease_id,
                    &provider_req,
                ) {
                    Ok(o) => o,
                    Err(e) => {
                        self.single_flight
                            .fail_leader(tenant_id, &work_key.key, run_id, e.clone());
                        guard.mark_completed();
                        return Err(e);
                    }
                };
                (out, Some(guard))
            }
            FlightJoinResult::BypassOrFailed(Some(FabricError::ProviderError {
                provider,
                message,
                rate_limited,
                timeout,
            })) => {
                let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
                let _ = coord.release_lease(tenant_id, &lease_id);
                if timeout {
                    let _ = self.ledger.transition_run_status(
                        tenant_id,
                        run_id,
                        RunStatus::Unknown,
                        Some(format!("single-flight leader provider timeout (awaiting reconciliation): {message}")),
                    );
                } else {
                    let _ = self.ledger.transition_run_status(
                        tenant_id,
                        run_id,
                        RunStatus::Failed,
                        Some(format!("single-flight leader provider failure: {message}")),
                    );
                }
                return Err(FabricError::ProviderError {
                    provider,
                    message,
                    rate_limited,
                    timeout,
                });
            }
            FlightJoinResult::BypassOrFailed(Some(other_err)) => {
                let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
                let _ = coord.release_lease(tenant_id, &lease_id);
                let _ = self.ledger.transition_run_status(
                    tenant_id,
                    run_id,
                    RunStatus::Failed,
                    Some(format!("single-flight leader failed: {other_err}")),
                );
                return Err(other_err);
            }
            FlightJoinResult::BypassOrFailed(None) => {
                {
                    let mut m = self.efficiency_metrics.write();
                    m.single_flight_bypassed += 1;
                }
                let out = self.execute_provider_call(
                    tenant_id,
                    run_id,
                    &pool_id,
                    &shard_id,
                    &lease_id,
                    &provider_req,
                )?;
                (out, None)
            }
        };

        // 5. Persist and stream incremental delta events
        for chunk in &outcome.chunks {
            let ev = match chunk {
                ProviderStreamChunk::DeltaText(text) => RunEvent {
                    id: self.stream_hub.next_sequence(tenant_id, run_id),
                    event: "response.delta".to_string(),
                    data: serde_json::json!({ "text": text }),
                    created_at: Utc::now(),
                },
                ProviderStreamChunk::ToolCall(tc) => RunEvent {
                    id: self.stream_hub.next_sequence(tenant_id, run_id),
                    event: "response.tool_call".to_string(),
                    data: tc.clone(),
                    created_at: Utc::now(),
                },
            };
            segment_keys.push(self.r2.store_event_segment(tenant_id, run_id, &ev)?);
            self.stream_hub.publish(tenant_id, run_id, ev);
        }

        // 6. Emit `run.completed` event
        let completed_ev = RunEvent {
            id: self.stream_hub.next_sequence(tenant_id, run_id),
            event: "run.completed".to_string(),
            data: serde_json::json!({
                "result_url": format!("/v1/runs/{run_id}/result")
            }),
            created_at: Utc::now(),
        };
        segment_keys.push(
            self.r2
                .store_event_segment(tenant_id, run_id, &completed_ev)?,
        );

        // 7. Store final result & manifest in R2
        let normalized_result = NormalizedResult {
            run_id: run_id.to_string(),
            tenant_id: tenant_id.to_string(),
            provider,
            model: run.model.clone(),
            shard_id: shard_id.clone(),
            output_text: outcome.full_text,
            tool_calls: outcome.tool_calls,
            usage: outcome.usage.clone(),
            completed_at: Utc::now(),
        };

        let manifest = self.r2.store_result_and_manifest(
            tenant_id,
            run_id,
            provider,
            &run.model,
            &normalized_result,
            segment_keys,
            outcome.usage.clone(),
            RunStatus::Succeeded,
        )?;

        // 8. Commit terminal outcome & usage attribution in D1
        let manifest_key = R2ObjectStore::manifest_key(tenant_id, run_id);
        let settled_run =
            self.ledger
                .commit_terminal_success(tenant_id, run_id, manifest_key, manifest.usage)?;

        // 9. Release reservation lease in PoolCoordinatorDO
        let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
        coord.release_lease(tenant_id, &lease_id)?;

        // 10. Publish completion event to live subscribers and evict StreamHub channel
        self.stream_hub.publish(tenant_id, run_id, completed_ev);
        self.stream_hub.close_run(tenant_id, run_id);

        // 11. Record external operation execution in infrastructure efficiency metrics
        {
            let mut m = self.efficiency_metrics.write();
            m.operations_executed += 1;
            m.bytes_transferred_external += normalized_result.output_text.len() as u64;
            m.tokens_consumed += normalized_result.usage.total_tokens as u64;
        }

        // 12. Admit normalized result into JoyRide if safe for reuse, then complete single-flight
        if ExecutionIdentityV1::is_result_safe_for_reuse(&normalized_result) {
            if let Ok(val) = serde_json::to_value(&normalized_result) {
                let meta = JoyRideSetMetadata {
                    cache_kind: JoyRideCacheKind::HotExecution,
                    scope: JoyRideCacheScope::task(tenant_id),
                    owner_task_id: tenant_id.to_string(),
                    ttl_ms: 120_000,
                    estimated_bytes: None,
                    fingerprint: work_key.fingerprint.clone(),
                    workspace_fingerprint: String::new(),
                    approval_boundary_id: String::new(),
                    durability: JoyRideDurability::MemoryOnly,
                    invalidation_reasons: vec![JoyRideInvalidationReason::TtlExpired],
                    cleanup_handler: None,
                    admission_reason: "canonical_execution_result_reuse".to_string(),
                    safety_classification: JoyRideSafetyClassification::Workspace,
                    generation: 1,
                    dependency_fingerprint: None,
                    lockfile_fingerprint: None,
                    git_head: None,
                    environment_fingerprint: None,
                    runtime_version: None,
                    tool_version: None,
                    relevant_file_hashes: None,
                };
                let _ = self.joyride.set(&work_key.key, val, meta);
            }
            self.single_flight.complete_leader(
                tenant_id,
                &work_key.key,
                run_id,
                &normalized_result,
            );
        } else {
            // Execution unsafe for reuse (e.g. side-effecting tool calls or empty output).
            // Notify waiting requests to bypass and execute independently using their reserved leases!
            self.single_flight
                .bypass_leader(tenant_id, &work_key.key, run_id);
        }
        if let Some(mut g) = leader_guard {
            g.mark_completed();
        }

        Ok(settled_run)
    }

    /// Recovers durable runs after a runner crash or restart:
    /// - Flushes any uncommitted transactional outbox entries.
    /// - For runs in `Reserved` or `Dispatched` that have NOT yet been claimed by a runner
    ///   (`attempt_id.is_none()`), ensures they are in `Dispatched` and re-enqueued if missing from the queue.
    /// - For runs in `Streaming` (or `Dispatched`/`Reserved` with `attempt_id.is_some()`),
    ///   inspects R2:
    ///   * If `result.json` was already persisted before the crash, recovers and settles the run as `Succeeded`
    ///     (releasing its pool reservation lease).
    ///   * Otherwise, transitions the run to `Unknown` and releases its pool reservation lease so we never
    ///     blindly re-submit a paid provider inference request that may have already been accepted upstream.
    pub fn recover_stalled_runs(&self) -> Result<Vec<ExecutionRun>, FabricError> {
        let _ = self.flush_pending_outbox()?;
        let non_terminal = self.ledger.list_non_terminal_runs();
        let mut recovered = Vec::new();

        for run in non_terminal {
            let tenant_id = &run.tenant_id;
            let run_id = &run.run_id;

            match run.status {
                RunStatus::Reserved | RunStatus::Dispatched if run.attempt_id.is_none() => {
                    if let Some(dispatched_run) =
                        self.ledger.ensure_dispatched_unclaimed(tenant_id, run_id)?
                    {
                        let already_queued = self
                            .queue
                            .items
                            .read()
                            .iter()
                            .any(|m| m.tenant_id == *tenant_id && m.run_id == *run_id);
                        if !already_queued {
                            self.queue.enqueue(QueueMessage {
                                tenant_id: tenant_id.clone(),
                                run_id: run_id.clone(),
                            });
                        }
                        recovered.push(dispatched_run);
                    }
                }
                RunStatus::Streaming | RunStatus::Dispatched | RunStatus::Reserved => {
                    if let (Some(pool_id), Some(lease_id)) = (&run.pool_id, &run.lease_id) {
                        let coord = self.router.get_or_create_coordinator(tenant_id, pool_id);
                        let _ = coord.release_lease(tenant_id, lease_id);
                    }

                    if let Ok(persisted_res) = self.r2.load_result(tenant_id, run_id) {
                        let existing_events =
                            self.r2.list_event_segments(tenant_id, run_id, None)?;
                        let seg_keys: Vec<String> = existing_events
                            .iter()
                            .map(|e| R2ObjectStore::event_segment_key(tenant_id, run_id, e.id))
                            .collect();
                        let manifest = self.r2.store_result_and_manifest(
                            tenant_id,
                            run_id,
                            persisted_res.provider,
                            &persisted_res.model,
                            &persisted_res,
                            seg_keys,
                            persisted_res.usage.clone(),
                            RunStatus::Succeeded,
                        )?;
                        let manifest_key = R2ObjectStore::manifest_key(tenant_id, run_id);
                        let settled = self.ledger.commit_terminal_success(
                            tenant_id,
                            run_id,
                            manifest_key,
                            manifest.usage,
                        )?;
                        self.stream_hub.close_run(tenant_id, run_id);
                        recovered.push(settled);
                    } else {
                        let unknown_run = self.ledger.transition_run_status(
                            tenant_id,
                            run_id,
                            RunStatus::Unknown,
                            Some(
                                "runner restarted during in-flight execution; awaiting reconciliation"
                                    .to_string(),
                            ),
                        )?;
                        self.stream_hub.close_run(tenant_id, run_id);
                        recovered.push(unknown_run);
                    }
                }
                _ => {}
            }
        }

        Ok(recovered)
    }

    /// Reconcile an `UNKNOWN` run (e.g. after runner restart or provider timeout inspection).
    pub fn reconcile_unknown_run(
        &self,
        tenant_id: &str,
        run_id: &str,
        recovered_result: Option<NormalizedResult>,
    ) -> Result<ExecutionRun, FabricError> {
        let run = self.ledger.get_run_for_tenant(tenant_id, run_id)?;

        // 1. Validate recovered result boundaries prior to state mutation
        if let Some(ref res) = recovered_result {
            if res.tenant_id != tenant_id {
                return Err(FabricError::CrossTenantAccess {
                    expected: tenant_id.to_string(),
                    actual: res.tenant_id.clone(),
                });
            }
            if res.run_id != run_id {
                return Err(FabricError::BadRequest(format!(
                    "recovered result run_id '{}' does not match run '{}'",
                    res.run_id, run_id
                )));
            }
            if run.model != res.model {
                return Err(FabricError::BadRequest(format!(
                    "recovered result model '{}' does not match run model '{}'",
                    res.model, run.model
                )));
            }
        }

        // 2. Idempotent Settlement: already settled terminal runs cannot be mutated
        if run.status == RunStatus::Succeeded || run.status == RunStatus::Delivered {
            return Ok(run);
        }
        if run.status == RunStatus::Failed {
            if recovered_result.is_some() {
                // Late provider response cannot overwrite an authoritative terminal failure
                return Err(FabricError::InvalidStateTransition {
                    from: RunStatus::Failed,
                    to: RunStatus::Reconciling,
                });
            }
            return Ok(run);
        }

        if run.status != RunStatus::Unknown {
            return Err(FabricError::InvalidStateTransition {
                from: run.status,
                to: RunStatus::Reconciling,
            });
        }

        // 3. Transition to Reconciling
        self.ledger
            .transition_run_status(tenant_id, run_id, RunStatus::Reconciling, None)?;

        if let Some(res) = recovered_result {
            let existing_events = match self.r2.list_event_segments(tenant_id, run_id, None) {
                Ok(evs) => evs,
                Err(e) => {
                    let _ = self.ledger.transition_run_status(
                        tenant_id,
                        run_id,
                        RunStatus::Unknown,
                        Some(format!("reconciliation list events failure: {e}")),
                    );
                    return Err(e);
                }
            };
            let seg_keys: Vec<String> = existing_events
                .iter()
                .map(|e| R2ObjectStore::event_segment_key(tenant_id, run_id, e.id))
                .collect();
            let manifest = match self.r2.store_result_and_manifest(
                tenant_id,
                run_id,
                res.provider,
                &res.model,
                &res,
                seg_keys,
                res.usage.clone(),
                RunStatus::Succeeded,
            ) {
                Ok(m) => m,
                Err(e) => {
                    let _ = self.ledger.transition_run_status(
                        tenant_id,
                        run_id,
                        RunStatus::Unknown,
                        Some(format!("reconciliation storage failure: {e}")),
                    );
                    return Err(e);
                }
            };
            let manifest_key = R2ObjectStore::manifest_key(tenant_id, run_id);
            let settled = match self.ledger.commit_terminal_success(
                tenant_id,
                run_id,
                manifest_key,
                manifest.usage,
            ) {
                Ok(s) => s,
                Err(e) => {
                    let _ = self.ledger.transition_run_status(
                        tenant_id,
                        run_id,
                        RunStatus::Unknown,
                        Some(format!("reconciliation ledger commit failure: {e}")),
                    );
                    return Err(e);
                }
            };

            // If the recovered execution is safe for reuse, admit into JoyRide execution cache
            if ExecutionIdentityV1::is_result_safe_for_reuse(&res) {
                let input_messages = self.r2.load_input(tenant_id, run_id).unwrap_or_default();
                let req_for_id = RunSubmissionRequest {
                    model: res.model.clone(),
                    provider: Some(res.provider),
                    pool_id: run.pool_id.clone(),
                    required_capabilities: run.required_capabilities.clone(),
                    input: input_messages,
                    stream: true,
                };
                let identity = ExecutionIdentityV1::from_submission(tenant_id, &req_for_id);
                let work_key = identity.compute_cache_key();
                if let Ok(val) = serde_json::to_value(&res) {
                    let meta = JoyRideSetMetadata {
                        cache_kind: JoyRideCacheKind::HotExecution,
                        scope: JoyRideCacheScope::task(tenant_id),
                        owner_task_id: tenant_id.to_string(),
                        ttl_ms: 120_000,
                        estimated_bytes: None,
                        fingerprint: work_key.fingerprint.clone(),
                        workspace_fingerprint: String::new(),
                        approval_boundary_id: String::new(),
                        durability: JoyRideDurability::MemoryOnly,
                        invalidation_reasons: vec![JoyRideInvalidationReason::TtlExpired],
                        cleanup_handler: None,
                        admission_reason: "reconciled_execution_result_reuse".to_string(),
                        safety_classification: JoyRideSafetyClassification::Workspace,
                        generation: 1,
                        dependency_fingerprint: None,
                        lockfile_fingerprint: None,
                        git_head: None,
                        environment_fingerprint: None,
                        runtime_version: None,
                        tool_version: None,
                        relevant_file_hashes: None,
                    };
                    let _ = self.joyride.set(&work_key.key, val, meta);
                }
            }

            {
                let mut m = self.efficiency_metrics.write();
                m.storage_operations_avoided += 1;
            }

            Ok(settled)
        } else {
            self.ledger.transition_run_status(
                tenant_id,
                run_id,
                RunStatus::Failed,
                Some("reconciled as failed: provider confirmed no completion".to_string()),
            )
        }
    }

    /// Replay events from R2 starting after `last_event_id` (supports browser disconnect & reconnect).
    pub fn replay_events(
        &self,
        tenant_id: &str,
        run_id: &str,
        last_event_id: Option<u64>,
    ) -> Result<Vec<RunEvent>, FabricError> {
        // Verify tenant ownership of the run first
        let _run = self.ledger.get_run_for_tenant(tenant_id, run_id)?;
        self.r2
            .list_event_segments(tenant_id, run_id, last_event_id)
    }

    /// Retrieve the persisted final result from R2 and mark the run as `DELIVERED` if currently `SUCCEEDED`.
    pub fn retrieve_result(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<NormalizedResult, FabricError> {
        let run = self.ledger.get_run_for_tenant(tenant_id, run_id)?;
        let res = self.r2.load_result(tenant_id, run_id)?;
        if run.status == RunStatus::Succeeded {
            let _ =
                self.ledger
                    .transition_run_status(tenant_id, run_id, RunStatus::Delivered, None);
        }
        Ok(res)
    }

    pub async fn retrieve_result_async(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<NormalizedResult, FabricError> {
        let run = self.ledger.get_run_for_tenant(tenant_id, run_id)?;
        let res = self.r2.load_result_async(tenant_id, run_id).await?;
        if run.status == RunStatus::Succeeded {
            let _ =
                self.ledger
                    .transition_run_status(tenant_id, run_id, RunStatus::Delivered, None);
        }
        Ok(res)
    }

    pub fn calculate_estimated_cost_cents(
        model: &str,
        prompt_tokens: u64,
        completion_tokens: u64,
    ) -> f64 {
        let (prompt_rate_cents_per_1k, comp_rate_cents_per_1k) = match model {
            m if m.contains("gpt-4") => (0.25, 1.00),
            m if m.contains("claude-3-5") || m.contains("sonnet") => (0.30, 1.50),
            _ => (0.15, 0.60),
        };
        (prompt_tokens as f64 / 1000.0) * prompt_rate_cents_per_1k
            + (completion_tokens as f64 / 1000.0) * comp_rate_cents_per_1k
    }

    pub fn efficiency_metrics(&self) -> InfrastructureEfficiencyMetrics {
        self.efficiency_metrics.read().clone()
    }

    pub fn joyride_stats(&self) -> crate::core::joyride::JoyRideCacheStats {
        self.joyride.stats()
    }

    pub fn build_submission_response(run: &ExecutionRun) -> RunSubmissionResponse {
        RunSubmissionResponse {
            run_id: run.run_id.clone(),
            status: "accepted".to_string(),
            run_status: run.status,
            status_url: format!("/v1/runs/{}", run.run_id),
            events_url: format!("/v1/runs/{}/events", run.run_id),
            result_url: format!("/v1/runs/{}/result", run.run_id),
        }
    }
}
