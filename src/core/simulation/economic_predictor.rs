// [LAYER: CORE]
//! Predictive Economic Value Estimator & Dynamic Admission Engine.
//!
//! Evaluates the expected net economic value of individual optimization mechanisms
//! (JoyRide, Single-Flight, BroccoliDB Buffering, CAS Deduplication) before committing
//! infrastructure resources, producing explainable admissions, probe admissions, or deliberate
//! Direct Execution decisions based on bounded-window statistical features and cost models.

use crate::domain::predictive::{
    MechanismPrediction, OptimizationAdmissionDecision, OptimizationMechanism, WorkloadFeatures,
};
use crate::domain::simulation::{SyntheticCostModel, SyntheticRequest};

pub struct EconomicPredictor;

impl EconomicPredictor {
    fn estimate_decision_cost(cost_model: &SyntheticCostModel) -> f64 {
        let micro =
            (5 * cost_model.cache_lookup_cost as u128) + cost_model.cache_validation_cost as u128;
        micro as f64 / SyntheticCostModel::UNIT_SCALE as f64
    }

    /// Predict the net economic value and admission decision for JoyRide execution caching.
    pub fn predict_joyride(
        req: &SyntheticRequest,
        features: &WorkloadFeatures,
        cost_model: &SyntheticCostModel,
        memory_usage_ratio: f64,
    ) -> MechanismPrediction {
        if req.is_side_effecting {
            return MechanismPrediction {
                mechanism: OptimizationMechanism::JoyRide,
                decision: OptimizationAdmissionDecision::Disabled,
                expected_avoided_cost: 0.0,
                expected_overhead_cost: 0.0,
                expected_decision_cost: 0.0,
                expected_net_value: 0.0,
                confidence: 1.0,
                explanation: "side_effecting_prohibits_cache_reuse".to_string(),
            };
        }

        // Expected hit probability based on observed key reuse and temporal locality
        let p_hit = (features.key_reuse_probability * (1.0 - features.volatility_rate * 0.5))
            .clamp(0.0, 1.0);

        // Expected avoided provider cost per hit in standard units
        let provider_cost_unit =
            (cost_model.provider_invocation_cost as f64) / (SyntheticCostModel::UNIT_SCALE as f64);
        let db_write_unit =
            cost_model.database_write_cost as f64 / SyntheticCostModel::UNIT_SCALE as f64;
        let storage_write_unit =
            cost_model.storage_write_cost as f64 / SyntheticCostModel::UNIT_SCALE as f64;
        let response_kb = ((req.expected_tokens as u64 * 4 + 1023) / 1024) as f64;
        let response_egress_unit = response_kb * cost_model.network_egress_cost_per_kb as f64
            / SyntheticCostModel::UNIT_SCALE as f64;
        let expected_avoided = p_hit
            * (provider_cost_unit + db_write_unit + storage_write_unit + response_egress_unit);

        // Estimated cache overhead: lookup + validation + memory retention over estimated TTL
        let lookup_cost =
            (cost_model.cache_lookup_cost as f64) / (SyntheticCostModel::UNIT_SCALE as f64);
        let val_cost =
            (cost_model.cache_validation_cost as f64) / (SyntheticCostModel::UNIT_SCALE as f64);
        let cache_bytes = req.payload_bytes as u64 + req.expected_tokens as u64 * 4;
        let payload_kb = ((cache_bytes + 1023) / 1024).max(1);
        let est_retention_ticks = 100u64;
        let memory_retention_cost = ((payload_kb
            * cost_model.memory_retention_cost_per_kb_tick
            * est_retention_ticks) as f64)
            / (SyntheticCostModel::UNIT_SCALE as f64);

        let mut expected_overhead = lookup_cost + val_cost + memory_retention_cost;

        // Under severe memory pressure (>85%), penalize overhead
        if memory_usage_ratio > 0.85 {
            expected_overhead *= 2.0;
        }

        let decision_cost = Self::estimate_decision_cost(cost_model);
        let expected_net_value = expected_avoided - expected_overhead - decision_cost;

        let confidence =
            (features.total_requests as f64 / features.window_size.max(1) as f64).clamp(0.1, 1.0);

        let (decision, explanation) = if expected_net_value > 0.0 {
            (
                OptimizationAdmissionDecision::Enabled,
                format!(
                    "Positive expected ROI: E[hit]={:.2}, E[avoided]={:.2}, overhead={:.2}, net={:.2}",
                    p_hit, expected_avoided, expected_overhead, expected_net_value
                ),
            )
        } else if confidence < 0.40 && features.total_requests < 15 {
            (
                OptimizationAdmissionDecision::Probe,
                format!(
                    "Low confidence ({:.2}): probing cache admission for bounded observation",
                    confidence
                ),
            )
        } else {
            (
                OptimizationAdmissionDecision::Disabled,
                format!(
                    "Direct Execution superior: E[hit]={:.2}, E[avoided]={:.2} < overhead={:.2}",
                    p_hit, expected_avoided, expected_overhead
                ),
            )
        };

        MechanismPrediction {
            mechanism: OptimizationMechanism::JoyRide,
            decision,
            expected_avoided_cost: expected_avoided,
            expected_overhead_cost: expected_overhead,
            expected_decision_cost: decision_cost,
            expected_net_value,
            confidence,
            explanation,
        }
    }

