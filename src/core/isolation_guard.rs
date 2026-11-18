// [LAYER: CORE]
//! Three-boundary execution guard, resource fencing, and tenant efficiency attribution.

use crate::core::joyride::{JoyRideInvalidateTarget, JoyRideInvalidationReason};
use crate::domain::types::{
    ExecutionAdmissionLease, ExecutionRun, FabricError, FailureClassification,
    InfrastructureEfficiencyMetrics, InstallationLifecycleState, IsolationBoundaryKind,
    PlatformAuthPrincipal, RecoveryStatus, RunStatus, APP_ID_FEDERATED_INFERENCE,
};
use crate::execution::HeavensFabric;

impl HeavensFabric {
    /// Returns canonical cache/single-flight scope key isolated by application and installation.
    pub fn boundary_scope_key(
        application_id: Option<&str>,
        tenant_application_id: Option<&str>,
    ) -> String {
        let app = application_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(APP_ID_FEDERATED_INFERENCE);
        let inst = tenant_application_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("");
        if inst.is_empty() && app == APP_ID_FEDERATED_INFERENCE {
            String::new()
        } else {
            format!("{app}:{inst}")
        }
    }

    /// Enforces bearer token application and installation pinning when accessing a run or artifact.
    pub fn enforce_token_scope_for_run(
        &self,
        principal: &PlatformAuthPrincipal,
        run: &ExecutionRun,
    ) -> Result<(), FabricError> {
        let run_app = run
            .application_id
            .as_deref()
            .unwrap_or(APP_ID_FEDERATED_INFERENCE);
        if let Some(ref tok_app) = principal.application_id {
            if run_app != tok_app {
                self.record_failure_attribution(
                    &principal.tenant_id,
                    Some(run_app),
                    run.tenant_application_id.as_deref(),
                    Some(&run.run_id),
                    IsolationBoundaryKind::Application,
                    FailureClassification::IsolationViolation,
                    RecoveryStatus::Healthy,
                    "run.read",
                    "denied",
                    &format!("token scoped to app '{tok_app}' denied access to run '{run_app}'"),
                );
                return Err(FabricError::CrossApplicationAccess {
                    tenant_id: principal.tenant_id.clone(),
                    expected_app: tok_app.clone(),
                    actual_app: run_app.to_string(),
                });
            }
        }
        if let Some(ref tok_inst) = principal.tenant_application_id {
            if run.tenant_application_id.as_deref() != Some(tok_inst.as_str()) {
                let actual = run
                    .tenant_application_id
                    .clone()
                    .unwrap_or_else(|| "unscoped".to_string());
                self.record_failure_attribution(
                    &principal.tenant_id,
                    Some(run_app),
                    run.tenant_application_id.as_deref(),
                    Some(&run.run_id),
                    IsolationBoundaryKind::TenantApplication,
                    FailureClassification::IsolationViolation,
                    RecoveryStatus::Healthy,
                    "run.read",
                    "denied",
                    &format!(
                        "token scoped to installation '{tok_inst}' denied access to '{actual}'"
                    ),
                );
                return Err(FabricError::CrossApplicationAccess {
                    tenant_id: principal.tenant_id.clone(),
                    expected_app: tok_inst.clone(),
                    actual_app: actual,
                });
            }
        }
        Ok(())
    }

    /// Evicts JoyRide entries, aborts SingleFlight waiters, purges queued dispatch messages,
    /// and rejects non-streaming pending runs when a Tenant or Installation boundary is fenced.
    pub fn fence_boundary_resources(
        &self,
        tenant_id: &str,
        application_id: Option<&str>,
        tenant_application_id: Option<&str>,
        reason: &str,
    ) -> usize {
        let mut affected = 0usize;
        if let Some(inst_id) = tenant_application_id {
            let scope = Self::boundary_scope_key(application_id, Some(inst_id));
            affected += self.joyride.invalidate_boundary(tenant_id, &scope);
            affected += self
                .single_flight
                .abort_for_scope(tenant_id, &scope, reason);
        } else {
            affected += self.joyride.invalidate(JoyRideInvalidateTarget {
                scope: None,
                cache_kind: None,
                owner_task_id: Some(tenant_id.to_string()),
                workspace_fingerprint: None,
                approval_boundary_id: None,
                reason: Some(JoyRideInvalidationReason::ApprovalBoundaryChanged),
            });
            affected += self.single_flight.abort_for_scope(tenant_id, "", reason);
        }
        let dropped =
            self.queue
                .cancel_queued_for_boundary(tenant_id, application_id, tenant_application_id);
        affected += dropped.len();
        affected += self.ledger.cancel_pending_runs_for_boundary(
            tenant_id,
            application_id,
            tenant_application_id,
            reason,
        );
        affected
    }

