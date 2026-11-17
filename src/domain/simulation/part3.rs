// [LAYER: DOMAIN]
//! Submodule 3 of `simulation` domain types (0% I/O).
#![allow(unused_imports)]

use crate::domain::simulation::part1::*;
use crate::domain::simulation::part2::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A synthetic request generated deterministically by the workload engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyntheticRequest {
    pub request_id: String,
    pub tenant_id: String,
    pub execution_identity: String,
    pub arrival_tick: u64,
    pub payload_bytes: usize,
    pub prompt: String,
    pub expected_tokens: u32,
    pub idempotency_key: Option<String>,
    pub workspace_id: String,
    pub generation: u64,
    pub dependency_fingerprint: Option<String>,
    pub git_head: Option<String>,
    pub runtime_version: Option<String>,
    pub tool_version: Option<String>,
    pub is_side_effecting: bool,
    pub relevant_file_hashes: Option<BTreeMap<String, String>>,
}

/// Comprehensive accounting of discrete infrastructure operations.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationAccounting {
    pub provider_invocations: u64,
    pub database_reads: u64,
    pub database_writes: u64,
    pub database_commit_operations: u64,
    pub database_commits_avoided: u64,
    pub object_storage_reads: u64,
    pub object_storage_writes: u64,
    pub network_ingress_bytes: u64,
    pub network_egress_bytes: u64,
    pub serialization_operations: u64,
    pub hashing_operations: u64,
    pub bytes_hashed: u64,
    pub bytes_serialized: u64,
    pub cache_lookups: u64,
    pub cache_admissions: u64,
    pub cache_evictions: u64,
    pub cache_invalidations: u64,
    pub cache_validations: u64,
    pub cache_misses: u64,
    pub queue_operations: u64,
    pub buffer_flushes: u64,
    pub max_durability_exposure_ticks: u64,
    pub single_flight_lock_operations: u64,
    pub single_flight_wait_ticks: u64,
    pub cas_reference_updates: u64,
    pub cas_gc_blobs_collected: u64,
    pub failure_recovery_operations: u64,

    // Core Accounting Invariants
    /// Gross operations avoided through optimization (e.g. avoided provider calls, avoided uploads).
    pub gross_operations_avoided: u64,
    /// Operations deferred (e.g. buffered writes awaiting flush). Must NEVER count as eliminated!
    pub operations_deferred: u64,
    /// Operations moved to another subsystem (e.g. from provider to memory cache).
    pub operations_moved: u64,
    /// Additional operations introduced by optimizations (e.g. hashing for CAS, index lookups).
    pub additional_operations_introduced: u64,
    /// Duplicate operations that actually occurred (e.g. due to bypass or lack of coordination).
    pub duplicate_operations: u64,
    /// Optimization overhead operations (validation, coordination lock checks, flush routines).
    pub optimization_overhead: u64,

    // Specific mechanism metrics
    pub coalesced_writes: u64,
    pub coalesced_reads: u64,
    pub cas_deduplicated_blobs: u64,
    pub cas_bytes_avoided: u64,
    pub single_flight_joins: u64,
    pub single_flight_bypasses: u64,
    pub single_flight_duplicate_leaders_avoided: u64,
    /// Discrete decision evaluations and observation operations.
    pub decision_operations: u64,
}

impl OperationAccounting {
    pub fn total_provider_operations(&self) -> u64 {
        self.provider_invocations
    }

    pub fn total_database_operations(&self) -> u64 {
        self.database_reads + self.database_writes
    }

    pub fn total_storage_operations(&self) -> u64 {
        self.object_storage_reads + self.object_storage_writes
    }

    pub fn total_network_bytes(&self) -> u64 {
        self.network_ingress_bytes + self.network_egress_bytes
    }

    pub fn total_cache_operations(&self) -> u64 {
        self.cache_lookups
            + self.cache_admissions
            + self.cache_evictions
            + self.cache_invalidations
            + self.cache_validations
    }

    pub fn total_avoided_operations_all_subsystems(&self) -> u64 {
        self.gross_operations_avoided
            + self.coalesced_writes
            + self.coalesced_reads
            + self.cas_deduplicated_blobs
    }
}

/// Virtual resource occupancy and pressure tracking.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceAccounting {
    pub peak_memory_bytes: u64,
    pub average_memory_bytes: u64,
    pub memory_time_byte_ticks: u64,
    pub peak_storage_bytes: u64,
    pub peak_concurrency: usize,
    pub peak_queue_depth: usize,
    pub queue_saturation_events: u64,
    pub memory_exhaustion_events: u64,
    pub backpressure_events: u64,
    pub synthetic_cpu_units: u64,
    pub cpu_saturation_events: u64,
    /// CPU units specifically consumed by observation and decision making.
    pub decision_cpu_units: u64,
}
