// [LAYER: CORE]
//! Workload Drift Detection, Hysteresis, and Policy Stability Controller.
//!
//! Enforces confidence hurdles, cooldown periods, and switching-cost thresholds to prevent
//! policy oscillation during transitions, and tracks empirical adaptation latency, unnecessary
//! optimization duration, and classification accuracy.

use crate::domain::predictive::{
    HysteresisConfig, OptimizationAdmissionDecision, TransitionKind, TransitionMetrics,
    WorkloadFeatures,
};
use crate::domain::simulation::WorkloadPattern;

/// State tracker for an individual optimization mechanism under hysteresis control.
#[derive(Debug, Clone)]
struct MechanismState {
    current_decision: OptimizationAdmissionDecision,
    last_switch_tick: Option<u64>,
    last_evaluation_tick: Option<u64>,
    oscillation_count: usize,
}

impl Default for MechanismState {
    fn default() -> Self {
        Self {
            current_decision: OptimizationAdmissionDecision::Disabled,
            last_switch_tick: None,
            last_evaluation_tick: None,
            oscillation_count: 0,
        }
    }
}

/// Controller managing policy stability, drift detection, and adaptation metrics.
#[derive(Debug, Clone)]
pub struct HysteresisController {
    config: HysteresisConfig,
    baseline_features: Option<WorkloadFeatures>,
    joyride_state: MechanismState,
    single_flight_state: MechanismState,
    buffering_state: MechanismState,
    cas_state: MechanismState,

    // Transition tracking
    pub transition_metrics: TransitionMetrics,
    pub policy_state_transitions: u64,
    drift_detected: bool,
    first_adaptation_occurred: bool,
    correct_post_transition_classifications: usize,
    total_post_transition_classifications: usize,
}

impl HysteresisController {
    pub fn new(config: HysteresisConfig) -> Self {
        Self {
            config,
            baseline_features: None,
            joyride_state: MechanismState::default(),
            single_flight_state: MechanismState::default(),
            buffering_state: MechanismState::default(),
            cas_state: MechanismState::default(),
            transition_metrics: TransitionMetrics::default(),
            policy_state_transitions: 0,
            drift_detected: false,
            first_adaptation_occurred: false,
            correct_post_transition_classifications: 0,
            total_post_transition_classifications: 0,
        }
    }

    /// Set an explicit transition trigger point for tracking adaptation metrics.
    pub fn mark_transition_start(&mut self, kind: TransitionKind, tick: u64, request_index: usize) {
        self.transition_metrics.transition_kind = Some(kind);
        self.transition_metrics.transition_start_tick = tick;
        self.transition_metrics.transition_start_request = request_index;
    }

    /// Check for workload drift between current window features and baseline.
    pub fn check_drift(
        &mut self,
        current: &WorkloadFeatures,
        current_tick: u64,
        current_request_idx: usize,
    ) -> bool {
        if self.baseline_features.is_none() {
            if current.total_requests >= self.config.observation_window_size {
                self.baseline_features = Some(current.clone());
            }
            return false;
        }

        let base = self.baseline_features.as_ref().unwrap();
        // Compute normalized statistical feature distance
        let d_reuse = (current.key_reuse_probability - base.key_reuse_probability).abs();
        let d_entropy = (current.frequency_entropy - base.frequency_entropy).abs();
        let d_volatility = (current.volatility_rate - base.volatility_rate).abs();
        let d_concurrency =
            (current.concurrency_overlap_rate - base.concurrency_overlap_rate).abs();

        let feature_distance = (d_reuse + d_entropy + d_volatility + d_concurrency) / 4.0;

        if feature_distance > self.config.drift_threshold {
            if !self.drift_detected && self.transition_metrics.transition_start_tick > 0 {
                self.drift_detected = true;
                self.transition_metrics.detection_latency_ticks =
                    current_tick.saturating_sub(self.transition_metrics.transition_start_tick);
                self.transition_metrics.detection_latency_requests = current_request_idx
                    .saturating_sub(self.transition_metrics.transition_start_request);
            }
            // Update baseline to adapt to new normal
            self.baseline_features = Some(current.clone());
            true
        } else {
            false
        }
    }

