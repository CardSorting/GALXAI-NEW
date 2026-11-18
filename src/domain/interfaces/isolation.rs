// [LAYER: DOMAIN]
//! Formal Contractual Sovereignty trait for the 3-boundary Isolation & Fault-Domain Registry.

use std::collections::BTreeMap;

use crate::domain::errors::FabricError;
use crate::domain::isolation::{
    ApplicationDefinition, ApplicationHealthReport, ApplicationLifecycleStatus,
    ApplicationOwnerScope, CircuitStateView, CreateInstallationRequest, ExecutionAdmissionLease,
    FailureClassification, InstallationHealthReport, InstallationLifecycleAction,
    IsolationAttributionEvent, IsolationBoundaryKind, RecoveryStatus, RegisterApplicationRequest,
    ResolvedExecutionBoundary, SharedDependencyKind, TenantApplicationInstallation,
    TenantHealthReport, TenantLifecycleStatus, UpdateInstallationConfigRequest,
};
use crate::domain::quota::InferenceTierKind;

/// Formal contract for Tenant, Application, and Tenant-Application lifecycle,
/// resource isolation, circuit breaking, and structured failure attribution.
pub trait IIsolationRegistry: Send + Sync {
    fn register_application(
        &self,
        owner: ApplicationOwnerScope,
        req: RegisterApplicationRequest,
    ) -> Result<ApplicationDefinition, FabricError>;

    fn get_application(&self, application_id: &str) -> Result<ApplicationDefinition, FabricError>;

    fn list_applications(&self, caller_tenant_id: &str) -> Vec<ApplicationDefinition>;

    fn set_application_status(
        &self,
        application_id: &str,
        actor_tenant_id: Option<&str>,
        is_platform_admin: bool,
        status: ApplicationLifecycleStatus,
        reason: Option<&str>,
    ) -> Result<ApplicationDefinition, FabricError>;

    fn get_application_health(
        &self,
        application_id: &str,
    ) -> Result<ApplicationHealthReport, FabricError>;

    fn create_installation(
        &self,
        tenant_id: &str,
        tier: InferenceTierKind,
        req: CreateInstallationRequest,
    ) -> Result<TenantApplicationInstallation, FabricError>;

    fn get_installation(
        &self,
        tenant_id: &str,
        tenant_application_id: &str,
    ) -> Result<TenantApplicationInstallation, FabricError>;

    fn list_installations(&self, tenant_id: &str) -> Vec<TenantApplicationInstallation>;

    fn update_installation_config(
        &self,
        tenant_id: &str,
        tenant_application_id: &str,
        req: UpdateInstallationConfigRequest,
    ) -> Result<TenantApplicationInstallation, FabricError>;

    fn transition_installation(
        &self,
        tenant_id: &str,
        tenant_application_id: &str,
        action: InstallationLifecycleAction,
        config: Option<BTreeMap<String, String>>,
        allowed_pool_ids: Option<Vec<String>>,
    ) -> Result<(TenantApplicationInstallation, bool), FabricError>;

    fn get_installation_health(
        &self,
        tenant_id: &str,
        tenant_application_id: &str,
    ) -> Result<InstallationHealthReport, FabricError>;

    #[allow(clippy::too_many_arguments)]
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
    ) -> Result<ResolvedExecutionBoundary, FabricError>;

    fn verify_and_acquire_execution_lease(
        &self,
        tenant_id: &str,
        tenant_status: TenantLifecycleStatus,
        tier: InferenceTierKind,
        application_id: &str,
        tenant_application_id: Option<&str>,
        expected_epoch: Option<u64>,
    ) -> Result<ExecutionAdmissionLease, FabricError>;

    fn release_execution_lease(
        &self,
        lease: &ExecutionAdmissionLease,
        succeeded: bool,
        tokens_consumed: u64,
        failure_classification: Option<FailureClassification>,
        failure_reason: Option<&str>,
    );

    #[allow(clippy::too_many_arguments)]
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
    );

    fn list_attribution_events(
        &self,
        tenant_id: &str,
        application_id: Option<&str>,
        tenant_application_id: Option<&str>,
    ) -> Vec<IsolationAttributionEvent>;

    fn get_tenant_health(
        &self,
        tenant_id: &str,
        tenant_status: TenantLifecycleStatus,
        tier: InferenceTierKind,
        queue_depth: usize,
        storage_bytes_used: u64,
    ) -> TenantHealthReport;

    fn trip_dependency_circuit(&self, dep: SharedDependencyKind, cooldown_secs: u64, reason: &str);

    fn reset_dependency_circuit(&self, dep: SharedDependencyKind);

    fn check_dependency_circuit(&self, dep: SharedDependencyKind) -> Result<(), FabricError>;

    fn get_dependency_circuit_state(&self, dep: SharedDependencyKind) -> CircuitStateView;
}
