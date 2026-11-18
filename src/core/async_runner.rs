// [LAYER: CORE]
//! Async Execution Runner & Startup Recovery for `HeavensFabric`, bridging `DispatchQueue`,
//! `SingleFlightCoordinator`, `StreamHubDO`, and `HEAV3NS-MICRO`'s async `HttpProvider`.

use chrono::Utc;
use std::sync::{Arc, Mutex};

use crate::core::isolation_guard::ExecutionBoundaryLeaseGuard;
use crate::core::joyride::{
    ExecutionIdentityV1, FlightJoinResult, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability,
    JoyRideInvalidationReason, JoyRideSafetyClassification, JoyRideSetMetadata,
};
use crate::domain::{
    ExecutionRun, FabricError, NormalizedResult, ProviderKind, RunEvent, RunStatus,
    RunSubmissionRequest, APP_ID_FEDERATED_INFERENCE,
};
use crate::execution::{HeavensFabric, QueueMessage};
use crate::providers::{ProviderExecutionOutcome, ProviderRequest, ProviderStreamChunk};
use crate::storage::R2ObjectStore;

impl HeavensFabric {
    /// Recovers persisted state after a process restart:
    /// - Marks interrupted in-flight runs (`Streaming` / `Finalizing`) as `Unknown` (never blindly retried).
    /// - Re-enqueues unclaimed `Reserved` / `Dispatched` runs and flushes pending outbox entries.
    pub fn recover_on_startup(&self) -> usize {
        let mut requeued = self
            .recover_stalled_runs()
            .map(|runs| runs.len())
            .unwrap_or(0);
        let mut seen = std::collections::HashSet::new();
        for (tenant_id, run_id) in self.ledger.recover_inflight_runs() {
            if seen.insert((tenant_id.clone(), run_id.clone()))
                && !self.queue.contains_run(&tenant_id, &run_id)
            {
                let run_meta = self.ledger.get_run_for_tenant(&tenant_id, &run_id).ok();
                self.queue.enqueue(QueueMessage {
                    tenant_id,
                    run_id,
                    application_id: run_meta.as_ref().and_then(|r| r.application_id.clone()),
                    tenant_application_id: run_meta
                        .as_ref()
                        .and_then(|r| r.tenant_application_id.clone()),
                    installation_epoch: run_meta.as_ref().and_then(|r| r.installation_epoch),
                });
                requeued += 1;
            }
        }
        for entry in self.ledger.pending_outbox_entries() {
            if self
                .ledger
                .mark_outbox_dispatched(&entry.tenant_id, &entry.run_id, &entry.entry_id)
                .is_ok()
                && seen.insert((entry.tenant_id.clone(), entry.run_id.clone()))
                && !self.queue.contains_run(&entry.tenant_id, &entry.run_id)
            {
                self.queue.enqueue(QueueMessage {
                    tenant_id: entry.tenant_id,
                    run_id: entry.run_id,
                    application_id: entry.application_id,
                    tenant_application_id: entry.tenant_application_id,
                    installation_epoch: entry.installation_epoch,
                });
                requeued += 1;
            }
        }
        requeued
    }

    /// Async runner worker step: dequeues one item and executes it asynchronously.
    pub async fn process_next_queue_item_async(&self) -> Result<Option<ExecutionRun>, FabricError> {
        if let Some((msg, lease_id)) = self.queue.dequeue_with_lease_async().await {
            match self
                .execute_queued_run_with_epoch_async(
                    &msg.tenant_id,
                    &msg.run_id,
                    None,
                    msg.installation_epoch,
                )
                .await
            {
                Ok(run) => {
                    self.queue.ack_async(lease_id).await;
                    Ok(Some(run))
                }
                Err(err) => {
                    if matches!(
                        err,
                        FabricError::DuplicateExecutionClaim { .. }
                            | FabricError::ProviderError { .. }
                            | FabricError::UnsupportedCapability { .. }
                            | FabricError::QuotaExceeded { .. }
                            | FabricError::CrossTenantAccess { .. }
                            | FabricError::CrossApplicationAccess { .. }
                            | FabricError::BoundaryUnavailable { .. }
                            | FabricError::Forbidden(_)
                            | FabricError::Conflict(_)
                            | FabricError::NotFound(_)
                            | FabricError::ArtifactNotFound { .. }
                            | FabricError::EncryptionError(_)
                            | FabricError::Unauthorized
                            | FabricError::ShardNotFound { .. }
                            | FabricError::RunNotFound(_)
                    ) {
                        self.queue.ack_async(lease_id).await;
                    }
                    Err(err)
                }
            }
        } else {
            Ok(None)
        }
    }

