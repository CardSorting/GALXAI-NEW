// [LAYER: CORE]
//! Synthetic Infrastructure Cost Model & Invariant Evaluator.
//!
//! Evaluates operations across the synthetic cost dimensions, maintaining
//! strict separation between gross avoided, deferred, moved, duplicate, and additional
//! operations, enforcing zero accumulation error via integer micro-cost calculations.

use crate::domain::predictive::DecisionOverheadAccounting;
use crate::domain::simulation::{
    CostBreakdown, EconomicAccounting, OperationAccounting, ResourceAccounting, SyntheticCostModel,
};

/// Evaluates synthetic economic metrics and enforces accounting invariants.
pub struct CostModelEvaluator;

impl CostModelEvaluator {
    pub fn cost_breakdown(
        model: &SyntheticCostModel,
        ops: &OperationAccounting,
        resources: &ResourceAccounting,
        decision_overhead: &DecisionOverheadAccounting,
    ) -> CostBreakdown {
        let unit_scale = SyntheticCostModel::UNIT_SCALE as f64;
        let cost = |micro_units: u128| micro_units as f64 / unit_scale;
        let kib = |bytes: u64| bytes.saturating_add(1023) / 1024;
        let serialization_kb = if ops.bytes_serialized > 0 {
            kib(ops.bytes_serialized)
        } else {
            ops.serialization_operations
        };
        let hashing_kb = if ops.bytes_hashed > 0 {
            kib(ops.bytes_hashed)
        } else {
            ops.hashing_operations
        };
        let decision_cpu = resources
            .decision_cpu_units
            .min(resources.synthetic_cpu_units);
        let decision_work_micro = (decision_overhead.total_cpu_units() as u128)
            * model.cache_lookup_cost as u128
            + (decision_overhead.total_decision_operations() as u128)
                * model.cache_validation_cost as u128;

        CostBreakdown {
            provider: cost(
                ops.provider_invocations as u128 * model.provider_invocation_cost as u128,
            ),
            database_reads: cost(ops.database_reads as u128 * model.database_read_cost as u128),
            database_writes: cost(ops.database_writes as u128 * model.database_write_cost as u128),
            database_commits: cost(
                ops.database_commit_operations as u128 * model.database_commit_cost as u128,
            ),
            storage_reads: cost(ops.object_storage_reads as u128 * model.storage_read_cost as u128),
            storage_writes: cost(
                ops.object_storage_writes as u128 * model.storage_write_cost as u128,
            ),
            network_ingress: cost(
                kib(ops.network_ingress_bytes) as u128 * model.network_ingress_cost_per_kb as u128,
            ),
            network_egress: cost(
                kib(ops.network_egress_bytes) as u128 * model.network_egress_cost_per_kb as u128,
            ),
            serialization: cost(serialization_kb as u128 * model.serialization_cost_per_kb as u128),
            cpu_consumption: cost(
                resources.synthetic_cpu_units.saturating_sub(decision_cpu) as u128
                    * model.cpu_unit_cost as u128,
            ),
            hashing: cost(hashing_kb as u128 * model.hashing_cost_per_kb as u128),
            cache_lookup: cost(ops.cache_lookups as u128 * model.cache_lookup_cost as u128),
            cache_validation: cost(
                ops.cache_validations as u128 * model.cache_validation_cost as u128,
            ),
            cache_maintenance: cost(
                (ops.cache_admissions + ops.cache_evictions + ops.cache_invalidations) as u128
                    * model.cache_maintenance_cost as u128,
            ),
            cas_metadata: cost(
                (ops.cas_reference_updates + ops.cas_gc_blobs_collected) as u128
                    * model.cas_metadata_cost as u128,
            ),
            failure_recovery: cost(
                ops.failure_recovery_operations as u128 * model.failure_recovery_cost as u128,
            ),
            memory_retention: cost(
                (kib(resources.memory_time_byte_ticks) as u128
                    + kib(decision_overhead.memory_tracking_byte_ticks) as u128)
                    * model.memory_retention_cost_per_kb_tick as u128,
            ),
            queue_and_coordination: cost(
                (ops.queue_operations as u128 + decision_overhead.policy_state_transitions as u128)
                    * model.queue_operation_cost as u128,
            ),
            buffering_deferred: cost(
                ops.operations_deferred as u128 * model.buffering_deferred_cost as u128,
            ),
            decision_overhead: cost(decision_work_micro),
        }
    }

