// [LAYER: DOMAIN]
//! Submodule 2 of `simulation` domain types (0% I/O).
#![allow(unused_imports)]

use crate::domain::simulation::part1::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Configurable synthetic infrastructure cost coefficients.
/// All dimensions use integer micro-cost units (1 cost unit = 1,000,000 micro-units)
/// to ensure bit-exact, accumulation-error-free accounting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyntheticCostModel {
    pub profile_kind: CostProfileKind,
    /// Cost per external provider inference invocation (micro-units).
    pub provider_invocation_cost: u64,
    /// Cost per database ledger read operation.
    pub database_read_cost: u64,
    /// Cost per database ledger write operation.
    pub database_write_cost: u64,
    /// Fixed synthetic transaction cost per database commit or batch flush.
    pub database_commit_cost: u64,
    /// Cost per object storage read operation.
    pub storage_read_cost: u64,
    /// Cost per object storage write operation.
    pub storage_write_cost: u64,
    /// Network ingress cost per kilobyte.
    pub network_ingress_cost_per_kb: u64,
    /// Network egress cost per kilobyte.
    pub network_egress_cost_per_kb: u64,
    /// Compute cost for payload serialization / minification per kilobyte.
    pub serialization_cost_per_kb: u64,
    /// Compute cost per synthetic CPU unit, excluding decision CPU charged separately.
    pub cpu_unit_cost: u64,
    /// Compute cost for cryptographic hashing per kilobyte.
    pub hashing_cost_per_kb: u64,
    /// Compute cost per JoyRide cache index lookup.
    pub cache_lookup_cost: u64,
    /// Memory retention cost per kilobyte per virtual tick (memory-time).
    pub memory_retention_cost_per_kb_tick: u64,
    /// Coordination / queueing cost per queue transaction.
    pub queue_operation_cost: u64,
    /// Memory and deferred write cost per buffered storage write.
    pub buffering_deferred_cost: u64,
    /// JoyRide cache validation cost per 11-point fingerprint evaluation.
    pub cache_validation_cost: u64,
    /// Cost per cache admission, eviction, invalidation, or LRU maintenance operation.
    pub cache_maintenance_cost: u64,
    /// Cost per CAS reference update or garbage-collection metadata operation.
    pub cas_metadata_cost: u64,
    /// Cost per outbox/idempotency reconciliation attempt after a provider timeout.
    pub failure_recovery_cost: u64,
}

impl Default for SyntheticCostModel {
    fn default() -> Self {
        Self::balanced()
    }
}

impl SyntheticCostModel {
    pub const UNIT_SCALE: u64 = 1_000_000;

    /// Balanced environment: provider calls dominate, storage/memory have moderate costs.
    pub fn balanced() -> Self {
        Self {
            profile_kind: CostProfileKind::Balanced,
            provider_invocation_cost: 10_000 * Self::UNIT_SCALE, // 10,000 units
            database_read_cost: 2 * Self::UNIT_SCALE,
            database_write_cost: 10 * Self::UNIT_SCALE,
            database_commit_cost: Self::UNIT_SCALE,
            storage_read_cost: 5 * Self::UNIT_SCALE,
            storage_write_cost: 20 * Self::UNIT_SCALE,
            network_ingress_cost_per_kb: Self::UNIT_SCALE,
            network_egress_cost_per_kb: 5 * Self::UNIT_SCALE,
            serialization_cost_per_kb: 200_000,       // 0.2 units
            cpu_unit_cost: 1_000,                     // 0.001 units
            hashing_cost_per_kb: 100_000,             // 0.1 units
            cache_lookup_cost: 50_000,                // 0.05 units
            memory_retention_cost_per_kb_tick: 1_000, // 0.001 units
            queue_operation_cost: 100_000,            // 0.1 units
            buffering_deferred_cost: 2 * Self::UNIT_SCALE,
            cache_validation_cost: 20_000,
            cache_maintenance_cost: 20_000,
            cas_metadata_cost: 50_000,
            failure_recovery_cost: 500_000,
        }
    }

    /// Provider-expensive environment: external AI API costs are exceptionally high.
    pub fn provider_expensive() -> Self {
        let mut m = Self::balanced();
        m.profile_kind = CostProfileKind::ProviderExpensive;
        m.provider_invocation_cost = 50_000 * Self::UNIT_SCALE;
        m
    }

