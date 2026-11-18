// [LAYER: INFRASTRUCTURE]
//! Persistent 3-boundary Isolation & Fault-Domain Registry implementing `IIsolationRegistry`.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::interfaces::IIsolationRegistry;
use crate::domain::types::{
    builtin_platform_applications, ApplicationDefinition, ApplicationHealthReport,
    ApplicationLifecycleStatus, ApplicationOwnerScope, CircuitStateView, CreateInstallationRequest,
    ExecutionAdmissionLease, FabricError, FailureClassification, InferenceTierKind,
    InstallationHealthReport, InstallationLifecycleAction, IsolationAttributionEvent,
    IsolationBoundaryKind, RecoveryStatus, RegisterApplicationRequest, ResolvedExecutionBoundary,
    SharedDependencyKind, TenantApplicationInstallation, TenantHealthReport, TenantLifecycleStatus,
    UpdateInstallationConfigRequest,
};
use crate::plumbing::sync::SharedState;

const MAX_ISOLATION_EVENTS_PER_TENANT: usize = 500;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct CircuitTracker {
    pub(crate) consecutive_failures: u32,
    pub(crate) total_failures: u64,
    pub(crate) open_until: Option<DateTime<Utc>>,
    pub(crate) half_open: bool,
    pub(crate) reason: String,
}

impl CircuitTracker {
    pub(crate) fn view_at(&self, now: DateTime<Utc>) -> CircuitStateView {
        if let Some(until) = self.open_until {
            if now < until {
                return CircuitStateView::Open {
                    until,
                    reason: self.reason.clone(),
                };
            }
            return CircuitStateView::HalfOpen;
        }
        if self.half_open {
            CircuitStateView::HalfOpen
        } else {
            CircuitStateView::Closed
        }
    }

    pub(crate) fn is_open_at(&self, now: DateTime<Utc>) -> Option<(DateTime<Utc>, String)> {
        if let Some(until) = self.open_until {
            if now < until {
                return Some((until, self.reason.clone()));
            }
        }
        None
    }

    pub(crate) fn trip(&mut self, cooldown_secs: u64, reason: &str, now: DateTime<Utc>) {
        self.open_until = Some(now + Duration::seconds(cooldown_secs.max(1) as i64));
        self.half_open = false;
        self.reason = reason.chars().take(240).collect();
    }

    pub(crate) fn reset(&mut self) {
        self.consecutive_failures = 0;
        self.open_until = None;
        self.half_open = false;
        self.reason.clear();
    }

