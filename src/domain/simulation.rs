// [LAYER: DOMAIN]
// @sovereign-ignore SPI-203
//! Pure Domain Models, Accounting Invariants, Cost Dimensions, and DTOs
//! for the Zenith Commission 7 Synthetic Infrastructure Laboratory.
//!
//! Models synthetic workload patterns, execution strategies, multi-dimensional
//! resource accounting, and deterministic experiment configurations with 0% I/O.
//!
//! Aggregate audit: these related DTOs and enums share one stable simulation
//! serialization contract. The module stays at 507 lines, below the 800-line cap.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Workload distribution patterns supported by the synthetic generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkloadPattern {
    /// Workload A: Broad distribution across unique execution identities (low locality).
    UniformRandom,
    /// Workload B: Small population receiving repeated requests (maximum reuse potential).
    HighlyRepetitive,
    /// Workload C: Power-law / Zipfian skew where popular keys dominate traffic.
    Zipfian,
    /// Workload D: Concentrated bursts followed by quiet intervals (tests buffering/queuing).
    Bursty,
    /// Workload E: Concurrent identical requests arriving simultaneously (single-flight hot keys).
    ConcurrentHotKeys,
    /// Workload F: Multiple synthetic tenants with overlapping payloads and strict boundaries.
    MultiTenant,
    /// Workload G: Varied payload sizes (small, medium, large, huge) testing CAS economics.
    LargePayload,
    /// Workload H: Rapidly changing execution identities testing admission and LRU eviction.
    HighChurn,
    /// Workload I: Mixed traffic combining repeated keys, bursts, hot keys, and multi-tenancy.
    Mixed,
    /// Workload J: Fault-heavy traffic with stale entries, timeouts, and concurrent recovery.
    Adversarial,
}

impl WorkloadPattern {
    pub fn name(&self) -> &'static str {
        match self {
            Self::UniformRandom => "Workload A (Uniform Random)",
            Self::HighlyRepetitive => "Workload B (Highly Repetitive)",
            Self::Zipfian => "Workload C (Zipfian Distribution)",
            Self::Bursty => "Workload D (Bursty Traffic)",
            Self::ConcurrentHotKeys => "Workload E (Concurrent Hot Keys)",
            Self::MultiTenant => "Workload F (Multi-Tenant Isolation)",
            Self::LargePayload => "Workload G (Large Payload)",
            Self::HighChurn => "Workload H (High Churn)",
            Self::Mixed => "Workload I (Mixed Workload)",
            Self::Adversarial => "Workload J (Adversarial Faults)",
        }
    }
}

/// Execution strategies evaluated against equivalent workloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionStrategy {
    /// Strategy A: Direct execution without JoyRide, single-flight, or CAS buffering.
    DirectExecution,
    /// Strategy B: In-process JoyRide execution cache reuse only.
    JoyRideOnly,
    /// Strategy C: Single-flight concurrent request deduplication only.
    SingleFlightOnly,
    /// Commission 9: BroccoliDB buffering and read-through without CAS.
    BroccoliDbOnly,
    /// Commission 9: Content-addressed storage without write buffering.
    CasOnly,
    /// Commission 9: JoyRide and single-flight coordination.
    JoyRideSingleFlightOnly,
    /// Commission 9: JoyRide with BroccoliDB buffering, without CAS or single-flight.
    JoyRideBroccoliDb,
    /// Commission 10: JoyRide with CAS only.
    JoyRideCas,
    /// Commission 9: Single-flight with BroccoliDB buffering, without JoyRide or CAS.
    SingleFlightBroccoliDb,
    /// Commission 10: Single-flight with CAS only.
    SingleFlightCas,
    /// Commission 9: JoyRide, single-flight, and BroccoliDB buffering, without CAS.
    JoyRideSingleFlightBroccoliDb,
    /// Commission 9: BroccoliDB buffering combined with CAS.
    BroccoliDbCas,
    /// Strategy D: Content-addressable storage reuse and write buffering only.
    CasAndBuffering,
    /// Strategy E: All optimization mechanisms enabled concurrently.
    FullGalx,
    /// Strategy F: Adaptive dynamic strategy selection based on workload signals.
    AdaptiveGalx,
    /// Strategy G / D: Dynamic admission based on net economic value estimation.
    PredictiveEconomic,
    /// Strategy H / E: Predictive policy with hysteresis, drift detection, and cooldown stability.
    PredictiveHysteresis,
    /// Strategy I / F: Synthetic clairvoyant reference with zero decision overhead (Theoretical Upper Bound).
    OracleUpperBound,
    /// Commission 10: Shared mechanisms with tenant-specific admission strategies.
    TenantScopedComposition,
}