    /// Network-expensive environment: egress and ingress charges are elevated.
    pub fn network_expensive() -> Self {
        let mut m = Self::balanced();
        m.profile_kind = CostProfileKind::NetworkExpensive;
        m.network_ingress_cost_per_kb = 10 * Self::UNIT_SCALE;
        m.network_egress_cost_per_kb = 50 * Self::UNIT_SCALE;
        m
    }

    /// Storage-expensive environment: database writes and object storage calls are costly.
    pub fn storage_expensive() -> Self {
        let mut m = Self::balanced();
        m.profile_kind = CostProfileKind::StorageExpensive;
        m.database_write_cost = 100 * Self::UNIT_SCALE;
        m.database_commit_cost = 10 * Self::UNIT_SCALE;
        m.storage_write_cost = 200 * Self::UNIT_SCALE;
        m.database_read_cost = 20 * Self::UNIT_SCALE;
        m.storage_read_cost = 40 * Self::UNIT_SCALE;
        m.cas_metadata_cost = Self::UNIT_SCALE;
        m
    }

    /// Memory-constrained environment: RAM occupancy and retention are penalizing.
    pub fn memory_constrained() -> Self {
        let mut m = Self::balanced();
        m.profile_kind = CostProfileKind::MemoryConstrained;
        m.memory_retention_cost_per_kb_tick = 50_000; // 50x higher memory-time cost
        m
    }

    /// Compute-constrained environment: serialization, hashing, and lookups have high relative cost.
    pub fn compute_constrained() -> Self {
        let mut m = Self::balanced();
        m.profile_kind = CostProfileKind::ComputeConstrained;
        m.serialization_cost_per_kb = 5 * Self::UNIT_SCALE;
        m.cpu_unit_cost = 50_000;
        m.hashing_cost_per_kb = 3 * Self::UNIT_SCALE;
        m.cache_lookup_cost = Self::UNIT_SCALE;
        m.cache_validation_cost = 500_000;
        m.cache_maintenance_cost = 500_000;
        m.cas_metadata_cost = 500_000;
        m
    }

    /// High-concurrency environment: queue and coordination costs are heightened.
    pub fn high_concurrency() -> Self {
        let mut m = Self::balanced();
        m.profile_kind = CostProfileKind::HighConcurrency;
        m.queue_operation_cost = 2 * Self::UNIT_SCALE;
        m
    }
}

/// Virtual capacity and budget constraints for the simulation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceLimits {
    pub max_memory_bytes: u64,
    pub max_storage_bytes: u64,
    pub max_concurrent_executions: usize,
    pub max_queue_depth: usize,
    pub bandwidth_limit_kb_per_tick: u64,
    pub max_cpu_units_per_tick: u64,
}

impl Default for ResourceLimits {
    fn default() -> Self {
        Self {
            max_memory_bytes: 128 * 1024 * 1024,   // 128 MB
            max_storage_bytes: 1024 * 1024 * 1024, // 1 GB
            max_concurrent_executions: 16,
            max_queue_depth: 1000,
            bandwidth_limit_kb_per_tick: 50_000, // 50 MB/tick
            max_cpu_units_per_tick: 50_000,
        }
    }
}

impl ResourceLimits {
    pub fn buffering_memory_capacity(&self) -> usize {
        (self.max_memory_bytes / 4)
            .max(1024)
            .min(self.max_memory_bytes.max(1024)) as usize
    }
}

/// Fault injection configuration for deterministic failure simulations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FaultInjectionConfig {
    pub enabled: bool,
    pub provider_timeout_rate: f64,
    pub storage_write_failure_rate: f64,
    pub leader_panic_rate: f64,
    pub leader_disappearance_rate: f64,
    pub stale_cache_rate: f64,
    pub late_completion_rate: f64,
    pub memory_exhaustion_rate: f64,
}

impl Default for FaultInjectionConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider_timeout_rate: 0.0,
            storage_write_failure_rate: 0.0,
            leader_panic_rate: 0.0,
            leader_disappearance_rate: 0.0,
            stale_cache_rate: 0.0,
            late_completion_rate: 0.0,
            memory_exhaustion_rate: 0.0,
        }
    }
}