    /// Predict the net economic value and admission decision for Single-Flight request coordination.
    pub fn predict_single_flight(
        req: &SyntheticRequest,
        features: &WorkloadFeatures,
        cost_model: &SyntheticCostModel,
        queue_depth: usize,
    ) -> MechanismPrediction {
        if req.is_side_effecting {
            return MechanismPrediction {
                mechanism: OptimizationMechanism::SingleFlight,
                decision: OptimizationAdmissionDecision::Disabled,
                expected_avoided_cost: 0.0,
                expected_overhead_cost: 0.0,
                expected_decision_cost: 0.0,
                expected_net_value: 0.0,
                confidence: 1.0,
                explanation: "side_effecting_tool_calls_bypass_single_flight".to_string(),
            };
        }

        // Expected join probability based on observed concurrency overlap rate
        let p_join = features.concurrency_overlap_rate.clamp(0.0, 1.0);

        let provider_cost_unit =
            (cost_model.provider_invocation_cost as f64) / (SyntheticCostModel::UNIT_SCALE as f64);
        let db_write_unit =
            cost_model.database_write_cost as f64 / SyntheticCostModel::UNIT_SCALE as f64;
        let storage_write_unit =
            cost_model.storage_write_cost as f64 / SyntheticCostModel::UNIT_SCALE as f64;
        let response_kb = ((req.expected_tokens as u64 * 4 + 1023) / 1024) as f64;
        let response_egress_unit = response_kb * cost_model.network_egress_cost_per_kb as f64
            / SyntheticCostModel::UNIT_SCALE as f64;
        let expected_avoided = p_join
            * (provider_cost_unit + db_write_unit + storage_write_unit + response_egress_unit);

        let queue_cost_unit =
            (cost_model.queue_operation_cost as f64) / (SyntheticCostModel::UNIT_SCALE as f64);
        let mut expected_overhead = queue_cost_unit * 2.0; // entry check + lock acquisition

        if queue_depth > 500 {
            expected_overhead *= 3.0; // queue saturation penalty
        }

        let decision_cost = Self::estimate_decision_cost(cost_model);
        let expected_net_value = expected_avoided - expected_overhead - decision_cost;
        let confidence =
            (features.total_requests as f64 / features.window_size.max(1) as f64).clamp(0.1, 1.0);

        let (decision, explanation) = if expected_net_value > 0.0 {
            (
                OptimizationAdmissionDecision::Enabled,
                format!(
                    "Single-flight profitable: E[join]={:.2}, E[avoided]={:.2}, overhead={:.2}, net={:.2}",
                    p_join, expected_avoided, expected_overhead, expected_net_value
                ),
            )
        } else {
            (
                OptimizationAdmissionDecision::Disabled,
                format!(
                    "Direct concurrency: E[join]={:.2} insufficient to justify coordination overhead={:.2}",
                    p_join, expected_overhead
                ),
            )
        };

        MechanismPrediction {
            mechanism: OptimizationMechanism::SingleFlight,
            decision,
            expected_avoided_cost: expected_avoided,
            expected_overhead_cost: expected_overhead,
            expected_decision_cost: decision_cost,
            expected_net_value,
            confidence,
            explanation,
        }
    }

