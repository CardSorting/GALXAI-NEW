// [LAYER: CORE]
//! Synchronous worker queue execution and single-flight/provider error handling for `HeavensFabric`.

use chrono::Utc;

use crate::core::isolation_guard::ExecutionBoundaryLeaseGuard;
use crate::core::joyride::{
    ExecutionIdentityV1, FlightJoinResult, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability,
    JoyRideInvalidationReason, JoyRideSafetyClassification, JoyRideSetMetadata,
};
use crate::domain::{
    ExecutionRun, FabricError, FailureClassification, IsolationBoundaryKind, NormalizedResult,
    ProviderKind, RecoveryStatus, RunEvent, RunStatus, RunSubmissionRequest,
    APP_ID_FEDERATED_INFERENCE,
};
use crate::execution::HeavensFabric;
use crate::providers::{ProviderRequest, ProviderStreamChunk};
use crate::storage::R2ObjectStore;

impl HeavensFabric {
    pub(crate) fn classify_provider_error(err: &FabricError) -> FailureClassification {
        match err {
            FabricError::ProviderError {
                rate_limited,
                timeout,
                ..
            } => {
                if *rate_limited {
                    FailureClassification::UpstreamRateLimited
                } else if *timeout {
                    FailureClassification::UpstreamTimeoutAmbiguous
                } else {
                    FailureClassification::InstallationRuntimeFailure
                }
            }
            FabricError::BoundaryUnavailable { boundary, .. } => match boundary.as_str() {
                "dependency" => FailureClassification::SharedDependencyUnavailable,
                "application" => FailureClassification::ApplicationUnavailable,
                _ => FailureClassification::InstallationSuspended,
            },
            _ => FailureClassification::InstallationRuntimeFailure,
        }
    }