    /// Updates both global and per-tenant efficiency metrics cleanly under isolated locks.
    pub fn record_tenant_efficiency(
        &self,
        tenant_id: &str,
        f: impl Fn(&mut InfrastructureEfficiencyMetrics),
    ) {
        {
            let mut global = self.efficiency_metrics.write();
            f(&mut global);
        }
        {
            let mut per_tenant = self.tenant_efficiency_metrics.write();
            let entry = per_tenant.entry(tenant_id.to_string()).or_default();
            f(entry);
        }
    }

    pub fn efficiency_metrics_for_tenant(
        &self,
        tenant_id: &str,
    ) -> InfrastructureEfficiencyMetrics {
        self.tenant_efficiency_metrics
            .read()
            .get(tenant_id)
            .cloned()
            .unwrap_or_default()
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_failure_attribution(
        &self,
        tenant_id: &str,
        application_id: Option<&str>,
        tenant_application_id: Option<&str>,
        run_id: Option<&str>,
        boundary: IsolationBoundaryKind,
        class: FailureClassification,
        recovery: RecoveryStatus,
        action: &str,
        outcome: &str,
        detail: &str,
    ) {
        self.isolation.record_attribution_event(
            tenant_id,
            application_id,
            tenant_application_id,
            run_id,
            None,
            boundary,
            class,
            recovery,
            action,
            outcome,
            detail,
        );
    }

    pub(crate) fn settle_pre_claim_boundary_rejection(
        &self,
        tenant_id: &str,
        run_id: &str,
        err: &FabricError,
    ) {
        if let Ok(run) = self.ledger.get_run_for_tenant(tenant_id, run_id) {
            if let (Some(ref pid), Some(ref lid)) = (&run.pool_id, &run.lease_id) {
                let coord = self.router.get_or_create_coordinator(tenant_id, pid);
                let _ = coord.release_lease(tenant_id, lid);
            }
            if !run.status.is_terminal() && run.status != RunStatus::Unknown {
                let target = if run.status.can_transition_to(RunStatus::Rejected) {
                    RunStatus::Rejected
                } else {
                    RunStatus::Failed
                };
                let _ = self.ledger.transition_run_status(
                    tenant_id,
                    run_id,
                    target,
                    Some(err.to_string()),
                );
                self.ledger.invalidate_idempotent_run(tenant_id, run_id);
                self.publish_terminal_failure_event(tenant_id, run_id, &err.to_string(), false);
            }
        }
    }
}

/// RAII concurrency/budget guard for an active Tenant/Application/Installation execution lease.
pub(crate) struct ExecutionBoundaryLeaseGuard<'a> {
    fabric: &'a HeavensFabric,
    lease: Option<ExecutionAdmissionLease>,
}

impl<'a> ExecutionBoundaryLeaseGuard<'a> {
    pub(crate) fn new(fabric: &'a HeavensFabric, lease: ExecutionAdmissionLease) -> Self {
        Self {
            fabric,
            lease: Some(lease),
        }
    }

    pub(crate) fn finish(
        mut self,
        succeeded: bool,
        tokens_consumed: u64,
        classification: Option<FailureClassification>,
        reason: Option<&str>,
    ) {
        if let Some(lease) = self.lease.take() {
            Self::release_and_fence_if_quarantined(
                self.fabric,
                &lease,
                succeeded,
                tokens_consumed,
                classification,
                reason,
            );
        }
    }

    fn release_and_fence_if_quarantined(
        fabric: &HeavensFabric,
        lease: &ExecutionAdmissionLease,
        succeeded: bool,
        tokens_consumed: u64,
        classification: Option<FailureClassification>,
        reason: Option<&str>,
    ) {
        fabric.isolation.release_execution_lease(
            lease,
            succeeded,
            tokens_consumed,
            classification,
            reason,
        );
        if !succeeded {
            if let Some(ref iid) = lease.tenant_application_id {
                if let Ok(inst) = fabric.isolation.get_installation(&lease.tenant_id, iid) {
                    if inst.lifecycle_state == InstallationLifecycleState::Quarantined {
                        let _ = fabric.fence_boundary_resources(
                            &lease.tenant_id,
                            Some(&lease.application_id),
                            Some(iid),
                            inst.last_failure_reason
                                .as_deref()
                                .unwrap_or("auto-quarantined due to repeated runtime failures"),
                        );
                    }
                }
            }
        }
    }
}

impl Drop for ExecutionBoundaryLeaseGuard<'_> {
    fn drop(&mut self) {
        if let Some(lease) = self.lease.take() {
            Self::release_and_fence_if_quarantined(
                self.fabric,
                &lease,
                false,
                0,
                Some(FailureClassification::InstallationRuntimeFailure),
                Some("execution aborted before explicit boundary settlement"),
            );
        }
    }
}
