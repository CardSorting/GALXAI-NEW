// [LAYER: CORE]
//! Bounded policy decision trace and hysteresis explanation helpers.

use crate::core::simulation::classifier::WorkloadClassifier;
use crate::domain::predictive::OptimizationMechanism;
use crate::domain::predictive::{MechanismPrediction, OptimizationAdmissionDecision};
use crate::domain::simulation::SyntheticCostModel;

pub(super) fn track_prediction(
    classifier: &mut WorkloadClassifier,
    trace: &mut Vec<MechanismPrediction>,
    prediction: MechanismPrediction,
) -> MechanismPrediction {
    classifier.overhead.record_prediction();
    if trace.len() >= 2_000 {
        trace.remove(0);
    }
    trace.push(prediction.clone());
    prediction
}

pub(super) fn record_hysteresis_outcome(
    trace: &mut [MechanismPrediction],
    prediction: &MechanismPrediction,
    final_decision: OptimizationAdmissionDecision,
) {
    if let Some(entry) = trace
        .iter_mut()
        .rev()
        .find(|entry| entry.mechanism == prediction.mechanism)
    {
        entry.decision = final_decision;
        if final_decision != prediction.decision {
            entry.explanation = format!(
                "{}; hysteresis kept {:?} after candidate {:?} (confidence {:.2}, expected net {:.2})",
                entry.explanation,
                final_decision,
                prediction.decision,
                prediction.confidence,
                prediction.expected_net_value,
            );
        } else {
            entry.explanation = format!(
                "{}; hysteresis accepted {:?}",
                entry.explanation, final_decision,
            );
        }
    }
}

pub(super) fn record_heuristic_decision(
    classifier: &mut WorkloadClassifier,
    trace: &mut Vec<MechanismPrediction>,
    mechanism: OptimizationMechanism,
    enabled: bool,
    reason: &str,
    cost_model: &SyntheticCostModel,
) {
    classifier.overhead.record_heuristic_evaluation();
    let decision = if enabled {
        OptimizationAdmissionDecision::Enabled
    } else {
        OptimizationAdmissionDecision::Disabled
    };
    let decision_cost = (cost_model.cache_lookup_cost + cost_model.cache_validation_cost) as f64
        / SyntheticCostModel::UNIT_SCALE as f64;
    if trace.len() >= 2_000 {
        trace.remove(0);
    }
    trace.push(MechanismPrediction {
        mechanism,
        decision,
        expected_avoided_cost: 0.0,
        expected_overhead_cost: decision_cost,
        expected_decision_cost: decision_cost,
        expected_net_value: 0.0,
        confidence: 1.0,
        explanation: format!("Commission 7 heuristic rule: {reason}"),
    });
}