    /// Async execution of a queued run reference (`tenant_id`, `run_id`) with live SSE delta streaming
    /// from `HEAV3NS-MICRO` `HttpProvider` into `StreamHubDO` and `R2ObjectStore`.
    pub async fn execute_queued_run_async(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<ExecutionRun, FabricError> {
        self.execute_queued_run_with_attempt_async(tenant_id, run_id, None)
            .await
    }

    /// Async execution of a queued run reference (`tenant_id`, `run_id`), optionally adopting
    /// an `attempt_id` pre-claimed in Cloudflare D1 by a Worker queue consumer.
    pub async fn execute_queued_run_with_attempt_async(
        &self,
        tenant_id: &str,
        run_id: &str,
        preclaimed_attempt_id: Option<&str>,
    ) -> Result<ExecutionRun, FabricError> {
        self.execute_queued_run_with_epoch_async(tenant_id, run_id, preclaimed_attempt_id, None)
            .await
    }

    async fn execute_queued_run_with_epoch_async(
        &self,
        tenant_id: &str,
        run_id: &str,
        preclaimed_attempt_id: Option<&str>,
        queued_epoch: Option<u64>,
    ) -> Result<ExecutionRun, FabricError> {
        if self.queue.is_distributed() {
            self.ledger.sync_from_disk();
        }
        if self.ledger.has_cloudflare() {
            self.ledger
                .hydrate_run_context_from_cloudflare(tenant_id, run_id)
                .await?;
        }
        let pre_run = self.ledger.get_run_for_tenant(tenant_id, run_id)?;
        let run_app_id = pre_run
            .application_id
            .as_deref()
            .unwrap_or(APP_ID_FEDERATED_INFERENCE);
        let expected_epoch = queued_epoch.or(pre_run.installation_epoch);
        let boundary_lease = match self.isolation.verify_and_acquire_execution_lease(
            tenant_id,
            self.ledger.get_tenant_status(tenant_id),
            self.ledger.get_tenant_tier(tenant_id).tier,
            run_app_id,
            pre_run.tenant_application_id.as_deref(),
            expected_epoch,
        ) {
            Ok(lease) => ExecutionBoundaryLeaseGuard::new(self, lease),
            Err(err) => {
                self.settle_pre_claim_boundary_rejection(tenant_id, run_id, &err);
                return Err(err);
            }
        };

        let (run, _attempt_id) =
            self.ledger
                .adopt_or_claim_execution(tenant_id, run_id, preclaimed_attempt_id)?;
        let pool_id = run.pool_id.clone().ok_or_else(|| {
            FabricError::BadRequest("missing pool_id on reserved run".to_string())
        })?;
        let shard_id = run.shard_id.clone().ok_or_else(|| {
            FabricError::BadRequest("missing shard_id on reserved run".to_string())
        })?;
        let lease_id = run.lease_id.clone().ok_or_else(|| {
            FabricError::BadRequest("missing lease_id on reserved run".to_string())
        })?;
        let mut lease_guard =
            crate::execution::RunLeaseGuard::new(self, tenant_id, &pool_id, run_id, &lease_id);
        let provider = run.provider.unwrap_or(ProviderKind::OpenAI);

        let shard_config = self
            .ledger
            .get_shard_for_tenant(tenant_id, &shard_id)
            .map(|s| s.provider_config)
            .unwrap_or_default();

        if shard_config.get("runtime").map(|s| s.trim()) == Some("agent") {
            if let Err(err) = self.ledger.check_agent_runtime_allowed(tenant_id) {
                let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
                let _ = coord.release_lease(tenant_id, &lease_id);
                let _ = self.ledger.transition_run_status(
                    tenant_id,
                    run_id,
                    RunStatus::Failed,
                    Some(err.to_string()),
                );
                self.publish_terminal_failure_event(tenant_id, run_id, &err.to_string(), false);
                return Err(err);
            }
        }

        let input = match self.r2.load_input_async(tenant_id, run_id).await {
            Ok(i) => i,
            Err(e) => {
                let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
                let _ = coord.release_lease(tenant_id, &lease_id);
                let _ = self.ledger.transition_run_status(
                    tenant_id,
                    run_id,
                    RunStatus::Failed,
                    Some(e.to_string()),
                );
                self.publish_terminal_failure_event(tenant_id, run_id, &e.to_string(), false);
                return Err(e);
            }
        };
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
                self.publish_terminal_failure_event(tenant_id, run_id, &e.to_string(), false);
                return Err(e);
            }
        };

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

