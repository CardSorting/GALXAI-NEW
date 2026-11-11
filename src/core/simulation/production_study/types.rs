// [LAYER: CORE]
//! Serializable Commission 11 production-study report types.

use crate::domain::causal_trace::CausalTraceRecord;
use crate::domain::composition::CompositionPolicy;
use crate::domain::predictive::TransitionKind;
use crate::domain::production_infrastructure::{
    BillingModel, SyntheticInfrastructureProfile, SyntheticWorkloadPopulation,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct InfrastructureBill {
    pub database_request_cost: f64,
    pub database_capacity_cost: f64,
    pub database_storage_cost: f64,
    pub tenant_contention_cost: f64,
    pub provider_cost: f64,
    pub network_cost: f64,
    pub compute_cost: f64,
    pub memory_cost: f64,
    pub object_storage_cost: f64,
    pub connection_cost: f64,
    pub galx_overhead: f64,
    pub total: f64,
    pub estimated_database_ops_per_second: f64,
    pub provisioned_capacity_units: u64,
    pub database_capacity_saturated: bool,
    pub provider_rate_saturated: bool,
    pub provider_concurrency_saturated: bool,
    pub provider_latency_ms_assumption: u64,
}

impl InfrastructureBill {
    pub fn database_total(&self) -> f64 {
        self.database_request_cost + self.database_capacity_cost + self.database_storage_cost
    }

    pub fn non_database_total(&self) -> f64 {
        self.total - self.database_total()
    }

    pub fn non_database_total_before_galx_overhead(&self) -> f64 {
        self.total - self.database_total() - self.galx_overhead
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchmarkReconstruction {
    pub workload: String,
    pub population: SyntheticWorkloadPopulation,
    pub request_count: usize,
    pub direct: InfrastructureBill,
    pub joyride_only: InfrastructureBill,
    pub single_flight_only: InfrastructureBill,
    pub joyride_single_flight: InfrastructureBill,
    pub broccoli_db: InfrastructureBill,
    pub cas: InfrastructureBill,
    pub full_galx: InfrastructureBill,
    pub adaptive: InfrastructureBill,
    pub static_best_strategy: String,
    pub static_best: InfrastructureBill,
    /// Matched-run counterfactuals where both standalone mechanisms avoid the same request.
    pub overlap_attribution: Vec<CausalTraceRecord>,
    pub direct_provider_calls: u64,
    pub joyride_only_provider_calls: u64,
    pub single_flight_only_provider_calls: u64,
    pub joyride_single_flight_provider_calls: u64,
    pub broccoli_db_provider_calls: u64,
    pub cas_provider_calls: u64,
    pub full_provider_calls: u64,
    pub adaptive_provider_calls: u64,
    pub direct_database_operations: u64,
    pub full_database_operations: u64,
    pub direct_p95_latency_ticks: u64,
    pub full_p95_latency_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensitivityPoint {
    pub workload: String,
    pub billing_model: BillingModel,
    pub provisioned_units: u64,
    pub allow_provisioned_downsize: bool,
    pub provider_price_multiplier: f64,
    pub database_spend_share: f64,
    pub direct_bill: f64,
    pub galx_bill: f64,
    pub net_savings: f64,
    pub database_bill_savings_ratio: f64,
    pub hypothetical_database_spend: f64,
    pub hypothetical_gross_database_savings: f64,
    pub hypothetical_gross_other_savings: f64,
    pub hypothetical_net_savings: f64,
    pub positive: bool,
    pub database_saturated: bool,
    pub provider_saturated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransitionReconstruction {
    pub transition: TransitionKind,
    pub configuration: String,
    pub policy: Option<CompositionPolicy>,
    pub synthetic_bill: f64,
    pub adaptation_delay_requests: Option<usize>,
    pub commission10_cost_before_adaptation_units: Option<f64>,
    pub commission10_missed_optimization_cost_units: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EconomicEnvelope {
    pub total_hypothetical_spend: f64,
    pub database_spend: f64,
    pub other_spend: f64,
    pub maximum_galx_addressable_database_spend: f64,
    pub unresolved_database_waste_low: f64,
    pub unresolved_database_waste_high: f64,
    pub modeled_database_bill_reduction_ratio: f64,
    pub modeled_other_bill_reduction_ratio: f64,
    pub gross_database_savings: f64,
    pub gross_other_infrastructure_savings: f64,
    pub galx_monthly_overhead_assumption: f64,
    pub net_total_savings: f64,
    pub supported_addressable_share_of_database_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Commission11StudyReport {
    pub scope: String,
    pub seed: u64,
    pub request_count: usize,
    pub base_profile: SyntheticInfrastructureProfile,
    pub benchmarks: Vec<BenchmarkReconstruction>,
    pub sensitivity: Vec<SensitivityPoint>,
    pub transition_reconstruction: Vec<TransitionReconstruction>,
    pub mechanism_correctness: crate::domain::composition::MechanismCorrectnessReport,
    pub economic_envelope: EconomicEnvelope,
    pub caveats: Vec<String>,
}
