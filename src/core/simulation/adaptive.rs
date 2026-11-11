// [LAYER: CORE]
//! Adaptive Optimization Research Engine for Zenith Commission 7.
//!
//! Provides transparent, deterministic, explainable heuristic decision-making
//! evaluating when to enable or disable reuse, coordination, buffering, and CAS.

use crate::domain::simulation::{SyntheticCostModel, SyntheticRequest};

/// Explainable decision regarding cache admission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdaptiveDecision {
    pub allow: bool,
    pub reason: &'static str,
}

/// Adaptive decision policy engine.
pub struct AdaptiveDecisionEngine;

impl AdaptiveDecisionEngine {
    /// Decide whether to admit an execution result into JoyRide cache.
    pub fn decide_cache_admission(
        req: &SyntheticRequest,
        memory_usage_ratio: f64,
        cost_model: &SyntheticCostModel,
    ) -> AdaptiveDecision {
        if req.is_side_effecting {
            return AdaptiveDecision {
                allow: false,
                reason: "side_effecting_tool_calls_prohibit_cache_reuse",
            };
        }

        // Under severe memory pressure (>85%), reject large entries
        if memory_usage_ratio > 0.85 && req.payload_bytes > 64 * 1024 {
            return AdaptiveDecision {
                allow: false,
                reason: "memory_pressure_shedding_large_payloads",
            };
        }

        // If memory retention cost over estimated TTL exceeds provider cost, reject
        let retention_cost_estimate =
            (req.payload_bytes as u64 / 1024) * cost_model.memory_retention_cost_per_kb_tick * 50; // 50 ticks estimate
        if retention_cost_estimate > cost_model.provider_invocation_cost {
            return AdaptiveDecision {
                allow: false,
                reason: "retention_cost_exceeds_provider_savings",
            };
        }

        AdaptiveDecision {
            allow: true,
            reason: "positive_expected_roi_on_cache_reuse",
        }
    }

    /// Decide whether to coordinate identical concurrent requests via single-flight.
    pub fn decide_single_flight(
        req: &SyntheticRequest,
        queue_depth: usize,
        cost_model: &SyntheticCostModel,
    ) -> AdaptiveDecision {
        if req.is_side_effecting {
            return AdaptiveDecision {
                allow: false,
                reason: "side_effecting_bypass",
            };
        }

        // If queue depth is extreme (>500) and coordination cost is high, bypass
        if queue_depth > 500 && cost_model.queue_operation_cost > 500_000 {
            return AdaptiveDecision {
                allow: false,
                reason: "queue_saturation_shed_coordination",
            };
        }

        AdaptiveDecision {
            allow: true,
            reason: "coordination_deduplication_profitable",
        }
    }

    /// Decide whether to use CAS hashing or ordinary object upload.
    pub fn decide_cas_usage(
        payload_bytes: usize,
        cost_model: &SyntheticCostModel,
    ) -> AdaptiveDecision {
        // For tiny payloads (< 256 bytes), SHA-256 compute overhead can exceed transfer savings
        if payload_bytes < 256 && cost_model.hashing_cost_per_kb > cost_model.storage_write_cost {
            return AdaptiveDecision {
                allow: false,
                reason: "hashing_overhead_exceeds_upload_savings_on_tiny_payload",
            };
        }

        AdaptiveDecision {
            allow: true,
            reason: "cas_content_deduplication_beneficial",
        }
    }

    /// Decide whether to buffer writes in memory or persist immediately.
    pub fn decide_buffering(
        memory_usage_ratio: f64,
        cost_model: &SyntheticCostModel,
    ) -> AdaptiveDecision {
        if memory_usage_ratio > 0.90 {
            return AdaptiveDecision {
                allow: false,
                reason: "memory_saturation_demands_immediate_persistence",
            };
        }

        if cost_model.database_write_cost > cost_model.buffering_deferred_cost * 2 {
            return AdaptiveDecision {
                allow: true,
                reason: "write_coalescing_and_batching_favorable",
            };
        }

        AdaptiveDecision {
            allow: true,
            reason: "default_durable_buffering",
        }
    }
}