        let req_for_id = RunSubmissionRequest {
            model: run.model.clone(),
            provider: run.requested_provider,
            pool_id: run.requested_pool_id.clone(),
            required_capabilities: run.required_capabilities.clone(),
            input: input.clone(),
            stream: true,
            application_id: run.application_id.clone(),
            tenant_application_id: run.tenant_application_id.clone(),
        };
        let identity = ExecutionIdentityV1::from_submission_scoped(
            tenant_id,
            &req_for_id,
            run.application_id.as_deref(),
            run.tenant_application_id.as_deref(),
            run.installation_epoch,
        );
        let work_key = identity.compute_cache_key();
        let boundary_scope = Self::boundary_scope_key(
            run.application_id.as_deref(),
            run.tenant_application_id.as_deref(),
        );

        if let Some(cached_val) = self.joyride.get_for_tenant(tenant_id, &work_key.key, None) {
            if let Ok(cached_res) = serde_json::from_value::<NormalizedResult>(cached_val) {
                if ExecutionIdentityV1::is_result_safe_for_reuse(&cached_res) {
                    let res = self.finish_reused_run(
                        tenant_id,
                        run_id,
                        &pool_id,
                        &lease_id,
                        &mut lease_guard,
                        &run.model,
                        segment_keys,
                        cached_res,
                        false,
                    )?;
                    boundary_lease.finish(true, 0, None, None);
                    return Ok(res);
                }
            }
        }

        let provider_req = ProviderRequest {
            provider,
            model: run.model.clone(),
            api_key,
            input: input.clone(),
            stream: true,
        };

        let flight_join = self
            .single_flight
            .enter_or_wait_async_scoped(
                tenant_id,
                &boundary_scope,
                &work_key.key,
                run_id,
                std::time::Duration::from_secs(30),
            )
            .await;

        let streamed_segments: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let (outcome, leader_guard): (ProviderExecutionOutcome, Option<_>) = match flight_join {
            FlightJoinResult::WaitSuccess(coalesced_res) => {
                let res = self.finish_reused_run(
                    tenant_id,
                    run_id,
                    &pool_id,
                    &lease_id,
                    &mut lease_guard,
                    &run.model,
                    segment_keys,
                    coalesced_res,
                    true,
                )?;
                boundary_lease.finish(true, 0, None, None);
                return Ok(res);
            }
            FlightJoinResult::Leader(mut guard) => {
                let cb = self.make_delta_callback(tenant_id, run_id, &streamed_segments);
                match self
                    .providers
                    .execute_async(&provider_req, &shard_config, Some(cb))
                    .await
                {
                    Ok(o) => (o, Some(guard)),
                    Err(raw_err) => {
                        let is_timeout =
                            matches!(raw_err, FabricError::ProviderError { timeout: true, .. });
                        let term_ev = self.stage_terminal_failure_event(
                            tenant_id,
                            run_id,
                            &raw_err.to_string(),
                            is_timeout,
                        );
                        let mapped = self.handle_provider_call_error(
                            tenant_id, run_id, &pool_id, &shard_id, &lease_id, raw_err,
                        );
                        lease_guard.disarm();
                        self.broadcast_terminal_event(tenant_id, run_id, term_ev);
                        self.single_flight.fail_leader_scoped(
                            tenant_id,
                            &boundary_scope,
                            &work_key.key,
                            run_id,
                            mapped.clone(),
                        );
                        guard.mark_completed();
                        let class = Self::classify_provider_error(&mapped);
                        boundary_lease.finish(false, 0, Some(class), Some(&mapped.to_string()));
                        return Err(mapped);
                    }
                }
            }
            FlightJoinResult::BypassOrFailed(Some(err)) => {
                // Leader failed: do NOT attribute leader's rate-limit error to this waiter's own shard.
                let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
                let _ = coord.release_lease(tenant_id, &lease_id);
                lease_guard.disarm();
                let is_timeout = matches!(err, FabricError::ProviderError { timeout: true, .. });
                let target_status = if is_timeout {
                    RunStatus::Unknown
                } else {
                    RunStatus::Failed
                };
                let term_ev = self.stage_terminal_failure_event(
                    tenant_id,
                    run_id,
                    &err.to_string(),
                    is_timeout,
                );
                let _ = self.ledger.transition_run_status(
                    tenant_id,
                    run_id,
                    target_status,
                    Some(err.to_string()),
                );
                self.broadcast_terminal_event(tenant_id, run_id, term_ev);
                let class = Self::classify_provider_error(&err);
                boundary_lease.finish(false, 0, Some(class), Some(&err.to_string()));
                return Err(err);
            }
            FlightJoinResult::BypassOrFailed(None) => {
                self.record_tenant_efficiency(tenant_id, |m| m.single_flight_bypassed += 1);
                let cb = self.make_delta_callback(tenant_id, run_id, &streamed_segments);
                match self
                    .providers
                    .execute_async(&provider_req, &shard_config, Some(cb))
                    .await
                {
                    Ok(o) => (o, None),
                    Err(raw_err) => {
                        let is_timeout =
                            matches!(raw_err, FabricError::ProviderError { timeout: true, .. });
                        let term_ev = self.stage_terminal_failure_event(
                            tenant_id,
                            run_id,
                            &raw_err.to_string(),
                            is_timeout,
                        );
                        let mapped = self.handle_provider_call_error(
                            tenant_id, run_id, &pool_id, &shard_id, &lease_id, raw_err,
                        );
                        lease_guard.disarm();
                        self.broadcast_terminal_event(tenant_id, run_id, term_ev);
                        let class = Self::classify_provider_error(&mapped);
                        boundary_lease.finish(false, 0, Some(class), Some(&mapped.to_string()));
                        return Err(mapped);
                    }
                }
            }
        };

