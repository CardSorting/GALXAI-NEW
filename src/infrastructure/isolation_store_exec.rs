// [LAYER: INFRASTRUCTURE]
//! Execution boundary admission, lease tracking, circuit breakers, and health reporting for `IsolationStore`.

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    CircuitStateView, ExecutionAdmissionLease, FabricError, FailureClassification,
    InferenceTierKind, InstallationLifecycleState, IsolationAttributionEvent,
    IsolationBoundaryKind, RecoveryStatus, ResolvedExecutionBoundary, SharedDependencyKind,
    TenantHealthReport, TenantLifecycleStatus, TenantResourceLimits,
};
use crate::infrastructure::isolation_store::IsolationStore;

impl IsolationStore {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn resolve_execution_boundary_impl(
        &self,
        tenant_id: &str,
        tenant_status: TenantLifecycleStatus,
        tier: InferenceTierKind,
        requested_app_id: Option<&str>,
        requested_inst_id: Option<&str>,
        token_app_id: Option<&str>,
        token_inst_id: Option<&str>,
        current_queue_depth: usize,
        tenant_storage_bytes: u64,
    ) -> Result<ResolvedExecutionBoundary, FabricError> {
        let mut guard = self.state.write();
        if let (Some(tok_app), Some(req_app)) = (token_app_id, requested_app_id) {
            if tok_app != req_app {
                Self::push_event_locked(
                    &mut guard,
                    tenant_id,
                    Some(req_app),
                    requested_inst_id,
                    None,
                    None,
                    IsolationBoundaryKind::Application,
                    FailureClassification::IsolationViolation,
                    RecoveryStatus::Healthy,
                    "execution.admit",
                    "denied",
                    &format!("token scoped to app '{tok_app}' cannot invoke '{req_app}'"),
                );
                return Err(FabricError::CrossApplicationAccess {
                    tenant_id: tenant_id.to_string(),
                    expected_app: tok_app.to_string(),
                    actual_app: req_app.to_string(),
                });
            }
        }
        if let (Some(tok_inst), Some(req_inst)) = (token_inst_id, requested_inst_id) {
            if tok_inst != req_inst {
                Self::push_event_locked(
                    &mut guard,
                    tenant_id,
                    requested_app_id.or(token_app_id),
                    Some(req_inst),
                    None,
                    None,
                    IsolationBoundaryKind::TenantApplication,
                    FailureClassification::IsolationViolation,
                    RecoveryStatus::Healthy,
                    "execution.admit",
                    "denied",
                    &format!(
                        "token scoped to installation '{tok_inst}' cannot invoke '{req_inst}'"
                    ),
                );
                return Err(FabricError::CrossApplicationAccess {
                    tenant_id: tenant_id.to_string(),
                    expected_app: tok_inst.to_string(),
                    actual_app: req_inst.to_string(),
                });
            }
        }

        if !tenant_status.is_executable() {
            Self::push_event_locked(
                &mut guard,
                tenant_id,
                requested_app_id.or(token_app_id),
                requested_inst_id.or(token_inst_id),
                None,
                None,
                IsolationBoundaryKind::Tenant,
                FailureClassification::TenantRestrictedOrSuspended,
                RecoveryStatus::Healthy,
                "execution.admit",
                "rejected",
                &format!("tenant is in status '{}'", tenant_status.as_str()),
            );
            return Err(FabricError::BoundaryUnavailable {
                boundary: "tenant".to_string(),
                entity_id: tenant_id.to_string(),
                state: tenant_status.as_str().to_string(),
                detail: "tenant workspace is suspended or restricted".to_string(),
            });
        }

        let limits = TenantResourceLimits::for_tier(tier);
        if current_queue_depth >= limits.max_queue_depth {
            return Err(FabricError::QuotaExceeded {
                scope: "tenant_queue_depth".to_string(),
                detail: format!(
                    "tenant '{tenant_id}' queue depth {current_queue_depth} reached limit {}",
                    limits.max_queue_depth
                ),
            });
        }
        if tenant_storage_bytes > limits.max_storage_bytes {
            return Err(FabricError::QuotaExceeded {
                scope: "tenant_storage".to_string(),
                detail: format!(
                    "tenant '{tenant_id}' storage usage {tenant_storage_bytes} bytes exceeds limit {}",
                    limits.max_storage_bytes
                ),
            });
        }

        let app_id = requested_app_id
            .or(token_app_id)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("federated-inference")
            .to_string();
        let inst_id = requested_inst_id
            .or(token_inst_id)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);

