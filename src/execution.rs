// [LAYER: CORE]
// @sovereign-ignore SPI-203
use chrono::Utc;
use std::collections::HashMap;
use std::sync::Arc;

pub use crate::core::stream_queue::{CmsChatSignal, DispatchQueue, QueueMessage, StreamHubDO};

use crate::core::joyride::{
    ExecutionIdentityV1, JoyRideEngine, SingleFlightCoordinator, TokenCompressionService,
};
use crate::domain::{
    ExecutionRun, FabricError, FailureClassification, ICmsBridge, ICmsOpsBridge, ICmsThemeRegistry,
    IIsolationRegistry, InfrastructureEfficiencyMetrics, IsolationBoundaryKind, NormalizedResult,
    PlatformAuthPrincipal, RecoveryStatus, RunEvent, RunStatus, RunSubmissionRequest,
    RunSubmissionResponse, APP_ID_FEDERATED_INFERENCE,
};
use crate::federation::{FederationRouter, ShardRegistry};
use crate::ledger::D1Ledger;
use crate::plumbing::sync::SharedState;
use crate::providers::ProviderAdapterRegistry;
use crate::storage::R2ObjectStore;

/// Complete HEAV3NS Federated Inference Fabric Engine combining Control, Execution, Durability,
/// Three-Boundary Isolation Governance, In-Process JoyRide Cache, and Single-Flight Coordination.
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
    pub tenant_efficiency_metrics: SharedState<HashMap<String, InfrastructureEfficiencyMetrics>>,
    pub single_flight: Arc<SingleFlightCoordinator>,
    pub cms_bridge: Arc<dyn ICmsBridge>,
    pub cms_ops: Arc<dyn ICmsOpsBridge>,
    pub cms_themes: Arc<dyn ICmsThemeRegistry>,
    pub isolation: Arc<dyn IIsolationRegistry>,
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
        cms_themes: Arc<dyn ICmsThemeRegistry>,
        isolation: Arc<dyn IIsolationRegistry>,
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
            tenant_efficiency_metrics: SharedState::default(),
            single_flight,
            cms_bridge,
            cms_ops,
            cms_themes,
            isolation,
            cms_chat_tx,
        }
    }

    pub fn broadcast_cms_chat(
        &self,
        tenant_id: &str,
        app_id: &str,
        message: crate::domain::types::CmsChatMessage,
    ) {
        let _ = self.cms_chat_tx.send(CmsChatSignal::Message {
            tenant_id: tenant_id.to_string(),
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

    /// Principal-authenticated submission enforcing token application/installation pinning.
    pub fn submit_run_with_principal(
        &self,
        principal: &PlatformAuthPrincipal,
        idempotency_key: Option<String>,
        req: RunSubmissionRequest,
    ) -> Result<RunSubmissionResponse, FabricError> {
        self.submit_run_inner(
            &principal.tenant_id,
            principal.application_id.as_deref(),
            principal.tenant_application_id.as_deref(),
            idempotency_key,
            req,
        )
    }

    /// End-to-end submission flow:
    /// 1. Resolve Tenant, Application, and Tenant-Application boundaries + quotas
    /// 2. Create or retrieve scoped idempotent run
    /// 3. Persist input to R2 (or serve from boundary-isolated JoyRide cache)
    /// 4. Validate & route via FederationRouter + PoolCoordinatorDO to acquire lease on eligible shard
    /// 5. Commit reservation + transactional outbox entry in D1
    /// 6. Flush outbox to tenant-fair DispatchQueue carrying boundary & epoch metadata
    pub fn submit_run(
        &self,
        tenant_id: &str,
        idempotency_key: Option<String>,
        req: RunSubmissionRequest,
    ) -> Result<RunSubmissionResponse, FabricError> {
        self.submit_run_inner(tenant_id, None, None, idempotency_key, req)
    }

    fn submit_run_inner(
        &self,
        tenant_id: &str,
        token_app_id: Option<&str>,
        token_inst_id: Option<&str>,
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

        let tenant_status = self.ledger.get_tenant_status(tenant_id);
        let tier = self.ledger.get_tenant_tier(tenant_id).tier;
        let resolved = self.isolation.resolve_execution_boundary(
            tenant_id,
            tenant_status,
            tier,
            req.application_id.as_deref(),
            req.tenant_application_id.as_deref(),
            token_app_id,
            token_inst_id,
            self.queue.queued_depth_for_tenant(tenant_id),
            self.r2.tenant_storage_bytes(tenant_id),
        )?;

        let mut req = req;
        req.application_id = Some(resolved.application_id.clone());
        req.tenant_application_id = resolved.tenant_application_id.clone();

        if !resolved.allowed_pool_ids.is_empty() {
            if let Some(ref pid) = req.pool_id {
                if !resolved
                    .allowed_pool_ids
                    .iter()
                    .any(|allowed| allowed == pid)
                {
                    self.record_failure_attribution(
                        tenant_id,
                        Some(&resolved.application_id),
                        resolved.tenant_application_id.as_deref(),
                        None,
                        IsolationBoundaryKind::TenantApplication,
                        FailureClassification::AuthorizationDenied,
                        RecoveryStatus::Healthy,
                        "execution.admit",
                        "denied",
                        &format!("pool '{pid}' is outside installation allowed_pool_ids"),
                    );
                    return Err(FabricError::Forbidden(format!(
                        "pool '{pid}' is not permitted for installation boundary"
                    )));
                }
            } else {
                req.pool_id = Some(resolved.allowed_pool_ids[0].clone());
            }
        }

        // Canonical token and payload compression pass
        let (optimized_input, compression_metrics) =
            TokenCompressionService::optimize_chat_messages(&req.input);

        if compression_metrics.bytes_saved > 0 || compression_metrics.tokens_saved > 0 {
            self.record_tenant_efficiency(tenant_id, |m| {
                m.bytes_reduced_compression += compression_metrics.bytes_saved as u64;
                m.tokens_estimated_saved += compression_metrics.tokens_saved as u64;
            });
        }

        req.input = optimized_input;

        let (run, is_new) = self.ledger.try_create_or_get_idempotent_run_scoped(
            tenant_id,
            idempotency_key,
            req.model.clone(),
            req.provider,
            req.required_capabilities.clone(),
            req.pool_id.clone(),
            Some(resolved.application_id.clone()),
            resolved.tenant_application_id.clone(),
            resolved.installation_epoch,
        )?;

        if !is_new {
            return Ok(Self::build_submission_response(&run));
        }

        if let Err(err) = self
            .ledger
            .check_and_reserve_tenant_inference_quota(tenant_id, &run.run_id)
        {
            let _ = self.ledger.transition_run_status(
                tenant_id,
                &run.run_id,
                RunStatus::Rejected,
                Some(err.to_string()),
            );
            self.ledger
                .invalidate_idempotent_run(tenant_id, &run.run_id);
            return Err(err);
        }

        // Check in-process JoyRide Execution Cache for reusable work results scoped by boundary.
        let identity = ExecutionIdentityV1::from_submission_scoped(
            tenant_id,
            &req,
            Some(&resolved.application_id),
            resolved.tenant_application_id.as_deref(),
            resolved.installation_epoch,
        );
        let work_key = identity.compute_cache_key();

        if let Some(cached_val) = self.joyride.get_for_tenant(tenant_id, &work_key.key, None) {
            if let Ok(cached_res) = serde_json::from_value::<NormalizedResult>(cached_val) {
                // Fail closed: only reuse if execution is pure and free of side effects
                if ExecutionIdentityV1::is_result_safe_for_reuse(&cached_res) {
                    if let Err(err) = self.router.verify_cache_hit_admission(
                        tenant_id,
                        req.pool_id.as_deref(),
                        &req.model,
                        req.provider,
                        &req.required_capabilities,
                    ) {
                        let _ = self.ledger.transition_run_status(
                            tenant_id,
                            &run.run_id,
                            RunStatus::Rejected,
                            Some(err.to_string()),
                        );
                        self.ledger
                            .invalidate_idempotent_run(tenant_id, &run.run_id);
                        return Err(err);
                    }
                    let boundary_lease = self.isolation.verify_and_acquire_execution_lease(
                        tenant_id,
                        tenant_status,
                        tier,
                        &resolved.application_id,
                        resolved.tenant_application_id.as_deref(),
                        resolved.installation_epoch,
                    )?;
                    let _guard = crate::core::isolation_guard::ExecutionBoundaryLeaseGuard::new(
                        self,
                        boundary_lease.clone(),
                    );
                    // Store input payload in R2 for auditability before storing manifest
                    self.r2.store_input(tenant_id, &run.run_id, &req.input)?;

                    let mut run_res = cached_res.clone();
                    run_res.run_id = run.run_id.clone();
                    run_res.application_id = run.application_id.clone();
                    run_res.tenant_application_id = run.tenant_application_id.clone();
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

                    // Persist run.completed segment, result, manifest, and ledger settlement BEFORE
                    // publishing run.completed / closing StreamHub so immediate /result fetches succeed.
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
                    let settled_run = self.ledger.commit_terminal_success_with_billable_tokens(
                        tenant_id,
                        &run.run_id,
                        manifest_key,
                        manifest.usage,
                        Some(0),
                    )?;

                    _guard.finish(true, 0, None, None);

                    self.stream_hub
                        .publish(tenant_id, &run.run_id, completed_ev);
                    self.stream_hub.close_run(tenant_id, &run.run_id);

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

                    self.record_tenant_efficiency(tenant_id, |m| {
                        m.operations_avoided += 1;
                        m.bytes_served_from_memory += output_bytes as u64;
                        m.bytes_avoided_through_reuse += output_bytes as u64;
                        m.tokens_saved += total_tokens;
                        m.estimated_cost_cents_avoided += saved_cents;
                        m.measured_latency_avoided_ms += 250;
                    });

                    return Ok(Self::build_submission_response(&settled_run));
                }
            }
        }

        // Transition CREATED -> VALIDATING
        self.ledger
            .transition_run_status(tenant_id, &run.run_id, RunStatus::Validating, None)?;

        // Store input payload in R2 (reject & release idempotency key on storage failure)
        if let Err(err) = self.r2.store_input(tenant_id, &run.run_id, &req.input) {
            let _ = self.ledger.transition_run_status(
                tenant_id,
                &run.run_id,
                RunStatus::Rejected,
                Some(err.to_string()),
            );
            self.ledger
                .invalidate_idempotent_run(tenant_id, &run.run_id);
            return Err(err);
        }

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
                self.ledger
                    .invalidate_idempotent_run(tenant_id, &run.run_id);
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
                self.ledger
                    .invalidate_idempotent_run(tenant_id, &run.run_id);
                return Err(FabricError::NoAvailableCapacity { pool_id });
            }
            Err(e) => {
                let _ = self.ledger.transition_run_status(
                    tenant_id,
                    &run.run_id,
                    RunStatus::Rejected,
                    Some(e.to_string()),
                );
                self.ledger
                    .invalidate_idempotent_run(tenant_id, &run.run_id);
                return Err(e);
            }
        };

        if shard.provider_config.get("runtime").map(|s| s.trim()) == Some("agent") {
            if let Err(err) = self.ledger.check_agent_runtime_allowed(tenant_id) {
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
                self.ledger
                    .invalidate_idempotent_run(tenant_id, &run.run_id);
                return Err(err);
            }
        }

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
            self.ledger
                .invalidate_idempotent_run(tenant_id, &run.run_id);
            return Err(err);
        }

        // Commit reservation and transactional outbox intent (release lease if commit/dispatch fails)
        let (_, outbox_entry) = match self.ledger.commit_reservation_and_outbox(
            tenant_id,
            &run.run_id,
            &pool.pool_id,
            &shard.shard_id,
            &lease.lease_id,
            shard.provider,
        ) {
            Ok(pair) => pair,
            Err(err) => {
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
                self.ledger
                    .invalidate_idempotent_run(tenant_id, &run.run_id);
                return Err(err);
            }
        };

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
                        application_id: Some(resolved.application_id.clone()),
                        tenant_application_id: resolved.tenant_application_id.clone(),
                        installation_epoch: resolved.installation_epoch,
                    });
                    r
                }
                Err(FabricError::DuplicateExecutionClaim { .. }) => {
                    self.ledger.get_run_for_tenant(tenant_id, &run.run_id)?
                }
                Err(e) => {
                    let coord = self
                        .router
                        .get_or_create_coordinator(tenant_id, &pool.pool_id);
                    let _ = coord.release_lease(tenant_id, &lease.lease_id);
                    let _ = self.ledger.transition_run_status(
                        tenant_id,
                        &run.run_id,
                        RunStatus::Rejected,
                        Some(e.to_string()),
                    );
                    self.ledger
                        .invalidate_idempotent_run(tenant_id, &run.run_id);
                    return Err(e);
                }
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
                if !self.queue.contains_run(&entry.tenant_id, &entry.run_id) {
                    self.queue.enqueue(QueueMessage {
                        tenant_id: entry.tenant_id.clone(),
                        run_id: entry.run_id.clone(),
                        application_id: entry
                            .application_id
                            .clone()
                            .or_else(|| Some(APP_ID_FEDERATED_INFERENCE.to_string())),
                        tenant_application_id: entry.tenant_application_id.clone(),
                        installation_epoch: entry.installation_epoch,
                    });
                }
                count += 1;
            }
        }
        Ok(count)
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

    pub fn joyride_stats_for_tenant(
        &self,
        tenant_id: &str,
    ) -> crate::core::joyride::JoyRideCacheStats {
        self.joyride.stats_for_tenant(tenant_id)
    }

    pub fn build_submission_response(run: &ExecutionRun) -> RunSubmissionResponse {
        let status = if matches!(
            run.status,
            RunStatus::Rejected | RunStatus::Failed | RunStatus::Unavailable
        ) {
            "rejected".to_string()
        } else {
            "accepted".to_string()
        };
        RunSubmissionResponse {
            run_id: run.run_id.clone(),
            status,
            run_status: run.status,
            status_url: format!("/v1/runs/{}", run.run_id),
            events_url: format!("/v1/runs/{}/events", run.run_id),
            result_url: format!("/v1/runs/{}/result", run.run_id),
        }
    }
}