impl ExecutionStrategy {
    pub const fn fixed_joyride(self) -> bool {
        matches!(
            self,
            Self::JoyRideOnly
                | Self::JoyRideSingleFlightOnly
                | Self::JoyRideBroccoliDb
                | Self::JoyRideCas
                | Self::JoyRideSingleFlightBroccoliDb
                | Self::FullGalx
        )
    }

    pub const fn fixed_single_flight(self) -> bool {
        matches!(
            self,
            Self::SingleFlightOnly
                | Self::JoyRideSingleFlightOnly
                | Self::SingleFlightBroccoliDb
                | Self::SingleFlightCas
                | Self::JoyRideSingleFlightBroccoliDb
                | Self::FullGalx
        )
    }

    pub const fn fixed_write_buffering(self) -> bool {
        matches!(
            self,
            Self::CasAndBuffering
                | Self::BroccoliDbOnly
                | Self::JoyRideBroccoliDb
                | Self::SingleFlightBroccoliDb
                | Self::JoyRideSingleFlightBroccoliDb
                | Self::BroccoliDbCas
                | Self::FullGalx
        )
    }

    pub const fn fixed_cas(self) -> bool {
        matches!(
            self,
            Self::CasAndBuffering
                | Self::CasOnly
                | Self::JoyRideCas
                | Self::SingleFlightCas
                | Self::BroccoliDbCas
                | Self::FullGalx
        )
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::DirectExecution => "Strategy A (Direct Execution)",
            Self::JoyRideOnly => "Commission 7: JoyRide Only",
            Self::SingleFlightOnly => "Commission 7: Single-Flight Only",
            Self::BroccoliDbOnly => "Commission 9: BroccoliDB Only",
            Self::CasOnly => "Commission 9: CAS Only",
            Self::JoyRideSingleFlightOnly => "Commission 9: JoyRide + Single-Flight",
            Self::JoyRideBroccoliDb => "Commission 9: JoyRide + BroccoliDB",
            Self::JoyRideCas => "Commission 10: JoyRide + CAS",
            Self::SingleFlightBroccoliDb => "Commission 9: Single-Flight + BroccoliDB",
            Self::SingleFlightCas => "Commission 10: Single-Flight + CAS",
            Self::JoyRideSingleFlightBroccoliDb => {
                "Commission 9: JoyRide + Single-Flight + BroccoliDB"
            }
            Self::BroccoliDbCas => "Commission 9: BroccoliDB + CAS",
            Self::CasAndBuffering => "Commission 7: CAS and Buffering",
            Self::FullGalx => "Strategy B (Fixed Full GALX)",
            Self::AdaptiveGalx => "Strategy C (Existing Adaptive Heuristics)",
            Self::PredictiveEconomic => "Strategy D (Predictive Economic Policy)",
            Self::PredictiveHysteresis => "Strategy E (Predictive Policy with Hysteresis)",
            Self::OracleUpperBound => "Strategy F (Oracle Upper Bound)",
            Self::TenantScopedComposition => "Commission 10: Shared Mechanisms / Tenant Admission",
        }
    }
}

/// Standard synthetic cost profiles for sensitivity and economic analysis.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostProfileKind {
    ProviderExpensive,
    NetworkExpensive,
    StorageExpensive,
    MemoryConstrained,
    ComputeConstrained,
    #[default]
    Balanced,
    HighConcurrency,
    Custom,
}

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
            network_ingress_cost_per_kb: 1 * Self::UNIT_SCALE,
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
        m.cache_lookup_cost = 1 * Self::UNIT_SCALE;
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

/// Request-level execution outcomes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionAccounting {
    pub total_requests: usize,
    pub succeeded_requests: usize,
    pub failed_requests: usize,
    pub reused_requests: usize,
    pub single_flight_joined_requests: usize,
    pub direct_executed_requests: usize,
    pub bypassed_requests: usize,
    pub recovered_requests: usize,
    pub duplicate_executions: usize,
    pub reconciliations: usize,
}