        let live_segs = streamed_segments
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        let had_live_text_deltas = !live_segs.is_empty();
        segment_keys.extend(live_segs);

        for chunk in &outcome.chunks {
            match chunk {
                ProviderStreamChunk::DeltaText(text) => {
                    if !had_live_text_deltas && !text.is_empty() {
                        let ev = RunEvent {
                            id: self.stream_hub.next_sequence(tenant_id, run_id),
                            event: "response.delta".to_string(),
                            data: serde_json::json!({ "text": text }),
                            created_at: Utc::now(),
                        };
                        segment_keys.push(self.r2.store_event_segment(tenant_id, run_id, &ev)?);
                        self.stream_hub.publish(tenant_id, run_id, ev);
                    }
                }
                ProviderStreamChunk::ToolCall(tc) => {
                    let ev = RunEvent {
                        id: self.stream_hub.next_sequence(tenant_id, run_id),
                        event: "response.tool_call".to_string(),
                        data: tc.clone(),
                        created_at: Utc::now(),
                    };
                    segment_keys.push(self.r2.store_event_segment(tenant_id, run_id, &ev)?);
                    self.stream_hub.publish(tenant_id, run_id, ev);
                }
            }
        }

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

        let normalized_result = NormalizedResult {
            run_id: run_id.to_string(),
            tenant_id: tenant_id.to_string(),
            application_id: run.application_id.clone(),
            tenant_application_id: run.tenant_application_id.clone(),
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

        let manifest_key = R2ObjectStore::manifest_key(tenant_id, run_id);
        let settled_run =
            self.ledger
                .commit_terminal_success(tenant_id, run_id, manifest_key, manifest.usage)?;

        let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
        coord.release_lease(tenant_id, &lease_id)?;
        lease_guard.disarm();
        boundary_lease.finish(
            true,
            normalized_result.usage.total_tokens as u64,
            None,
            None,
        );

        self.stream_hub.publish(tenant_id, run_id, completed_ev);
        self.stream_hub.close_run(tenant_id, run_id);

        let out_bytes = normalized_result.output_text.len() as u64;
        let tok_count = normalized_result.usage.total_tokens as u64;
        self.record_tenant_efficiency(tenant_id, |m| {
            m.operations_executed += 1;
            m.bytes_transferred_external += out_bytes;
            m.tokens_consumed += tok_count;
        });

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
                    approval_boundary_id: boundary_scope.clone(),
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
            self.single_flight.complete_leader_scoped(
                tenant_id,
                &boundary_scope,
                &work_key.key,
                run_id,
                &normalized_result,
            );
        } else {
            // Execution unsafe for reuse (e.g. side-effecting tool calls or empty output):
            // fail-closed single-flight bypass so waiters execute independently with their own leases.
            self.single_flight.bypass_leader_scoped(
                tenant_id,
                &boundary_scope,
                &work_key.key,
                run_id,
            );
        }