        let app = guard
            .applications
            .get(&app_id)
            .cloned()
            .ok_or_else(|| FabricError::NotFound(format!("application '{app_id}'")))?;
        Self::ensure_app_visible(&app, tenant_id)?;
        if !app.status.is_executable() {
            Self::push_event_locked(
                &mut guard,
                tenant_id,
                Some(&app_id),
                inst_id.as_deref(),
                None,
                None,
                IsolationBoundaryKind::Application,
                FailureClassification::ApplicationUnavailable,
                RecoveryStatus::Healthy,
                "execution.admit",
                "rejected",
                &format!("application '{app_id}' is {}", app.status.as_str()),
            );
            return Err(FabricError::BoundaryUnavailable {
                boundary: "application".to_string(),
                entity_id: app_id,
                state: app.status.as_str().to_string(),
                detail: "application is currently disabled or retired".to_string(),
            });
        }

        let now = Utc::now();
        if let Some((_, reason)) = guard
            .app_circuits
            .get(&app_id)
            .and_then(|c| c.is_open_at(now))
        {
            return Err(FabricError::BoundaryUnavailable {
                boundary: "application".to_string(),
                entity_id: app_id,
                state: "circuit_open".to_string(),
                detail: reason,
            });
        }
        for dep in &app.dependencies {
            if let Some((_, reason)) = guard.dep_circuits.get(dep).and_then(|c| c.is_open_at(now)) {
                Self::push_event_locked(
                    &mut guard,
                    tenant_id,
                    Some(&app_id),
                    inst_id.as_deref(),
                    None,
                    None,
                    IsolationBoundaryKind::SharedPlatformInfra,
                    FailureClassification::SharedDependencyUnavailable,
                    RecoveryStatus::Healthy,
                    "execution.admit",
                    "circuit_open",
                    &reason,
                );
                return Err(FabricError::BoundaryUnavailable {
                    boundary: "dependency".to_string(),
                    entity_id: dep.as_str().to_string(),
                    state: "circuit_open".to_string(),
                    detail: reason,
                });
            }
        }

        let mut allowed_pool_ids = Vec::new();
        let mut installation_epoch = None;
        if let Some(ref iid) = inst_id {
            let inst = match guard
                .installations
                .get(&(tenant_id.to_string(), iid.clone()))
            {
                Some(i) => i.clone(),
                None => {
                    return Err(Self::check_foreign_installation_error(
                        &mut guard,
                        tenant_id,
                        iid,
                        "execution.admit",
                    ));
                }
            };
            if inst.application_id != app_id {
                return Err(FabricError::CrossApplicationAccess {
                    tenant_id: tenant_id.to_string(),
                    expected_app: inst.application_id,
                    actual_app: app_id,
                });
            }
            if !inst.lifecycle_state.is_executable() {
                let class = match inst.lifecycle_state {
                    InstallationLifecycleState::Quarantined => {
                        FailureClassification::InstallationQuarantined
                    }
                    InstallationLifecycleState::Suspended => {
                        FailureClassification::InstallationSuspended
                    }
                    _ => FailureClassification::InstallationMisconfigured,
                };
                Self::push_event_locked(
                    &mut guard,
                    tenant_id,
                    Some(&app_id),
                    Some(iid),
                    None,
                    None,
                    IsolationBoundaryKind::TenantApplication,
                    class,
                    inst.recovery_status,
                    "execution.admit",
                    "rejected",
                    &format!("installation is '{}'", inst.lifecycle_state.as_str()),
                );
                return Err(FabricError::BoundaryUnavailable {
                    boundary: "tenant_application".to_string(),
                    entity_id: iid.clone(),
                    state: inst.lifecycle_state.as_str().to_string(),
                    detail: inst
                        .last_failure_reason
                        .unwrap_or_else(|| "installation is not active".to_string()),
                });
            }
            let today = Self::today_key(now);
            let (runs_used, tokens_used) = guard
                .daily_inst_usage
                .get(&(tenant_id.to_string(), iid.clone(), today))
                .copied()
                .unwrap_or((0, 0));
            if let Some(run_cap) = inst.resource_limits.daily_run_limit {
                if runs_used >= run_cap {
                    return Err(FabricError::QuotaExceeded {
                        scope: "installation_daily_runs".to_string(),
                        detail: format!(
                            "installation '{iid}' reached daily run limit of {run_cap}"
                        ),
                    });
                }
            }
            if let Some(tok_cap) = inst.resource_limits.daily_token_limit {
                if tokens_used >= tok_cap {
                    return Err(FabricError::QuotaExceeded {
                        scope: "installation_daily_tokens".to_string(),
                        detail: format!(
                            "installation '{iid}' reached daily token limit of {tok_cap}"
                        ),
                    });
                }
            }
            allowed_pool_ids = inst.allowed_pool_ids;
            installation_epoch = Some(inst.generation_epoch);
        }