    /// Predict the net economic value and admission decision for BroccoliDB write buffering.
    pub fn predict_buffering(
        features: &WorkloadFeatures,
        cost_model: &SyntheticCostModel,
        memory_usage_ratio: f64,
    ) -> MechanismPrediction {
        if memory_usage_ratio > 0.90 {
            return MechanismPrediction {
                mechanism: OptimizationMechanism::WriteBuffering,
                decision: OptimizationAdmissionDecision::Disabled,
                expected_avoided_cost: 0.0,
                expected_overhead_cost: 0.0,
                expected_decision_cost: 0.0,
                expected_net_value: 0.0,
                confidence: 1.0,
                explanation: "memory_saturation_demands_immediate_persistence".to_string(),
            };
        }

        // Expected coalescing rate based on key reuse and temporal locality
        let p_coalesce =
            (features.key_reuse_probability * features.temporal_locality_score).clamp(0.0, 1.0);

        let db_write_cost =
            (cost_model.database_write_cost as f64) / (SyntheticCostModel::UNIT_SCALE as f64);
        let expected_avoided = p_coalesce * db_write_cost;

        let deferred_cost =
            (cost_model.buffering_deferred_cost as f64) / (SyntheticCostModel::UNIT_SCALE as f64);
        let flush_overhead = ((cost_model.queue_operation_cost as f64)
            / (SyntheticCostModel::UNIT_SCALE as f64))
            * 0.1;
        let expected_overhead = deferred_cost + flush_overhead;

        let decision_cost = Self::estimate_decision_cost(cost_model);
        let expected_net_value = expected_avoided - expected_overhead - decision_cost;
        let confidence =
            (features.total_requests as f64 / features.window_size.max(1) as f64).clamp(0.1, 1.0);

        let (decision, explanation) = if expected_net_value > 0.0 {
            (
                OptimizationAdmissionDecision::Enabled,
                format!(
                    "Write buffering profitable: E[coalesce]={:.2}, E[avoided]={:.2}, overhead={:.2}, net={:.2}",
                    p_coalesce, expected_avoided, expected_overhead, expected_net_value
                ),
            )
        } else {
            (
                OptimizationAdmissionDecision::Disabled,
                format!(
                    "Immediate persistence preferred: E[coalesce]={:.2} does not cover buffering overhead={:.2}",
                    p_coalesce, expected_overhead
                ),
            )
        };

        MechanismPrediction {
            mechanism: OptimizationMechanism::WriteBuffering,
            decision,
            expected_avoided_cost: expected_avoided,
            expected_overhead_cost: expected_overhead,
            expected_decision_cost: decision_cost,
            expected_net_value,
            confidence,
            explanation,
        }
    }

    /// Predict the net economic value and admission decision for CAS deduplication.
    pub fn predict_cas(
        payload_bytes: usize,
        features: &WorkloadFeatures,
        cost_model: &SyntheticCostModel,
    ) -> MechanismPrediction {
        // Tiny payloads (< 256 bytes) rarely justify SHA-256 hashing overhead
        if payload_bytes < 256 && cost_model.hashing_cost_per_kb > cost_model.storage_write_cost {
            return MechanismPrediction {
                mechanism: OptimizationMechanism::CasDeduplication,
                decision: OptimizationAdmissionDecision::Disabled,
                expected_avoided_cost: 0.0,
                expected_overhead_cost: 0.0,
                expected_decision_cost: 0.0,
                expected_net_value: 0.0,
                confidence: 1.0,
                explanation: "tiny_payload_hashing_overhead_exceeds_upload_savings".to_string(),
            };
        }

        // Expected duplicate blob probability
        let p_dup = features.payload_reuse_probability.clamp(0.0, 1.0);

        let storage_write_cost =
            (cost_model.storage_write_cost as f64) / (SyntheticCostModel::UNIT_SCALE as f64);
        let egress_cost = (((payload_bytes as u64 + 1023) / 1024
            * cost_model.network_egress_cost_per_kb) as f64)
            / (SyntheticCostModel::UNIT_SCALE as f64);
        let expected_avoided = p_dup * (storage_write_cost + egress_cost);

        let payload_kb = ((payload_bytes as u64 + 1023) / 1024).max(1);
        let hash_cost = ((payload_kb * cost_model.hashing_cost_per_kb) as f64)
            / (SyntheticCostModel::UNIT_SCALE as f64);
        let ser_cost = ((payload_kb * cost_model.serialization_cost_per_kb) as f64)
            / (SyntheticCostModel::UNIT_SCALE as f64);
        let expected_overhead = hash_cost + ser_cost;

        let decision_cost = Self::estimate_decision_cost(cost_model);
        let expected_net_value = expected_avoided - expected_overhead - decision_cost;
        let confidence =
            (features.total_requests as f64 / features.window_size.max(1) as f64).clamp(0.1, 1.0);

        let (decision, explanation) = if expected_net_value > 0.0 {
            (
                OptimizationAdmissionDecision::Enabled,
                format!(
                    "CAS deduplication profitable: E[dup]={:.2}, E[avoided]={:.2}, overhead={:.2}, net={:.2}",
                    p_dup, expected_avoided, expected_overhead, expected_net_value
                ),
            )
        } else {
            (
                OptimizationAdmissionDecision::Disabled,
                format!(
                    "Ordinary upload superior: E[dup]={:.2} does not offset hashing overhead={:.2}",
                    p_dup, expected_overhead
                ),
            )
        };

        MechanismPrediction {
            mechanism: OptimizationMechanism::CasDeduplication,
            decision,
            expected_avoided_cost: expected_avoided,
            expected_overhead_cost: expected_overhead,
            expected_decision_cost: decision_cost,
            expected_net_value,
            confidence,
            explanation,
        }
    }
}