    pub(crate) fn record_failure(
        &mut self,
        threshold: u32,
        cooldown_secs: u64,
        reason: &str,
        now: DateTime<Utc>,
    ) {
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        self.total_failures = self.total_failures.saturating_add(1);
        if self.consecutive_failures >= threshold.max(1) {
            self.trip(cooldown_secs, reason, now);
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct PersistedIsolationSnapshot {
    applications: HashMap<String, ApplicationDefinition>,
    installations: Vec<TenantApplicationInstallation>,
    events: HashMap<String, Vec<IsolationAttributionEvent>>,
}

#[derive(Debug, Default)]
pub(crate) struct IsolationState {
    pub(crate) applications: HashMap<String, ApplicationDefinition>,
    pub(crate) installations: HashMap<(String, String), TenantApplicationInstallation>,
    pub(crate) events: HashMap<String, Vec<IsolationAttributionEvent>>,
    pub(crate) app_circuits: HashMap<String, CircuitTracker>,
    pub(crate) dep_circuits: HashMap<SharedDependencyKind, CircuitTracker>,
    pub(crate) active_tenant_runs: HashMap<String, usize>,
    pub(crate) active_app_runs: HashMap<String, usize>,
    pub(crate) active_inst_runs: HashMap<(String, String), usize>,
    pub(crate) daily_app_usage: HashMap<(String, String), (u64, u64)>,
    pub(crate) daily_inst_usage: HashMap<(String, String, String), (u64, u64)>,
    pub(crate) leases: HashMap<String, ExecutionAdmissionLease>,
    pub(crate) tenant_violations: HashMap<String, u64>,
    pub(crate) tenant_failures: HashMap<String, u64>,
}

#[derive(Clone)]
pub struct IsolationStore {
    pub(crate) state: SharedState<IsolationState>,
    persist_path: Option<PathBuf>,
    write_lock: Arc<std::sync::Mutex<()>>,
}

impl Default for IsolationStore {
    fn default() -> Self {
        Self::new()
    }
}

impl IsolationStore {
    pub fn new() -> Self {
        let mut init = IsolationState::default();
        for app in builtin_platform_applications(Utc::now()) {
            init.applications.insert(app.application_id.clone(), app);
        }
        Self {
            state: SharedState::new(init),
            persist_path: None,
            write_lock: Arc::new(std::sync::Mutex::new(())),
        }
    }

    pub fn open(data_dir: impl Into<PathBuf>) -> Result<Self, FabricError> {
        let dir = data_dir.into();
        fs::create_dir_all(&dir).map_err(|e| {
            FabricError::Internal(format!("failed to create isolation directory: {e}"))
        })?;
        let path = dir.join("isolation_state.json");
        let mut init = IsolationState::default();
        for app in builtin_platform_applications(Utc::now()) {
            init.applications.insert(app.application_id.clone(), app);
        }
        if path.exists() {
            let raw = fs::read(&path).map_err(|e| {
                FabricError::Internal(format!("failed to read isolation state: {e}"))
            })?;
            let snap: PersistedIsolationSnapshot = serde_json::from_slice(&raw).map_err(|e| {
                FabricError::Internal(format!("corrupt isolation state snapshot: {e}"))
            })?;
            for (k, v) in snap.applications {
                init.applications.insert(k, v);
            }
            for inst in snap.installations {
                init.installations.insert(
                    (inst.tenant_id.clone(), inst.tenant_application_id.clone()),
                    inst,
                );
            }
            init.events = snap.events;
        }
        Ok(Self {
            state: SharedState::new(init),
            persist_path: Some(path),
            write_lock: Arc::new(std::sync::Mutex::new(())),
        })
    }

    pub(crate) fn persist_locked(&self, guard: &IsolationState) {
        let Some(ref path) = self.persist_path else {
            return;
        };
        let _io_guard = self
            .write_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let snap = PersistedIsolationSnapshot {
            applications: guard.applications.clone(),
            installations: guard.installations.values().cloned().collect(),
            events: guard.events.clone(),
        };
        if let Ok(bytes) = serde_json::to_vec(&snap) {
            let tmp = path.with_extension(format!("tmp.{}", Uuid::new_v4().simple()));
            if fs::write(&tmp, bytes).is_ok() {
                let _ = fs::rename(&tmp, path);
            } else {
                let _ = fs::remove_file(&tmp);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn push_event_locked(
        guard: &mut IsolationState,
        tenant_id: &str,
        application_id: Option<&str>,
        tenant_application_id: Option<&str>,
        execution_id: Option<&str>,
        job_id: Option<&str>,
        boundary: IsolationBoundaryKind,
        classification: FailureClassification,
        recovery_status: RecoveryStatus,
        action: &str,
        outcome: &str,
        detail: &str,
    ) {
        if classification == FailureClassification::IsolationViolation
            || classification == FailureClassification::AuthorizationDenied
        {
            *guard
                .tenant_violations
                .entry(tenant_id.to_string())
                .or_insert(0) += 1;
        } else if classification != FailureClassification::None && outcome == "failed" {
            *guard
                .tenant_failures
                .entry(tenant_id.to_string())
                .or_insert(0) += 1;
        }
        let list = guard.events.entry(tenant_id.to_string()).or_default();
        list.insert(
            0,
            IsolationAttributionEvent {
                event_id: format!("iso_{}", Uuid::new_v4().simple()),
                tenant_id: tenant_id.to_string(),
                application_id: application_id.map(ToString::to_string),
                tenant_application_id: tenant_application_id.map(ToString::to_string),
                execution_id: execution_id.map(ToString::to_string),
                job_id: job_id.map(ToString::to_string),
                boundary,
                classification,
                recovery_status,
                action: action.to_string(),
                outcome: outcome.to_string(),
                detail: detail.chars().take(400).collect(),
                created_at: Utc::now(),
            },
        );
        if list.len() > MAX_ISOLATION_EVENTS_PER_TENANT {
            list.truncate(MAX_ISOLATION_EVENTS_PER_TENANT);
        }
    }

    pub(crate) fn ensure_app_visible(
        app: &ApplicationDefinition,
        tenant_id: &str,
    ) -> Result<(), FabricError> {
        if let ApplicationOwnerScope::TenantOwned {
            ref owner_tenant_id,
        } = app.owner_scope
        {
            if owner_tenant_id != tenant_id {
                return Err(FabricError::CrossTenantAccess {
                    expected: owner_tenant_id.clone(),
                    actual: tenant_id.to_string(),
                });
            }
        }
        Ok(())
    }

    pub(crate) fn check_foreign_installation_error(
        guard: &mut IsolationState,
        tenant_id: &str,
        tenant_application_id: &str,
        action: &str,
    ) -> FabricError {
        if let Some(foreign) = guard
            .installations
            .values()
            .find(|i| i.tenant_application_id == tenant_application_id)
            .cloned()
        {
            Self::push_event_locked(
                guard,
                tenant_id,
                Some(&foreign.application_id),
                Some(tenant_application_id),
                None,
                None,
                IsolationBoundaryKind::TenantApplication,
                FailureClassification::IsolationViolation,
                RecoveryStatus::Healthy,
                action,
                "denied",
                "cross-tenant installation access denied",
            );
            return FabricError::CrossTenantAccess {
                expected: foreign.tenant_id,
                actual: tenant_id.to_string(),
            };
        }
        FabricError::NotFound(format!("installation '{tenant_application_id}'"))
    }

    pub(crate) fn today_key(now: DateTime<Utc>) -> String {
        now.format("%Y-%m-%d").to_string()
    }
}

impl IIsolationRegistry for IsolationStore {
    fn register_application(
        &self,
        owner: ApplicationOwnerScope,
        req: RegisterApplicationRequest,
    ) -> Result<ApplicationDefinition, FabricError> {
        self.register_application_impl(owner, req)
    }

    fn get_application(&self, application_id: &str) -> Result<ApplicationDefinition, FabricError> {
        self.get_application_impl(application_id)
    }

    fn list_applications(&self, caller_tenant_id: &str) -> Vec<ApplicationDefinition> {
        self.list_applications_impl(caller_tenant_id)
    }

    fn set_application_status(
        &self,
        application_id: &str,
        actor_tenant_id: Option<&str>,
        is_platform_admin: bool,
        status: ApplicationLifecycleStatus,
        reason: Option<&str>,
    ) -> Result<ApplicationDefinition, FabricError> {
        self.set_application_status_impl(
            application_id,
            actor_tenant_id,
            is_platform_admin,
            status,
            reason,
        )
    }

    fn get_application_health(
        &self,
        application_id: &str,
    ) -> Result<ApplicationHealthReport, FabricError> {
        self.get_application_health_impl(application_id)
    }

    fn create_installation(
        &self,
        tenant_id: &str,
        tier: InferenceTierKind,
        req: CreateInstallationRequest,
    ) -> Result<TenantApplicationInstallation, FabricError> {
        self.create_installation_impl(tenant_id, tier, req)
    }

    fn get_installation(
        &self,
        tenant_id: &str,
        tenant_application_id: &str,
    ) -> Result<TenantApplicationInstallation, FabricError> {
        self.get_installation_impl(tenant_id, tenant_application_id)
    }

    fn list_installations(&self, tenant_id: &str) -> Vec<TenantApplicationInstallation> {
        self.list_installations_impl(tenant_id)
    }

    fn update_installation_config(
        &self,
        tenant_id: &str,
        tenant_application_id: &str,
        req: UpdateInstallationConfigRequest,
    ) -> Result<TenantApplicationInstallation, FabricError> {
        self.update_installation_config_impl(tenant_id, tenant_application_id, req)
    }

    fn transition_installation(
        &self,
        tenant_id: &str,
        tenant_application_id: &str,
        action: InstallationLifecycleAction,
        config: Option<BTreeMap<String, String>>,
        allowed_pool_ids: Option<Vec<String>>,
    ) -> Result<(TenantApplicationInstallation, bool), FabricError> {
        self.transition_installation_impl(
            tenant_id,
            tenant_application_id,
            action,
            config,
            allowed_pool_ids,
        )
    }

    fn get_installation_health(
        &self,
        tenant_id: &str,
        tenant_application_id: &str,
    ) -> Result<InstallationHealthReport, FabricError> {
        self.get_installation_health_impl(tenant_id, tenant_application_id)
    }

    fn resolve_execution_boundary(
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
        self.resolve_execution_boundary_impl(
            tenant_id,
            tenant_status,
            tier,
            requested_app_id,
            requested_inst_id,
            token_app_id,
            token_inst_id,
            current_queue_depth,
            tenant_storage_bytes,
        )
    }

    fn verify_and_acquire_execution_lease(
        &self,
        tenant_id: &str,
        tenant_status: TenantLifecycleStatus,
        tier: InferenceTierKind,
        application_id: &str,
        tenant_application_id: Option<&str>,
        expected_epoch: Option<u64>,
    ) -> Result<ExecutionAdmissionLease, FabricError> {
        self.verify_and_acquire_execution_lease_impl(
            tenant_id,
            tenant_status,
            tier,
            application_id,
            tenant_application_id,
            expected_epoch,
        )
    }

    fn release_execution_lease(
        &self,
        lease: &ExecutionAdmissionLease,
        succeeded: bool,
        tokens_consumed: u64,
        failure_classification: Option<FailureClassification>,
        failure_reason: Option<&str>,
    ) {
        self.release_execution_lease_impl(
            lease,
            succeeded,
            tokens_consumed,
            failure_classification,
            failure_reason,
        )
    }

    fn record_attribution_event(
        &self,
        tenant_id: &str,
        application_id: Option<&str>,
        tenant_application_id: Option<&str>,
        execution_id: Option<&str>,
        job_id: Option<&str>,
        boundary: IsolationBoundaryKind,
        classification: FailureClassification,
        recovery_status: RecoveryStatus,
        action: &str,
        outcome: &str,
        detail: &str,
    ) {
        let mut guard = self.state.write();
        Self::push_event_locked(
            &mut guard,
            tenant_id,
            application_id,
            tenant_application_id,
            execution_id,
            job_id,
            boundary,
            classification,
            recovery_status,
            action,
            outcome,
            detail,
        );
        self.persist_locked(&guard);
    }

    fn list_attribution_events(
        &self,
        tenant_id: &str,
        application_id: Option<&str>,
        tenant_application_id: Option<&str>,
    ) -> Vec<IsolationAttributionEvent> {
        self.list_attribution_events_impl(tenant_id, application_id, tenant_application_id)
    }

    fn get_tenant_health(
        &self,
        tenant_id: &str,
        tenant_status: TenantLifecycleStatus,
        tier: InferenceTierKind,
        queue_depth: usize,
        storage_bytes_used: u64,
    ) -> TenantHealthReport {
        self.get_tenant_health_impl(
            tenant_id,
            tenant_status,
            tier,
            queue_depth,
            storage_bytes_used,
        )
    }

    fn trip_dependency_circuit(&self, dep: SharedDependencyKind, cooldown_secs: u64, reason: &str) {
        self.trip_dependency_circuit_impl(dep, cooldown_secs, reason)
    }

    fn reset_dependency_circuit(&self, dep: SharedDependencyKind) {
        self.reset_dependency_circuit_impl(dep)
    }

    fn check_dependency_circuit(&self, dep: SharedDependencyKind) -> Result<(), FabricError> {
        self.check_dependency_circuit_impl(dep)
    }

    fn get_dependency_circuit_state(&self, dep: SharedDependencyKind) -> CircuitStateView {
        self.get_dependency_circuit_state_impl(dep)
    }
}