        Ok(ResolvedExecutionBoundary {
            tenant_id: tenant_id.to_string(),
            application_id: app_id,
            tenant_application_id: inst_id,
            installation_epoch,
            allowed_pool_ids,
        })
    }

    pub(crate) fn verify_and_acquire_execution_lease_impl(
        &self,
        tenant_id: &str,
        tenant_status: TenantLifecycleStatus,
        tier: InferenceTierKind,
        application_id: &str,
        tenant_application_id: Option<&str>,
        expected_epoch: Option<u64>,
    ) -> Result<ExecutionAdmissionLease, FabricError> {
        let mut guard = self.state.write();
        if !tenant_status.is_executable() {
            return Err(FabricError::BoundaryUnavailable {
                boundary: "tenant".to_string(),
                entity_id: tenant_id.to_string(),
                state: tenant_status.as_str().to_string(),
                detail: "tenant suspended or restricted before worker execution".to_string(),
            });
        }
        let app = guard
            .applications
            .get(application_id)
            .cloned()
            .ok_or_else(|| FabricError::NotFound(format!("application '{application_id}'")))?;
        if !app.status.is_executable() {
            return Err(FabricError::BoundaryUnavailable {
                boundary: "application".to_string(),
                entity_id: application_id.to_string(),
                state: app.status.as_str().to_string(),
                detail: "application unavailable before worker execution".to_string(),
            });
        }
        let now = Utc::now();
        if let Some((_, reason)) = guard
            .app_circuits
            .get(application_id)
            .and_then(|c| c.is_open_at(now))
        {
            return Err(FabricError::BoundaryUnavailable {
                boundary: "application".to_string(),
                entity_id: application_id.to_string(),
                state: "circuit_open".to_string(),
                detail: reason,
            });
        }
        for dep in &app.dependencies {
            if let Some((_, reason)) = guard.dep_circuits.get(dep).and_then(|c| c.is_open_at(now)) {
                return Err(FabricError::BoundaryUnavailable {
                    boundary: "dependency".to_string(),
                    entity_id: dep.as_str().to_string(),
                    state: "circuit_open".to_string(),
                    detail: reason,
                });
            }
        }
        let tenant_limits = TenantResourceLimits::for_tier(tier);
        let cur_ten = *guard.active_tenant_runs.get(tenant_id).unwrap_or(&0);
        if cur_ten >= tenant_limits.max_concurrent_runs {
            return Err(FabricError::NoAvailableCapacity {
                pool_id: format!("tenant:{tenant_id}"),
            });
        }
        let cur_app = *guard.active_app_runs.get(application_id).unwrap_or(&0);
        if cur_app >= app.resource_budget.max_global_concurrency.max(1) {
            return Err(FabricError::NoAvailableCapacity {
                pool_id: format!("app:{application_id}"),
            });
        }
        if let Some(iid) = tenant_application_id {
            let inst = guard
                .installations
                .get(&(tenant_id.to_string(), iid.to_string()))
                .ok_or_else(|| FabricError::NotFound(format!("installation '{iid}'")))?;
            if !inst.lifecycle_state.is_executable() {
                return Err(FabricError::BoundaryUnavailable {
                    boundary: "tenant_application".to_string(),
                    entity_id: iid.to_string(),
                    state: inst.lifecycle_state.as_str().to_string(),
                    detail: "installation stopped or quarantined before execution".to_string(),
                });
            }
            if let Some(epoch) = expected_epoch {
                if inst.generation_epoch != epoch {
                    return Err(FabricError::BoundaryUnavailable {
                        boundary: "tenant_application".to_string(),
                        entity_id: iid.to_string(),
                        state: "stale_epoch".to_string(),
                        detail: format!(
                            "queued epoch {epoch} superseded by current epoch {}",
                            inst.generation_epoch
                        ),
                    });
                }
            }
            let cur_inst = *guard
                .active_inst_runs
                .get(&(tenant_id.to_string(), iid.to_string()))
                .unwrap_or(&0);
            if cur_inst >= inst.resource_limits.max_concurrency.max(1) {
                return Err(FabricError::NoAvailableCapacity {
                    pool_id: format!("inst:{iid}"),
                });
            }
            *guard
                .active_inst_runs
                .entry((tenant_id.to_string(), iid.to_string()))
                .or_insert(0) += 1;
        }
        *guard
            .active_tenant_runs
            .entry(tenant_id.to_string())
            .or_insert(0) += 1;
        *guard
            .active_app_runs
            .entry(application_id.to_string())
            .or_insert(0) += 1;

        let lease = ExecutionAdmissionLease {
            lease_token: format!("exl_{}", Uuid::new_v4().simple()),
            tenant_id: tenant_id.to_string(),
            application_id: application_id.to_string(),
            tenant_application_id: tenant_application_id.map(ToString::to_string),
            installation_epoch: expected_epoch,
        };
        guard
            .leases
            .insert(lease.lease_token.clone(), lease.clone());
        Ok(lease)
    }

    pub(crate) fn release_execution_lease_impl(
        &self,
        lease: &ExecutionAdmissionLease,
        succeeded: bool,
        tokens_consumed: u64,
        failure_classification: Option<FailureClassification>,
        failure_reason: Option<&str>,
    ) {
        let mut guard = self.state.write();
        if guard.leases.remove(&lease.lease_token).is_none() {
            return;
        }
        if let Some(v) = guard.active_tenant_runs.get_mut(&lease.tenant_id) {
            *v = v.saturating_sub(1);
        }
        if let Some(v) = guard.active_app_runs.get_mut(&lease.application_id) {
            *v = v.saturating_sub(1);
        }
        if let Some(ref iid) = lease.tenant_application_id {
            if let Some(v) = guard
                .active_inst_runs
                .get_mut(&(lease.tenant_id.clone(), iid.clone()))
            {
                *v = v.saturating_sub(1);
            }
        }
        let now = Utc::now();
        let today = Self::today_key(now);
        let app_day = guard
            .daily_app_usage
            .entry((lease.application_id.clone(), today.clone()))
            .or_insert((0, 0));
        app_day.0 = app_day.0.saturating_add(1);
        app_day.1 = app_day.1.saturating_add(tokens_consumed);

        if let Some(ref iid) = lease.tenant_application_id {
            let inst_day = guard
                .daily_inst_usage
                .entry((lease.tenant_id.clone(), iid.clone(), today))
                .or_insert((0, 0));
            inst_day.0 = inst_day.0.saturating_add(1);
            inst_day.1 = inst_day.1.saturating_add(tokens_consumed);

            if let Some(inst) = guard
                .installations
                .get_mut(&(lease.tenant_id.clone(), iid.clone()))
            {
                if succeeded {
                    inst.record_success(now);
                } else {
                    let class = failure_classification
                        .unwrap_or(FailureClassification::InstallationRuntimeFailure);
                    let reason = failure_reason.unwrap_or("runtime execution failed");
                    let quarantined_now = inst.record_failure(class, reason, now);
                    if quarantined_now {
                        Self::push_event_locked(
                            &mut guard,
                            &lease.tenant_id,
                            Some(&lease.application_id),
                            Some(iid),
                            None,
                            None,
                            IsolationBoundaryKind::TenantApplication,
                            FailureClassification::InstallationQuarantined,
                            RecoveryStatus::QuarantinedPendingOperator,
                            "installation.auto_quarantine",
                            "quarantined",
                            reason,
                        );
                    }
                }
            }
        }

        let budget = guard
            .applications
            .get(&lease.application_id)
            .map(|a| a.resource_budget.clone())
            .unwrap_or_default();
        if succeeded {
            if let Some(tr) = guard.app_circuits.get_mut(&lease.application_id) {
                tr.reset();
            }
        } else if matches!(
            failure_classification,
            Some(
                FailureClassification::ApplicationDefect
                    | FailureClassification::ApplicationUnavailable
            )
        ) {
            let tr = guard
                .app_circuits
                .entry(lease.application_id.clone())
                .or_default();
            tr.record_failure(
                budget.circuit_failure_threshold,
                budget.circuit_cooldown_secs,
                failure_reason.unwrap_or("application circuit opened"),
                now,
            );
        }
        self.persist_locked(&guard);
    }

    pub(crate) fn list_attribution_events_impl(
        &self,
        tenant_id: &str,
        application_id: Option<&str>,
        tenant_application_id: Option<&str>,
    ) -> Vec<IsolationAttributionEvent> {
        let guard = self.state.read();
        guard
            .events
            .get(tenant_id)
            .map(|list| {
                list.iter()
                    .filter(|ev| {
                        application_id.is_none_or(|a| ev.application_id.as_deref() == Some(a))
                            && tenant_application_id
                                .is_none_or(|i| ev.tenant_application_id.as_deref() == Some(i))
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(crate) fn get_tenant_health_impl(
        &self,
        tenant_id: &str,
        tenant_status: TenantLifecycleStatus,
        tier: InferenceTierKind,
        queue_depth: usize,
        storage_bytes_used: u64,
    ) -> TenantHealthReport {
        let guard = self.state.read();
        let active_installations = guard
            .installations
            .values()
            .filter(|i| i.tenant_id == tenant_id && i.lifecycle_state.is_executable())
            .count();
        let quarantined_installations = guard
            .installations
            .values()
            .filter(|i| {
                i.tenant_id == tenant_id
                    && i.lifecycle_state == InstallationLifecycleState::Quarantined
            })
            .count();
        TenantHealthReport {
            tenant_id: tenant_id.to_string(),
            status: tenant_status,
            active_concurrent_runs: *guard.active_tenant_runs.get(tenant_id).unwrap_or(&0),
            active_installations,
            quarantined_installations,
            queue_depth,
            storage_bytes_used,
            limits: TenantResourceLimits::for_tier(tier),
            recent_isolation_violations: *guard.tenant_violations.get(tenant_id).unwrap_or(&0),
            recent_failures: *guard.tenant_failures.get(tenant_id).unwrap_or(&0),
        }
    }

    pub(crate) fn trip_dependency_circuit_impl(
        &self,
        dep: SharedDependencyKind,
        cooldown_secs: u64,
        reason: &str,
    ) {
        let mut guard = self.state.write();
        guard
            .dep_circuits
            .entry(dep)
            .or_default()
            .trip(cooldown_secs, reason, Utc::now());
    }

    pub(crate) fn reset_dependency_circuit_impl(&self, dep: SharedDependencyKind) {
        let mut guard = self.state.write();
        guard.dep_circuits.entry(dep).or_default().reset();
    }

    pub(crate) fn check_dependency_circuit_impl(
        &self,
        dep: SharedDependencyKind,
    ) -> Result<(), FabricError> {
        let guard = self.state.read();
        if let Some((_, reason)) = guard
            .dep_circuits
            .get(&dep)
            .and_then(|c| c.is_open_at(Utc::now()))
        {
            return Err(FabricError::BoundaryUnavailable {
                boundary: "dependency".to_string(),
                entity_id: dep.as_str().to_string(),
                state: "circuit_open".to_string(),
                detail: reason,
            });
        }
        Ok(())
    }

    pub(crate) fn get_dependency_circuit_state_impl(
        &self,
        dep: SharedDependencyKind,
    ) -> CircuitStateView {
        let guard = self.state.read();
        guard
            .dep_circuits
            .get(&dep)
            .map(|c| c.view_at(Utc::now()))
            .unwrap_or_default()
    }
}