/// RAII lease and run-termination guard ensuring worker cancellations, panics, or early
/// returns release shard capacity leases and settle non-terminal runs safely.
pub(crate) struct RunLeaseGuard<'a> {
    fabric: &'a HeavensFabric,
    tenant_id: String,
    pool_id: String,
    run_id: String,
    lease_id: String,
    armed: bool,
}

impl<'a> RunLeaseGuard<'a> {
    pub(crate) fn new(
        fabric: &'a HeavensFabric,
        tenant_id: &str,
        pool_id: &str,
        run_id: &str,
        lease_id: &str,
    ) -> Self {
        Self {
            fabric,
            tenant_id: tenant_id.to_string(),
            pool_id: pool_id.to_string(),
            run_id: run_id.to_string(),
            lease_id: lease_id.to_string(),
            armed: true,
        }
    }

    pub(crate) fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for RunLeaseGuard<'_> {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let coord = self
            .fabric
            .router
            .get_or_create_coordinator(&self.tenant_id, &self.pool_id);
        let _ = coord.release_lease(&self.tenant_id, &self.lease_id);
        if let Ok(run) = self
            .fabric
            .ledger
            .get_run_for_tenant(&self.tenant_id, &self.run_id)
        {
            if !run.status.is_terminal() && run.status != RunStatus::Unknown {
                let _ = self.fabric.ledger.transition_run_status(
                    &self.tenant_id,
                    &self.run_id,
                    RunStatus::Failed,
                    Some("execution aborted before settling".to_string()),
                );
                self.fabric
                    .stream_hub
                    .close_run(&self.tenant_id, &self.run_id);
            }
        }
    }
}
