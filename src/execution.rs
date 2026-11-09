// [LAYER: CORE]
use std::collections::{HashMap, VecDeque};
use chrono::Utc;
use tokio::sync::broadcast;

use crate::domain::{
    ExecutionRun, FabricError, NormalizedResult, ProviderKind, RunEvent, RunStatus,
    RunSubmissionRequest, RunSubmissionResponse,
};
use crate::federation::{FederationRouter, ShardRegistry};
use crate::ledger::D1Ledger;
use crate::plumbing::sync::SharedState;
use crate::providers::{ProviderAdapterRegistry, ProviderRequest, ProviderStreamChunk};
use crate::storage::R2ObjectStore;

#[derive(Debug, Clone)]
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
}

impl StreamHubDO {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn next_sequence(&self, tenant_id: &str, run_id: &str) -> u64 {
        let mut guard = self.sequences.write();
        let entry = guard
            .entry((tenant_id.to_string(), run_id.to_string()))
            .or_insert(0);
        *entry += 1;
        *entry
    }

    pub fn publish(&self, tenant_id: &str, run_id: &str, event: RunEvent) {
        let mut guard = self.channels.write();
        let tx = guard
            .entry((tenant_id.to_string(), run_id.to_string()))
            .or_insert_with(|| {
                let (tx, _) = broadcast::channel(128);
                tx
            });
        let _ = tx.send(event);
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
}

impl DispatchQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&self, msg: QueueMessage) {
        self.items.write().push_back(msg);
    }

    pub fn dequeue(&self) -> Option<QueueMessage> {
        self.items.write().pop_front()
    }

    pub fn len(&self) -> usize {
        self.items.read().len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.read().is_empty()
    }
}

/// Complete HEAV3NS Federated Inference Fabric Engine combining Control, Execution, and Durability Planes.
#[derive(Clone)]
pub struct HeavensFabric {
    pub ledger: D1Ledger,
    pub shard_registry: ShardRegistry,
    pub router: FederationRouter,
    pub r2: R2ObjectStore,
    pub stream_hub: StreamHubDO,
    pub queue: DispatchQueue,
    pub providers: ProviderAdapterRegistry,
}

