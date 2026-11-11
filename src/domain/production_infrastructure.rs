// [LAYER: DOMAIN]
//! Configurable, provider-neutral infrastructure assumptions for Commission 11.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BillingModel {
    RequestBased,
    Provisioned,
    Hybrid,
}

/// Synthetic prices are user supplied or explicitly illustrative; none are vendor quotes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyntheticInfrastructureProfile {
    pub name: String,
    pub billing_model: BillingModel,
    pub database_read_per_million: f64,
    pub database_write_per_million: f64,
    pub database_commit_per_million: f64,
    pub database_storage_per_gb_month: f64,
    pub database_write_amplification: f64,
    pub database_provisioned_unit_per_month: f64,
    pub database_ops_per_second_per_unit: f64,
    pub provisioned_database_units: u64,
    /// Variable share for hybrid request + capacity billing; 1 for request based, 0 for provisioned.
    pub hybrid_variable_share: f64,
    pub reference_monthly_requests: u64,
    pub database_minimum_monthly_charge: f64,
    pub provider_per_thousand_calls: f64,
    pub provider_latency_ms: u64,
    pub provider_rate_limit_per_second: u64,
    pub provider_concurrency_limit: u64,
    pub provider_response_bytes: u64,
    pub network_per_gb: f64,
    pub serialization_cpu_seconds_per_mb: f64,
    pub cpu_per_core_hour: f64,
    pub memory_gb_hour: f64,
    pub persistent_storage_per_gb_month: f64,
    pub object_storage_write_amplification: f64,
    pub connection_per_thousand: f64,
    pub retry_cost_multiplier: f64,
    pub galx_fixed_monthly_overhead: f64,
    pub galx_cpu_seconds_per_request: f64,
    pub galx_memory_mb_per_request: f64,
    pub galx_memory_seconds_per_request: f64,
    pub tenant_count: u64,
    pub tenant_contention_cost_per_thousand_requests: f64,
    pub tenant_noisy_neighbor_multiplier: f64,
    pub allow_provisioned_downsize: bool,
}

impl Default for SyntheticInfrastructureProfile {
    fn default() -> Self {
        Self {
            name: "illustrative_hybrid_v1".into(),
            billing_model: BillingModel::Hybrid,
            database_read_per_million: 0.35,
            database_write_per_million: 1.20,
            database_commit_per_million: 0.50,
            database_storage_per_gb_month: 0.20,
            database_write_amplification: 1.0,
            database_provisioned_unit_per_month: 120.0,
            database_ops_per_second_per_unit: 500.0,
            provisioned_database_units: 4,
            hybrid_variable_share: 0.40,
            reference_monthly_requests: 1_000_000,
            database_minimum_monthly_charge: 15.0,
            provider_per_thousand_calls: 18.0,
            provider_latency_ms: 850,
            provider_rate_limit_per_second: 120,
            provider_concurrency_limit: 64,
            provider_response_bytes: 4096,
            network_per_gb: 0.08,
            serialization_cpu_seconds_per_mb: 0.025,
            cpu_per_core_hour: 0.04,
            memory_gb_hour: 0.006,
            persistent_storage_per_gb_month: 0.025,
            object_storage_write_amplification: 1.0,
            connection_per_thousand: 0.015,
            retry_cost_multiplier: 1.0,
            galx_fixed_monthly_overhead: 75.0,
            galx_cpu_seconds_per_request: 0.0008,
            galx_memory_mb_per_request: 0.12,
            galx_memory_seconds_per_request: 1.0,
            tenant_count: 1,
            tenant_contention_cost_per_thousand_requests: 0.01,
            tenant_noisy_neighbor_multiplier: 1.0,
            allow_provisioned_downsize: false,
        }
    }
}

impl SyntheticInfrastructureProfile {
    pub fn validate(&self) -> Result<(), String> {
        let nonnegative = [
            self.database_read_per_million,
            self.database_write_per_million,
            self.database_commit_per_million,
            self.database_storage_per_gb_month,
            self.database_write_amplification,
            self.database_provisioned_unit_per_month,
            self.database_ops_per_second_per_unit,
            self.database_minimum_monthly_charge,
            self.provider_per_thousand_calls,
            self.network_per_gb,
            self.serialization_cpu_seconds_per_mb,
            self.cpu_per_core_hour,
            self.memory_gb_hour,
            self.persistent_storage_per_gb_month,
            self.object_storage_write_amplification,
            self.connection_per_thousand,
            self.retry_cost_multiplier,
            self.galx_fixed_monthly_overhead,
            self.galx_cpu_seconds_per_request,
            self.galx_memory_mb_per_request,
            self.galx_memory_seconds_per_request,
            self.tenant_contention_cost_per_thousand_requests,
            self.tenant_noisy_neighbor_multiplier,
            self.hybrid_variable_share,
        ];
        if nonnegative
            .iter()
            .any(|value| !value.is_finite() || *value < 0.0)
        {
            return Err(
                "infrastructure prices and resource coefficients must be finite and nonnegative"
                    .into(),
            );
        }
        if self.database_ops_per_second_per_unit == 0.0 {
            return Err("database_ops_per_second_per_unit must be positive".into());
        }
        if self.database_write_amplification == 0.0
            || self.object_storage_write_amplification == 0.0
            || self.tenant_count == 0
        {
            return Err("write amplification and tenant count must be positive".into());
        }
        if self.hybrid_variable_share > 1.0 || self.reference_monthly_requests == 0 {
            return Err("hybrid variable share must be at most one and reference request volume must be positive".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyntheticWorkloadPopulation {
    pub name: String,
    /// 0.0 means unique keys; values near 1.0 concentrate requests on a small key set.
    pub key_reuse: f64,
    /// Multiplier on inter-arrival ticks. Values below 1 create tighter bursts.
    pub arrival_interval_multiplier: f64,
    pub concurrency_multiplier: f64,
    pub payload_multiplier: f64,
    pub tenant_concentration: f64,
    pub read_write_ratio: f64,
    pub provider_cost_multiplier: f64,
    pub failure_retry_rate: f64,
    pub transition_fraction: f64,
}

impl Default for SyntheticWorkloadPopulation {
    fn default() -> Self {
        Self {
            name: "mixed_midpoint".into(),
            key_reuse: 0.50,
            arrival_interval_multiplier: 1.0,
            concurrency_multiplier: 1.0,
            payload_multiplier: 1.0,
            tenant_concentration: 0.50,
            read_write_ratio: 0.80,
            provider_cost_multiplier: 1.0,
            failure_retry_rate: 0.0,
            transition_fraction: 0.0,
        }
    }
}

impl SyntheticWorkloadPopulation {
    pub fn validate(&self) -> Result<(), String> {
        let probabilities = [
            self.key_reuse,
            self.tenant_concentration,
            self.read_write_ratio,
            self.failure_retry_rate,
            self.transition_fraction,
        ];
        if probabilities
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return Err("workload proportions must be finite values from 0 through 1".into());
        }
        let positive = [
            self.arrival_interval_multiplier,
            self.concurrency_multiplier,
            self.payload_multiplier,
            self.provider_cost_multiplier,
        ];
        if positive.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return Err("workload multipliers must be finite and positive".into());
        }
        Ok(())
    }
}