    /// Processes the next message on the queue using the Runner Worker logic.
    pub fn process_next_queue_item(&self) -> Result<Option<ExecutionRun>, FabricError> {
        if let Some(msg) = self.queue.dequeue() {
            let run = self.execute_queued_run_with_epoch(
                &msg.tenant_id,
                &msg.run_id,
                msg.installation_epoch,
            )?;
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
        let run_meta = self.ledger.get_run_for_tenant(tenant_id, run_id).ok();
        let app_id = run_meta.as_ref().and_then(|r| r.application_id.clone());
        let inst_id = run_meta
            .as_ref()
            .and_then(|r| r.tenant_application_id.clone());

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
                    self.record_failure_attribution(
                        tenant_id,
                        app_id.as_deref(),
                        inst_id.as_deref(),
                        Some(run_id),
                        IsolationBoundaryKind::TenantApplication,
                        FailureClassification::UpstreamRateLimited,
                        RecoveryStatus::Healthy,
                        "provider.execute",
                        "failed",
                        message,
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
                    self.record_failure_attribution(
                        tenant_id,
                        app_id.as_deref(),
                        inst_id.as_deref(),
                        Some(run_id),
                        IsolationBoundaryKind::TenantApplication,
                        FailureClassification::UpstreamTimeoutAmbiguous,
                        RecoveryStatus::AwaitingReconciliation,
                        "provider.execute",
                        "unknown",
                        message,
                    );
                } else {
                    let _ = self.ledger.transition_run_status(
                        tenant_id,
                        run_id,
                        RunStatus::Failed,
                        Some(message.clone()),
                    );
                    self.record_failure_attribution(
                        tenant_id,
                        app_id.as_deref(),
                        inst_id.as_deref(),
                        Some(run_id),
                        IsolationBoundaryKind::TenantApplication,
                        FailureClassification::InstallationRuntimeFailure,
                        RecoveryStatus::Healthy,
                        "provider.execute",
                        "failed",
                        message,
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

    pub fn execute_queued_run(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<ExecutionRun, FabricError> {
        self.execute_queued_run_with_epoch(tenant_id, run_id, None)
    }

    /// Runner Worker execution of a queued run reference (`tenant_id`, `run_id`), verifying
    /// tenant/application/installation liveness and `generation_epoch` before claim & execution.
    pub(crate) fn execute_queued_run_with_epoch(
        &self,
        tenant_id: &str,
        run_id: &str,
        queued_epoch: Option<u64>,
    ) -> Result<ExecutionRun, FabricError> {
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
        let mut lease_guard =
            crate::execution::RunLeaseGuard::new(self, tenant_id, &pool_id, run_id, &lease_id);
        let provider = run.provider.unwrap_or(ProviderKind::OpenAI);

        // 2. Fetch input from R2 and decrypt tenant credential
        let input = match self.r2.load_input(tenant_id, run_id) {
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

        // 4a. Check if another run completed while this one was queued
        if let Some(cached_val) = self.joyride.get_for_tenant(tenant_id, &work_key.key, None) {
            if let Ok(cached_res) = serde_json::from_value::<NormalizedResult>(cached_val) {
                if ExecutionIdentityV1::is_result_safe_for_reuse(&cached_res) {
                    let mut run_res = cached_res.clone();
                    run_res.run_id = run_id.to_string();
                    run_res.application_id = run.application_id.clone();
                    run_res.tenant_application_id = run.tenant_application_id.clone();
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
                    let settled_run = self.ledger.commit_terminal_success_with_billable_tokens(
                        tenant_id,
                        run_id,
                        manifest_key,
                        manifest.usage,
                        Some(0),
                    )?;
                    let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
                    let _ = coord.release_lease(tenant_id, &lease_id);
                    lease_guard.disarm();
                    boundary_lease.finish(true, 0, None, None);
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

                    self.record_tenant_efficiency(tenant_id, |m| {
                        m.operations_avoided += 1;
                        m.bytes_served_from_memory += output_bytes as u64;
                        m.bytes_avoided_through_reuse += output_bytes as u64;
                        m.tokens_saved += total_tokens;
                        m.estimated_cost_cents_avoided += saved_cents;
                        m.measured_latency_avoided_ms += 250;
                    });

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

        let flight_join = self
            .single_flight
            .enter_or_wait_with_stale_threshold_scoped(
                tenant_id,
                &boundary_scope,
                &work_key.key,
                run_id,
                std::time::Duration::from_secs(15),
                std::time::Duration::from_secs(315),
            );

        let (outcome, leader_guard) = match flight_join {
            FlightJoinResult::WaitSuccess(coalesced_res) => {
                let mut run_res = coalesced_res.clone();
                run_res.run_id = run_id.to_string();
                run_res.application_id = run.application_id.clone();
                run_res.tenant_application_id = run.tenant_application_id.clone();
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
                let settled_run = self.ledger.commit_terminal_success_with_billable_tokens(
                    tenant_id,
                    run_id,
                    manifest_key,
                    manifest.usage,
                    Some(0),
                )?;
                let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
                let _ = coord.release_lease(tenant_id, &lease_id);
                lease_guard.disarm();
                boundary_lease.finish(true, 0, None, None);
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

                self.record_tenant_efficiency(tenant_id, |m| {
                    m.operations_avoided += 1;
                    m.single_flight_coalesced += 1;
                    m.bytes_served_from_memory += output_bytes as u64;
                    m.bytes_avoided_through_reuse += output_bytes as u64;
                    m.tokens_saved += total_tokens;
                    m.estimated_cost_cents_avoided += saved_cents;
                    m.measured_latency_avoided_ms += 250;
                });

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
                        lease_guard.disarm();
                        let is_timeout =
                            matches!(e, FabricError::ProviderError { timeout: true, .. });
                        self.publish_terminal_failure_event(
                            tenant_id,
                            run_id,
                            &e.to_string(),
                            is_timeout,
                        );
                        self.single_flight.fail_leader_scoped(
                            tenant_id,
                            &boundary_scope,
                            &work_key.key,
                            run_id,
                            e.clone(),
                        );
                        guard.mark_completed();
                        let class = Self::classify_provider_error(&e);
                        boundary_lease.finish(false, 0, Some(class), Some(&e.to_string()));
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
                lease_guard.disarm();
                let err_out = FabricError::ProviderError {
                    provider,
                    message: message.clone(),
                    rate_limited,
                    timeout,
                };
                let term_ev = self.stage_terminal_failure_event(
                    tenant_id,
                    run_id,
                    &err_out.to_string(),
                    timeout,
                );
                if timeout {
                    let _ = self.ledger.transition_run_status(
                        tenant_id,
                        run_id,
                        RunStatus::Unknown,
                        Some(format!(
                            "single-flight leader provider timeout (awaiting reconciliation): {message}"
                        )),
                    );
                } else {
                    let _ = self.ledger.transition_run_status(
                        tenant_id,
                        run_id,
                        RunStatus::Failed,
                        Some(format!("single-flight leader provider failure: {message}")),
                    );
                }
                self.broadcast_terminal_event(tenant_id, run_id, term_ev);
                let class = Self::classify_provider_error(&err_out);
                boundary_lease.finish(false, 0, Some(class), Some(&err_out.to_string()));
                return Err(err_out);
            }
            FlightJoinResult::BypassOrFailed(Some(other_err)) => {
                let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
                let _ = coord.release_lease(tenant_id, &lease_id);
                lease_guard.disarm();
                let term_ev = self.stage_terminal_failure_event(
                    tenant_id,
                    run_id,
                    &other_err.to_string(),
                    false,
                );
                let _ = self.ledger.transition_run_status(
                    tenant_id,
                    run_id,
                    RunStatus::Failed,
                    Some(format!("single-flight leader failed: {other_err}")),
                );
                self.broadcast_terminal_event(tenant_id, run_id, term_ev);
                let class = Self::classify_provider_error(&other_err);
                boundary_lease.finish(false, 0, Some(class), Some(&other_err.to_string()));
                return Err(other_err);
            }
            FlightJoinResult::BypassOrFailed(None) => {
                self.record_tenant_efficiency(tenant_id, |m| m.single_flight_bypassed += 1);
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
                        lease_guard.disarm();
                        let is_timeout =
                            matches!(e, FabricError::ProviderError { timeout: true, .. });
                        self.publish_terminal_failure_event(
                            tenant_id,
                            run_id,
                            &e.to_string(),
                            is_timeout,
                        );
                        let class = Self::classify_provider_error(&e);
                        boundary_lease.finish(false, 0, Some(class), Some(&e.to_string()));
                        return Err(e);
                    }
                };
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

        // 8. Commit terminal outcome & usage attribution in D1
        let manifest_key = R2ObjectStore::manifest_key(tenant_id, run_id);
        let settled_run =
            self.ledger
                .commit_terminal_success(tenant_id, run_id, manifest_key, manifest.usage)?;

        // 9. Release reservation lease in PoolCoordinatorDO & boundary admission lease
        let coord = self.router.get_or_create_coordinator(tenant_id, &pool_id);
        coord.release_lease(tenant_id, &lease_id)?;
        lease_guard.disarm();
        boundary_lease.finish(
            true,
            normalized_result.usage.total_tokens as u64,
            None,
            None,
        );

        // 10. Publish completion event to live subscribers and evict StreamHub channel
        self.stream_hub.publish(tenant_id, run_id, completed_ev);
        self.stream_hub.close_run(tenant_id, run_id);

        // 11. Record external operation execution in infrastructure efficiency metrics
        let out_bytes = normalized_result.output_text.len() as u64;
        let tok_count = normalized_result.usage.total_tokens as u64;
        self.record_tenant_efficiency(tenant_id, |m| {
            m.operations_executed += 1;
            m.bytes_transferred_external += out_bytes;
            m.tokens_consumed += tok_count;
        });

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
            // Execution unsafe for reuse (e.g. side-effecting tool calls or empty output).
            // Notify waiting requests to bypass and execute independently using their reserved leases!
            self.single_flight.bypass_leader_scoped(
                tenant_id,
                &boundary_scope,
                &work_key.key,
                run_id,
            );
        }
        if let Some(mut g) = leader_guard {
            g.mark_completed();
        }

        Ok(settled_run)
    }
}