impl HeavensFabric {
    pub fn new(
        ledger: D1Ledger,
        shard_registry: ShardRegistry,
        router: FederationRouter,
        r2: R2ObjectStore,
        stream_hub: StreamHubDO,
        queue: DispatchQueue,
        providers: ProviderAdapterRegistry,
    ) -> Self {
        Self {
            ledger,
            shard_registry,
            router,
            r2,
            stream_hub,
            queue,
            providers,
        }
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
            return Err(FabricError::BadRequest("model must not be empty".to_string()));
        }
        if req.input.is_empty() {
            return Err(FabricError::BadRequest("input messages must not be empty".to_string()));
        }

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
            Err(FabricError::UnsupportedCapability { model, capabilities }) => {
                let _ = self.ledger.transition_run_status(
                    tenant_id,
                    &run.run_id,
                    RunStatus::Rejected,
                    Some(format!("unsupported capability for model {model}")),
                );
                return Err(FabricError::UnsupportedCapability { model, capabilities });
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
        let updated_run = match self.ledger.mark_outbox_dispatched(
            tenant_id,
            &run.run_id,
            &outbox_entry.entry_id,
        ) {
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
        let pool_id = run
            .pool_id
            .clone()
            .ok_or_else(|| FabricError::BadRequest("missing pool_id on reserved run".to_string()))?;
        let shard_id = run
            .shard_id
            .clone()
            .ok_or_else(|| FabricError::BadRequest("missing shard_id on reserved run".to_string()))?;
        let lease_id = run
            .lease_id
            .clone()
            .ok_or_else(|| FabricError::BadRequest("missing lease_id on reserved run".to_string()))?;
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
        segment_keys.push(self.r2.store_event_segment(tenant_id, run_id, &started_ev)?);
        self.stream_hub.publish(tenant_id, run_id, started_ev);

        // 4. Perform inference request via ProviderAdapter
        let provider_req = ProviderRequest {
            provider,
            model: run.model.clone(),
            api_key,
            input,
            stream: true,
        };

        let outcome = match self.providers.execute(&provider_req) {
            Ok(out) => out,
            Err(FabricError::ProviderError {
                provider,
                message,
                rate_limited,
                timeout,
            }) => {
                let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
                let _ = coord.release_lease(tenant_id, &lease_id);

                if rate_limited {
                    let _ = coord.report_shard_rate_limit(
                        tenant_id,
                        &shard_id,
                        60,
                        &message,
                        false,
                    );
                    let _ = self.ledger.transition_run_status(
                        tenant_id,
                        run_id,
                        RunStatus::Failed,
                        Some(format!("rate limited: {message}")),
                    );
                } else if timeout {
                    // Crucial GALX execution-authority requirement:
                    // If a provider times out after potentially accepting a request, the run becomes UNKNOWN
                    // until reconciled. We do NOT blindly submit the same paid inference request again.
                    let _ = self.ledger.transition_run_status(
                        tenant_id,
                        run_id,
                        RunStatus::Unknown,
                        Some(format!("provider timeout (awaiting reconciliation): {message}")),
                    );
                } else {
                    let _ = self.ledger.transition_run_status(
                        tenant_id,
                        run_id,
                        RunStatus::Failed,
                        Some(message.clone()),
                    );
                }

                return Err(FabricError::ProviderError {
                    provider,
                    message,
                    rate_limited,
                    timeout,
                });
            }
            Err(other) => {
                let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
                let _ = coord.release_lease(tenant_id, &lease_id);
                let _ = self.ledger.transition_run_status(
                    tenant_id,
                    run_id,
                    RunStatus::Failed,
                    Some(other.to_string()),
                );
                return Err(other);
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
        segment_keys.push(self.r2.store_event_segment(tenant_id, run_id, &completed_ev)?);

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
        let settled_run = self.ledger.commit_terminal_success(
            tenant_id,
            run_id,
            manifest_key,
            manifest.usage,
        )?;

        // 9. Release reservation lease in PoolCoordinatorDO
        let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
        coord.release_lease(tenant_id, &lease_id)?;

        // 10. Publish completion event to live subscribers and evict StreamHub channel
        self.stream_hub.publish(tenant_id, run_id, completed_ev);
        self.stream_hub.close_run(tenant_id, run_id);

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
                RunStatus::Streaming
                | RunStatus::Dispatched
                | RunStatus::Reserved => {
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
        if run.status != RunStatus::Unknown {
            return Err(FabricError::InvalidStateTransition {
                from: run.status,
                to: RunStatus::Reconciling,
            });
        }
        self.ledger
            .transition_run_status(tenant_id, run_id, RunStatus::Reconciling, None)?;

        if let Some(res) = recovered_result {
            let existing_events = self.r2.list_event_segments(tenant_id, run_id, None)?;
            let seg_keys: Vec<String> = existing_events
                .iter()
                .map(|e| R2ObjectStore::event_segment_key(tenant_id, run_id, e.id))
                .collect();
            let manifest = self.r2.store_result_and_manifest(
                tenant_id,
                run_id,
                res.provider,
                &res.model,
                &res,
                seg_keys,
                res.usage.clone(),
                RunStatus::Succeeded,
            )?;
            let manifest_key = R2ObjectStore::manifest_key(tenant_id, run_id);
            self.ledger
                .commit_terminal_success(tenant_id, run_id, manifest_key, manifest.usage)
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
        self.r2.list_event_segments(tenant_id, run_id, last_event_id)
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
            let _ = self
                .ledger
                .transition_run_status(tenant_id, run_id, RunStatus::Delivered, None);
        }
        Ok(res)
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