    /// Calculate the total synthetic cost (in standard synthetic cost units, f64)
    /// based on operation counts and resource consumption.
    pub fn calculate_total_cost(
        model: &SyntheticCostModel,
        ops: &OperationAccounting,
        resources: &ResourceAccounting,
    ) -> f64 {
        let mut total_micro: u128 = 0;

        // 1. Provider invocations
        total_micro +=
            (ops.provider_invocations as u128) * (model.provider_invocation_cost as u128);

        // 2. Database reads
        total_micro += (ops.database_reads as u128) * (model.database_read_cost as u128);

        // 3. Database writes (persisted writes)
        total_micro += (ops.database_writes as u128) * (model.database_write_cost as u128);
        total_micro +=
            (ops.database_commit_operations as u128) * (model.database_commit_cost as u128);

        // 4. Object storage reads
        total_micro += (ops.object_storage_reads as u128) * (model.storage_read_cost as u128);

        // 5. Object storage writes
        total_micro += (ops.object_storage_writes as u128) * (model.storage_write_cost as u128);

        // 6. Network ingress
        let ingress_kb = (ops.network_ingress_bytes + 1023) / 1024;
        total_micro += (ingress_kb as u128) * (model.network_ingress_cost_per_kb as u128);

        // 7. Network egress
        let egress_kb = (ops.network_egress_bytes + 1023) / 1024;
        total_micro += (egress_kb as u128) * (model.network_egress_cost_per_kb as u128);

        // 8. Serialization (scaled by KB serialized, or 1KB per operation minimum)
        let serialization_kb = if ops.bytes_serialized > 0 {
            (ops.bytes_serialized + 1023) / 1024
        } else {
            ops.serialization_operations
        };
        total_micro += (serialization_kb as u128) * (model.serialization_cost_per_kb as u128);

        // Generic virtual CPU is distinct from operation-specific hashing/serialization costs.
        total_micro += (resources
            .synthetic_cpu_units
            .saturating_sub(resources.decision_cpu_units) as u128)
            * model.cpu_unit_cost as u128;

        // 9. Hashing (scaled by KB hashed, or 1KB per operation minimum)
        let hashing_kb = if ops.bytes_hashed > 0 {
            (ops.bytes_hashed + 1023) / 1024
        } else {
            ops.hashing_operations
        };
        total_micro += (hashing_kb as u128) * (model.hashing_cost_per_kb as u128);

        // 10. Cache lookup & 11-point validation
        total_micro += (ops.cache_lookups as u128) * (model.cache_lookup_cost as u128);
        total_micro += (ops.cache_validations as u128) * (model.cache_validation_cost as u128);
        total_micro += ((ops.cache_admissions + ops.cache_evictions + ops.cache_invalidations)
            as u128)
            * model.cache_maintenance_cost as u128;
        total_micro += ((ops.cas_reference_updates + ops.cas_gc_blobs_collected) as u128)
            * model.cas_metadata_cost as u128;
        total_micro +=
            (ops.failure_recovery_operations as u128) * model.failure_recovery_cost as u128;

        // 11. Memory retention (memory-time units: byte-ticks converted to kb-ticks)
        let memory_time_kb_ticks = resources.memory_time_byte_ticks.saturating_add(1023) / 1024;
        total_micro +=
            (memory_time_kb_ticks as u128) * (model.memory_retention_cost_per_kb_tick as u128);

        // 12. Queue & coordination operations
        total_micro += (ops.queue_operations as u128) * (model.queue_operation_cost as u128);

        // 13. Buffering deferred cost (active memory pressure while writes are deferred)
        total_micro += (ops.operations_deferred as u128) * (model.buffering_deferred_cost as u128);

        // 14. Decision-making & observation overhead
        let decision_micro = (resources.decision_cpu_units as u128)
            * (model.cache_lookup_cost as u128)
            + (ops.decision_operations as u128) * (model.cache_validation_cost as u128);
        total_micro += decision_micro;

        (total_micro as f64) / (SyntheticCostModel::UNIT_SCALE as f64)
    }

    fn calculate_total_cost_with_decision_memory(
        model: &SyntheticCostModel,
        ops: &OperationAccounting,
        resources: &ResourceAccounting,
        decision_overhead: &DecisionOverheadAccounting,
    ) -> f64 {
        Self::calculate_total_cost(model, ops, resources)
            + ((decision_overhead
                .memory_tracking_byte_ticks
                .saturating_add(1023)
                / 1024) as f64
                * model.memory_retention_cost_per_kb_tick as f64)
                / SyntheticCostModel::UNIT_SCALE as f64
            + (decision_overhead.policy_state_transitions as f64
                * model.queue_operation_cost as f64)
                / SyntheticCostModel::UNIT_SCALE as f64
    }

    /// Calculate the gross synthetic cost that was avoided through optimizations.
    pub fn calculate_gross_avoided_cost(
        model: &SyntheticCostModel,
        ops: &OperationAccounting,
    ) -> f64 {
        let mut avoided_micro: u128 = 0;

        // Provider calls avoided
        avoided_micro +=
            (ops.gross_operations_avoided as u128) * (model.provider_invocation_cost as u128);

        // Coalesced writes avoided
        avoided_micro += (ops.coalesced_writes as u128) * (model.database_write_cost as u128);

        // Batch flushes avoid transaction setup costs independent of row coalescing.
        avoided_micro +=
            (ops.database_commits_avoided as u128) * (model.database_commit_cost as u128);

        // Coalesced reads avoided
        avoided_micro += (ops.coalesced_reads as u128) * (model.database_read_cost as u128);

        // CAS object uploads avoided
        avoided_micro += (ops.cas_deduplicated_blobs as u128) * (model.storage_write_cost as u128);

        // CAS network egress avoided
        let cas_avoided_kb = (ops.cas_bytes_avoided + 1023) / 1024;
        avoided_micro += (cas_avoided_kb as u128) * (model.network_egress_cost_per_kb as u128);

        (avoided_micro as f64) / (SyntheticCostModel::UNIT_SCALE as f64)
    }