        if let Some(mut guard) = leader_guard {
            guard.mark_completed();
        }

        Ok(settled_run)
    }

    fn make_delta_callback(
        &self,
        tenant_id: &str,
        run_id: &str,
        streamed_segments: &Arc<Mutex<Vec<String>>>,
    ) -> crate::domain::interfaces::TextDeltaCallback {
        let stream_hub = self.stream_hub.clone();
        let r2 = self.r2.clone();
        let tid = tenant_id.to_string();
        let rid = run_id.to_string();
        let segs = Arc::clone(streamed_segments);
        Arc::new(move |delta: &str| {
            if delta.is_empty() {
                return;
            }
            let ev = RunEvent {
                id: stream_hub.next_sequence(&tid, &rid),
                event: "response.delta".to_string(),
                data: serde_json::json!({ "text": delta }),
                created_at: Utc::now(),
            };
            if let Ok(seg_key) = r2.store_event_segment(&tid, &rid, &ev) {
                if let Ok(mut guard) = segs.lock() {
                    guard.push(seg_key);
                }
            }
            stream_hub.publish(&tid, &rid, ev);
        })
    }

    pub(super) fn stage_terminal_failure_event(
        &self,
        tenant_id: &str,
        run_id: &str,
        message: &str,
        is_unknown: bool,
    ) -> RunEvent {
        let ev = RunEvent {
            id: self.stream_hub.next_sequence(tenant_id, run_id),
            event: if is_unknown {
                "run.unknown".to_string()
            } else {
                "run.failed".to_string()
            },
            data: serde_json::json!({
                "error": message,
                "status": if is_unknown { "Unknown" } else { "Failed" },
            }),
            created_at: Utc::now(),
        };
        let _ = self.r2.store_event_segment(tenant_id, run_id, &ev);
        ev
    }

    pub(super) fn broadcast_terminal_event(&self, tenant_id: &str, run_id: &str, ev: RunEvent) {
        self.stream_hub.publish(tenant_id, run_id, ev);
        self.stream_hub.close_run(tenant_id, run_id);
    }

    pub(super) fn publish_terminal_failure_event(
        &self,
        tenant_id: &str,
        run_id: &str,
        message: &str,
        is_unknown: bool,
    ) {
        let ev = self.stage_terminal_failure_event(tenant_id, run_id, message, is_unknown);
        self.broadcast_terminal_event(tenant_id, run_id, ev);
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_reused_run(
        &self,
        tenant_id: &str,
        run_id: &str,
        pool_id: &str,
        lease_id: &str,
        lease_guard: &mut crate::execution::RunLeaseGuard<'_>,
        model: &str,
        mut segment_keys: Vec<String>,
        cached_res: NormalizedResult,
        single_flight_coalesced: bool,
    ) -> Result<ExecutionRun, FabricError> {
        let mut run_res = cached_res;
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
                if single_flight_coalesced { "single_flight_coalesced" } else { "reused_from_cache" }: true,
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
        let settled_run = self.ledger.commit_terminal_success_with_billable_tokens(
            tenant_id,
            run_id,
            manifest_key,
            manifest.usage,
            Some(0),
        )?;
        let coord = self.router.get_or_create_coordinator(tenant_id, pool_id);
        let _ = coord.release_lease(tenant_id, lease_id);
        lease_guard.disarm();
        self.stream_hub.publish(tenant_id, run_id, completed_ev);
        self.stream_hub.close_run(tenant_id, run_id);

        let output_bytes = run_res.output_text.len();
        let prompt_tokens = run_res.usage.prompt_tokens as u64;
        let completion_tokens = run_res.usage.completion_tokens as u64;
        let total_tokens = prompt_tokens + completion_tokens;
        let saved_cents =
            Self::calculate_estimated_cost_cents(model, prompt_tokens, completion_tokens);

        self.record_tenant_efficiency(tenant_id, |m| {
            m.operations_avoided += 1;
            if single_flight_coalesced {
                m.single_flight_coalesced += 1;
            }
            m.bytes_served_from_memory += output_bytes as u64;
            m.bytes_avoided_through_reuse += output_bytes as u64;
            m.tokens_saved += total_tokens;
            m.estimated_cost_cents_avoided += saved_cents;
            m.measured_latency_avoided_ms += 250;
        });

        Ok(settled_run)
    }
}