    /// Record a post-transition classification observation.
    pub fn record_classification(
        &mut self,
        classified: WorkloadPattern,
        expected: WorkloadPattern,
        current_tick: u64,
    ) {
        if self.transition_metrics.transition_start_tick > 0
            && current_tick >= self.transition_metrics.transition_start_tick
        {
            self.total_post_transition_classifications += 1;
            if classified == expected {
                self.correct_post_transition_classifications += 1;
            }
            self.transition_metrics.classification_accuracy_pct =
                (self.correct_post_transition_classifications as f64
                    / self.total_post_transition_classifications as f64)
                    * 100.0;
        }
    }

    /// Evaluate an admission decision through hysteresis filters (confidence, cooldown, switching hurdle).
    pub fn filter_admission(
        &mut self,
        mechanism_name: &str,
        candidate_decision: OptimizationAdmissionDecision,
        expected_net_value: f64,
        confidence: f64,
        current_tick: u64,
        current_request_idx: usize,
    ) -> OptimizationAdmissionDecision {
        let state = match mechanism_name {
            "joyride" => &mut self.joyride_state,
            "single_flight" => &mut self.single_flight_state,
            "buffering" => &mut self.buffering_state,
            "cas" => &mut self.cas_state,
            _ => return candidate_decision,
        };

        let interval = state
            .last_evaluation_tick
            .map(|last| current_tick.saturating_sub(last))
            .unwrap_or(1);
        if self.transition_metrics.transition_start_tick > 0
            && current_tick >= self.transition_metrics.transition_start_tick
        {
            if state.current_decision == OptimizationAdmissionDecision::Enabled
                && expected_net_value <= 0.0
            {
                self.transition_metrics.unnecessary_optimization_ticks = self
                    .transition_metrics
                    .unnecessary_optimization_ticks
                    .saturating_add(interval);
            } else if state.current_decision == OptimizationAdmissionDecision::Disabled
                && expected_net_value > 0.0
            {
                self.transition_metrics.missed_optimization_ticks = self
                    .transition_metrics
                    .missed_optimization_ticks
                    .saturating_add(interval);
            }
        }
        state.last_evaluation_tick = Some(current_tick);

        if candidate_decision == state.current_decision {
            return state.current_decision;
        }

        // 1. Confidence hurdle: Ignore low-confidence candidate changes
        if confidence < self.config.confidence_threshold {
            return state.current_decision;
        }

        // 2. Cooldown period: Must remain in state for minimum ticks before switching again
        if let Some(last_switch_tick) = state.last_switch_tick {
            let elapsed_since_switch = current_tick.saturating_sub(last_switch_tick);
            if elapsed_since_switch < self.config.cooldown_ticks {
                return state.current_decision;
            }
        }

        // 3. Switching cost hurdle: To switch from Disabled to Enabled, expected net gain must beat hurdle
        if state.current_decision == OptimizationAdmissionDecision::Disabled
            && candidate_decision == OptimizationAdmissionDecision::Enabled
            && expected_net_value < self.config.switching_cost_hurdle
        {
            return OptimizationAdmissionDecision::Disabled;
        }

        // State transition approved!
        state.oscillation_count += 1;
        self.transition_metrics.policy_oscillations += 1;
        self.policy_state_transitions += 1;
        state.last_switch_tick = Some(current_tick);
        state.current_decision = candidate_decision;

        // Record first adaptation latency
        if !self.first_adaptation_occurred
            && self.transition_metrics.transition_start_tick > 0
            && current_tick >= self.transition_metrics.transition_start_tick
        {
            self.first_adaptation_occurred = true;
            self.transition_metrics.adaptation_latency_ticks =
                current_tick.saturating_sub(self.transition_metrics.transition_start_tick);
            self.transition_metrics.adaptation_latency_requests = current_request_idx
                .saturating_sub(self.transition_metrics.transition_start_request);
            self.transition_metrics.recovery_ticks =
                self.transition_metrics.adaptation_latency_ticks + self.config.cooldown_ticks;
        }

        state.current_decision
    }

    /// Record unnecessary optimization ticks (optimization enabled when net ROI was negative).
    pub fn record_unnecessary_optimization(&mut self, ticks: u64) {
        self.transition_metrics.unnecessary_optimization_ticks += ticks;
    }

    /// Record missed optimization ticks (direct execution when optimization would have yielded positive net ROI).
    pub fn record_missed_optimization(&mut self, ticks: u64) {
        self.transition_metrics.missed_optimization_ticks += ticks;
    }
}
