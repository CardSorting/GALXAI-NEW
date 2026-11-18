// [LAYER: CORE]
//! Crash recovery, unknown-run reconciliation, event replay, and result retrieval for `HeavensFabric`.

use crate::core::joyride::{
    ExecutionIdentityV1, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability,
    JoyRideInvalidationReason, JoyRideSafetyClassification, JoyRideSetMetadata,
};
use crate::core::stream_queue::QueueMessage;
use crate::domain::{
    ExecutionRun, FabricError, FailureClassification, IsolationBoundaryKind, NormalizedResult,
    RecoveryStatus, RunEvent, RunStatus, RunSubmissionRequest,
};
use crate::execution::HeavensFabric;
use crate::storage::R2ObjectStore;

impl HeavensFabric {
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
        let _ = self.router.sweep_all_expired_leases(600);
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
                        if !self.queue.contains_run(tenant_id, run_id) {
                            self.queue.enqueue(QueueMessage {
                                tenant_id: tenant_id.clone(),
                                run_id: run_id.clone(),
                                application_id: dispatched_run.application_id.clone(),
                                tenant_application_id: dispatched_run.tenant_application_id.clone(),
                                installation_epoch: dispatched_run.installation_epoch,
                            });
                        }
                        recovered.push(dispatched_run);
                    }
                }
                RunStatus::Streaming
                | RunStatus::Dispatched
                | RunStatus::Reserved
                | RunStatus::Finalizing
                | RunStatus::Reconciling => {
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
                        let terminal_ev = RunEvent {
                            id: self.stream_hub.next_sequence(tenant_id, run_id),
                            event: "run.completed".to_string(),
                            data: serde_json::json!({
                                "result_url": format!("/v1/runs/{run_id}/result"),
                                "recovered": true,
                            }),
                            created_at: chrono::Utc::now(),
                        };
                        let _ = self.r2.store_event_segment(tenant_id, run_id, &terminal_ev);
                        self.stream_hub.publish(tenant_id, run_id, terminal_ev);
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
                        let unknown_ev = RunEvent {
                            id: self.stream_hub.next_sequence(tenant_id, run_id),
                            event: "run.unknown".to_string(),
                            data: serde_json::json!({
                                "error": "runner restarted during in-flight execution; awaiting reconciliation",
                                "status": "Unknown",
                            }),
                            created_at: chrono::Utc::now(),
                        };
                        let _ = self.r2.store_event_segment(tenant_id, run_id, &unknown_ev);
                        self.stream_hub.publish(tenant_id, run_id, unknown_ev);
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
                if let Ok(input_messages) = self.r2.load_input(tenant_id, run_id) {
                    let req_for_id = RunSubmissionRequest {
                        model: res.model.clone(),
                        provider: run.requested_provider,
                        pool_id: run.requested_pool_id.clone(),
                        required_capabilities: run.required_capabilities.clone(),
                        input: input_messages,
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
                    let boundary_scope = Self::boundary_scope_key(
                        run.application_id.as_deref(),
                        run.tenant_application_id.as_deref(),
                    );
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
                            approval_boundary_id: boundary_scope,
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
            }

            self.record_tenant_efficiency(tenant_id, |m| m.storage_operations_avoided += 1);
            self.record_failure_attribution(
                tenant_id,
                run.application_id.as_deref(),
                run.tenant_application_id.as_deref(),
                Some(run_id),
                IsolationBoundaryKind::TenantApplication,
                FailureClassification::UpstreamTimeoutAmbiguous,
                RecoveryStatus::Recovered,
                "run.reconcile",
                "succeeded",
                "reconciled unknown run with persisted result",
            );
            let completed_ev = RunEvent {
                id: self.stream_hub.next_sequence(tenant_id, run_id),
                event: "run.completed".to_string(),
                data: serde_json::json!({
                    "result_url": format!("/v1/runs/{run_id}/result"),
                    "reconciled": true,
                }),
                created_at: chrono::Utc::now(),
            };
            let _ = self
                .r2
                .store_event_segment(tenant_id, run_id, &completed_ev);
            self.stream_hub.publish(tenant_id, run_id, completed_ev);
            self.stream_hub.close_run(tenant_id, run_id);

            Ok(settled)
        } else {
            let failed = self.ledger.transition_run_status(
                tenant_id,
                run_id,
                RunStatus::Failed,
                Some("reconciled as failed: provider confirmed no completion".to_string()),
            )?;
            let failed_ev = RunEvent {
                id: self.stream_hub.next_sequence(tenant_id, run_id),
                event: "run.failed".to_string(),
                data: serde_json::json!({
                    "error": "reconciled as failed: provider confirmed no completion",
                    "status": "Failed",
                }),
                created_at: chrono::Utc::now(),
            };
            let _ = self.r2.store_event_segment(tenant_id, run_id, &failed_ev);
            self.stream_hub.publish(tenant_id, run_id, failed_ev);
            self.stream_hub.close_run(tenant_id, run_id);
            Ok(failed)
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
}
