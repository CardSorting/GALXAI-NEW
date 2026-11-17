// [LAYER: CORE]
//! JoyRide mechanism admission for fixed, heuristic, predictive, and oracle policies.

use crate::core::simulation::adaptive::AdaptiveDecisionEngine;
use crate::core::simulation::classifier::WorkloadClassifier;
use crate::core::simulation::economic_predictor::EconomicPredictor;
use crate::core::simulation::hysteresis::HysteresisController;
use crate::core::simulation::oracle::OracleWorkloadAnalysis;
use crate::core::simulation::policy_trace::{
    record_heuristic_decision, record_hysteresis_outcome, track_prediction,
};
use crate::domain::predictive::OptimizationMechanism;
use crate::domain::predictive::{MechanismPrediction, OptimizationAdmissionDecision};
use crate::domain::simulation::{ExecutionStrategy, SyntheticCostModel, SyntheticRequest};

#[derive(Debug, Clone, Copy)]
pub(super) enum JoyRideDecisionUse {
    Lookup,
    CacheAdmission,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn joyride_enabled(
    strategy: ExecutionStrategy,
    purpose: JoyRideDecisionUse,
    req: &SyntheticRequest,
    req_idx: usize,
    memory_usage_ratio: f64,
    current_tick: u64,
    cost_model: &SyntheticCostModel,
    classifier: &mut WorkloadClassifier,
    hysteresis: &mut HysteresisController,
    decision_trace: &mut Vec<MechanismPrediction>,
    oracle_analysis: Option<&OracleWorkloadAnalysis>,
) -> bool {
    match strategy {
        strategy if strategy.fixed_joyride() => true,
        ExecutionStrategy::AdaptiveGalx => {
            let decision =
                AdaptiveDecisionEngine::decide_cache_admission(req, memory_usage_ratio, cost_model);
            record_heuristic_decision(
                classifier,
                decision_trace,
                OptimizationMechanism::JoyRide,
                decision.allow,
                decision.reason,
                cost_model,
            );
            decision.allow
        }
        ExecutionStrategy::PredictiveEconomic => {
            let features = classifier.extract_features();
            let prediction = track_prediction(
                classifier,
                decision_trace,
                EconomicPredictor::predict_joyride(req, &features, cost_model, memory_usage_ratio),
            );
            prediction.decision != OptimizationAdmissionDecision::Disabled
        }
        ExecutionStrategy::PredictiveHysteresis => {
            let features = classifier.extract_features();
            let prediction = track_prediction(
                classifier,
                decision_trace,
                EconomicPredictor::predict_joyride(req, &features, cost_model, memory_usage_ratio),
            );
            let final_decision = hysteresis.filter_admission(
                "joyride",
                prediction.decision,
                prediction.expected_net_value,
                prediction.confidence,
                current_tick,
                req_idx,
            );
            record_hysteresis_outcome(decision_trace, &prediction, final_decision);
            final_decision != OptimizationAdmissionDecision::Disabled
        }
        ExecutionStrategy::OracleUpperBound => oracle_analysis
            .map(|analysis| match purpose {
                JoyRideDecisionUse::Lookup => analysis.joyride_lookup_requests.contains(&req_idx),
                JoyRideDecisionUse::CacheAdmission => {
                    analysis.future_joyride_hits.contains(&req_idx)
                }
            })
            .unwrap_or(false),
        _ => false,
    }
}