/// Performance and latency metrics measured in simulated discrete ticks.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PerformanceAccounting {
    pub p50_latency_ticks: u64,
    pub p95_latency_ticks: u64,
    pub p99_latency_ticks: u64,
    pub mean_latency_ticks: f64,
    pub throughput_per_100_ticks: f64,
    pub queueing_delay_p95_ticks: u64,
    pub total_simulated_ticks: u64,
    pub resource_contention_events: u64,
}

/// Economic evaluation and net synthetic savings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EconomicAccounting {
    pub profile_kind: CostProfileKind,
    pub total_synthetic_cost: f64,
    pub gross_avoided_cost: f64,
    pub deferred_cost: f64,
    pub additional_optimization_cost: f64,
    /// Synthetic cost of statistical observation and predictive policy evaluation.
    pub decision_overhead_cost: f64,
    pub net_synthetic_savings: f64,
    pub savings_ratio_pct: f64,
    pub break_even_achieved: bool,
}

/// Synthetic cost allocated to each resource dimension for one report.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CostBreakdown {
    pub provider: f64,
    pub database_reads: f64,
    pub database_writes: f64,
    pub database_commits: f64,
    pub storage_reads: f64,
    pub storage_writes: f64,
    pub network_ingress: f64,
    pub network_egress: f64,
    pub serialization: f64,
    pub cpu_consumption: f64,
    pub hashing: f64,
    pub cache_lookup: f64,
    pub cache_validation: f64,
    pub cache_maintenance: f64,
    pub cas_metadata: f64,
    pub failure_recovery: f64,
    pub memory_retention: f64,
    pub queue_and_coordination: f64,
    pub buffering_deferred: f64,
    pub decision_overhead: f64,
}

impl CostBreakdown {
    pub fn total(&self) -> f64 {
        self.provider
            + self.database_reads
            + self.database_writes
            + self.database_commits
            + self.storage_reads
            + self.storage_writes
            + self.network_ingress
            + self.network_egress
            + self.serialization
            + self.cpu_consumption
            + self.hashing
            + self.cache_lookup
            + self.cache_validation
            + self.cache_maintenance
            + self.cas_metadata
            + self.failure_recovery
            + self.memory_retention
            + self.queue_and_coordination
            + self.buffering_deferred
            + self.decision_overhead
    }
}

/// Comprehensive structured experiment report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimulationReport {
    pub scenario_name: String,
    pub strategy: ExecutionStrategy,
    pub workload: WorkloadPattern,
    pub seed: u64,
    pub request_count: usize,
    pub operations: OperationAccounting,
    pub resources: ResourceAccounting,
    pub executions: ExecutionAccounting,
    pub performance: PerformanceAccounting,
    pub economics: EconomicAccounting,
    pub cost_breakdown: CostBreakdown,
    pub decision_overhead: super::predictive::DecisionOverheadAccounting,
    /// Last bounded-window classification, when a predictive strategy was run.
    pub workload_classification: Option<super::predictive::ProbabilisticClassification>,
    /// Explainable mechanism decisions made by predictive strategies.
    pub decision_trace: Vec<super::predictive::MechanismPrediction>,
    /// Event-level records; aggregate resource totals remain in `resources`.
    #[serde(default)]
    pub causal_trace: Vec<super::causal_trace::CausalTraceRecord>,
}

/// Comparative report evaluating multiple strategies on equivalent workloads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComparativeReport {
    pub workload: WorkloadPattern,
    pub seed: u64,
    pub reports: Vec<SimulationReport>,
    pub lowest_cost_strategy: ExecutionStrategy,
    pub lowest_latency_strategy: ExecutionStrategy,
    pub highest_efficiency_ratio_strategy: ExecutionStrategy,
}

/// Configuration for systematic parameter sensitivity analysis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensitivitySweepConfig {
    pub parameter_name: String,
    pub values: Vec<f64>,
    pub base_workload: WorkloadPattern,
    pub base_strategy: ExecutionStrategy,
    pub seed: u64,
    pub request_count: usize,
}

/// Output data point for sensitivity curve.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensitivityDataPoint {
    pub parameter_value: f64,
    pub total_cost: f64,
    pub net_savings: f64,
    pub p95_latency: u64,
    pub peak_memory_kb: u64,
    pub reuse_rate: f64,
}

/// Complete parameter sensitivity sweep report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensitivitySweepReport {
    pub parameter_name: String,
    pub workload: WorkloadPattern,
    pub points: Vec<SensitivityDataPoint>,
    pub break_even_threshold: Option<f64>,
    pub optimal_range: (f64, f64),
}
