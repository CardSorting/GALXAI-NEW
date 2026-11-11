// [LAYER: DOMAIN]
//! Tenant-scoped composition comparison contract.

use serde::{Deserialize, Serialize};

use crate::domain::simulation::{ExecutionStrategy, WorkloadPattern};

use super::{CompositionEvidence, CompositionPolicyRunReport};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TenantMechanismAdmission {
    pub tenant_id: String,
    pub workload_profile: WorkloadPattern,
    pub request_count: usize,
    pub selected_strategy: ExecutionStrategy,
    pub evidence: CompositionEvidence,
    pub explanation: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TenantCompositionReport {
    pub seed: u64,
    pub request_count: usize,
    pub tenant_count: usize,
    pub global_run: CompositionPolicyRunReport,
    pub per_tenant_runs: Vec<(String, CompositionPolicyRunReport)>,
    pub shared_mechanism_run: CompositionPolicyRunReport,
    pub shared_mechanism_admissions: Vec<TenantMechanismAdmission>,
    pub shared_mechanism_net_savings: f64,
    pub global_total_cost: f64,
    pub tenant_scoped_total_cost: f64,
    pub tenant_scoped_bookkeeping_cost: f64,
    pub tenant_scoped_net_savings: f64,
    pub resource_budget_per_tenant: u64,
    pub cross_tenant_isolation_note: String,
}