    /// Calculate optimization overhead cost (the additional operations introduced
    /// specifically to run JoyRide, CAS hashing, and single-flight coordination).
    pub fn calculate_optimization_overhead_cost(
        model: &SyntheticCostModel,
        ops: &OperationAccounting,
    ) -> f64 {
        let mut overhead_micro: u128 = 0;

        overhead_micro += (ops.cache_lookups as u128) * (model.cache_lookup_cost as u128);
        overhead_micro += (ops.cache_validations as u128) * (model.cache_validation_cost as u128);
        overhead_micro += ((ops.cache_admissions + ops.cache_evictions + ops.cache_invalidations)
            as u128)
            * model.cache_maintenance_cost as u128;
        overhead_micro += ((ops.cas_reference_updates + ops.cas_gc_blobs_collected) as u128)
            * model.cas_metadata_cost as u128;
        let hashing_kb = if ops.bytes_hashed > 0 {
            (ops.bytes_hashed + 1023) / 1024
        } else {
            ops.hashing_operations
        };
        overhead_micro += (hashing_kb as u128) * (model.hashing_cost_per_kb as u128);

        let serialization_kb = if ops.bytes_serialized > 0 {
            (ops.bytes_serialized + 1023) / 1024
        } else {
            ops.serialization_operations
        };
        overhead_micro += (serialization_kb as u128) * (model.serialization_cost_per_kb as u128);
        overhead_micro += (ops.single_flight_joins as u128) * (model.queue_operation_cost as u128);

        (overhead_micro as f64) / (SyntheticCostModel::UNIT_SCALE as f64)
    }

    /// Perform a full economic accounting comparison between baseline direct execution
    /// and an optimized strategy report.
    pub fn evaluate_economics(
        model: &SyntheticCostModel,
        baseline_cost: f64,
        ops: &OperationAccounting,
        resources: &ResourceAccounting,
        decision_overhead: &DecisionOverheadAccounting,
    ) -> EconomicAccounting {
        let total_synthetic_cost = Self::calculate_total_cost_with_decision_memory(
            model,
            ops,
            resources,
            decision_overhead,
        );
        let gross_avoided_cost = Self::calculate_gross_avoided_cost(model, ops);
        let deferred_cost = ((ops.operations_deferred as u128
            * model.buffering_deferred_cost as u128) as f64)
            / (SyntheticCostModel::UNIT_SCALE as f64);
        let additional_optimization_cost = Self::calculate_optimization_overhead_cost(model, ops);
        let decision_overhead_cost = decision_overhead.calculate_overhead_cost(model);

        let net_synthetic_savings = baseline_cost - total_synthetic_cost;
        let savings_ratio_pct = if baseline_cost > 0.0 {
            (net_synthetic_savings / baseline_cost) * 100.0
        } else {
            0.0
        };

        EconomicAccounting {
            profile_kind: model.profile_kind,
            total_synthetic_cost,
            gross_avoided_cost,
            deferred_cost,
            additional_optimization_cost,
            decision_overhead_cost,
            net_synthetic_savings,
            savings_ratio_pct,
            break_even_achieved: net_synthetic_savings > 0.0,
        }
    }

    /// Verify strict accounting invariants required by Section 4 of Commission 7:
    /// - Deferred operations are never counted as eliminated.
    /// - Avoided operations are never counted twice.
    pub fn assert_accounting_invariants(ops: &OperationAccounting) -> Result<(), &'static str> {
        // Invariant 1: Avoided operations must never exceed the legitimate sum of non-overlapping
        // eliminated mechanisms (ensuring deferred operations are never counted as eliminated,
        // and avoiding double counting).
        let legitimate_avoided = ops.operations_moved
            + ops.single_flight_duplicate_leaders_avoided
            + ops.coalesced_writes
            + ops.cas_deduplicated_blobs;

        if ops.gross_operations_avoided > legitimate_avoided {
            return Err("Deferred operations must not be categorized as eliminated");
        }

        // Invariant 2: Gross avoided operations must equal specific sub-avoidance counters
        let provider_avoided = ops.gross_operations_avoided;
        let single_flight_dedup = ops.single_flight_duplicate_leaders_avoided;
        let cache_reuse = ops.operations_moved;
        // Total avoided must account for non-overlapping mechanisms
        if provider_avoided < (single_flight_dedup + cache_reuse) {
            return Err(
                "Avoided operations accounting invariant violated: avoided < (coalesced + reused)",
            );
        }

        Ok(())
    }
}
