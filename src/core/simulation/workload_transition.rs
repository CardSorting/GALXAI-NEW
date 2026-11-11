// [LAYER: CORE]
//! Deterministic Workload Transition Generator.
//!
//! Generates synthetic request sequences that transition deterministically between
//! different workload distributions (e.g. Repetitive -> Uniform, Zipfian -> High Churn,
//! Bursty -> Steady, Cold -> Hot Keys) with exact transition tick and index tracking.

use crate::core::simulation::workload::WorkloadGenerator;
use crate::domain::predictive::{TransitionKind, TransitionScenario};
use crate::domain::simulation::{SyntheticRequest, WorkloadPattern};
use crate::plumbing::prng::DeterministicPrng;

pub struct TransitionWorkloadGenerator;

impl TransitionWorkloadGenerator {
    /// Generate a deterministic request sequence according to a transition scenario.
    pub fn generate(scenario: &TransitionScenario) -> (Vec<SyntheticRequest>, u64, usize) {
        match scenario.kind {
            TransitionKind::MultiTenantDrift => Self::generate_multi_tenant_drift(scenario),
            TransitionKind::TenantDominanceShift => Self::generate_tenant_dominance_shift(scenario),
            TransitionKind::ColdToHotKeys => Self::generate_low_concurrency_to_hot_keys(scenario),
            TransitionKind::AdversarialOscillation => {
                Self::generate_adversarial_oscillation(scenario)
            }
            _ => Self::generate_standard_transition(scenario),
        }
    }

    /// Standard two-phase transition: Phase 1 -> Phase 2 with transition boundary.
    fn generate_standard_transition(
        scenario: &TransitionScenario,
    ) -> (Vec<SyntheticRequest>, u64, usize) {
        let phase1_tenant_count = if scenario.kind == TransitionKind::SingleTenantToMultiTenant {
            1
        } else if matches!(scenario.phase1_workload, WorkloadPattern::MultiTenant)
            || matches!(scenario.phase2_workload, WorkloadPattern::MultiTenant)
        {
            4
        } else {
            1
        };
        let phase2_tenant_count = if scenario.kind == TransitionKind::SingleTenantToMultiTenant {
            4
        } else {
            phase1_tenant_count
        };

        let mut phase1 = WorkloadGenerator::generate(
            scenario.phase1_workload,
            scenario.phase1_requests,
            scenario.seed,
            phase1_tenant_count,
        );
        phase1.sort_by_key(|r| r.arrival_tick);

        let transition_start_request = phase1.len();
        let last_tick = phase1.last().map(|r| r.arrival_tick).unwrap_or(0);
        let transition_start_tick = last_tick + 5;

        let mut phase2 = WorkloadGenerator::generate(
            scenario.phase2_workload,
            scenario.phase2_requests,
            scenario.seed.wrapping_add(1000),
            phase2_tenant_count,
        );
        phase2.sort_by_key(|r| r.arrival_tick);

        // Blend phase 1 into phase 2 across a deterministic window when requested.
        let blend_count = scenario.transition_window_requests.min(phase2.len());
        if blend_count > 0 {
            let mut phase1_blend = WorkloadGenerator::generate(
                scenario.phase1_workload,
                blend_count,
                scenario.seed.wrapping_add(2001),
                phase1_tenant_count,
            );
            phase1_blend.sort_by_key(|r| r.arrival_tick);
            let mut rng = DeterministicPrng::new(scenario.seed.wrapping_add(2002));
            for idx in 0..blend_count {
                let draw = rng.gen_range_usize(0, blend_count - 1);
                if draw > idx {
                    let mut blended = phase1_blend[idx].clone();
                    blended.request_id = format!("req_blend_{:05}", idx + 1);
                    phase2[idx] = blended;
                }
            }
        }

        // Shift arrival ticks of phase 2 to continue deterministically after phase 1
        for (idx, req) in phase2.iter_mut().enumerate() {
            req.arrival_tick += transition_start_tick;
            req.request_id = format!("req_p2_{:05}", idx + 1);
        }

        let mut combined = Vec::with_capacity(phase1.len() + phase2.len());
        combined.extend(phase1);
        combined.extend(phase2);

        (combined, transition_start_tick, transition_start_request)
    }

    fn generate_low_concurrency_to_hot_keys(
        scenario: &TransitionScenario,
    ) -> (Vec<SyntheticRequest>, u64, usize) {
        let mut phase1 = WorkloadGenerator::generate(
            WorkloadPattern::UniformRandom,
            scenario.phase1_requests,
            scenario.seed,
            1,
        );
        for (index, request) in phase1.iter_mut().enumerate() {
            request.request_id = format!("req_low_concurrency_{index:05}");
            request.execution_identity = format!("low_concurrency_key_{index:05}");
            request.prompt = format!("Low concurrency request {index:05}");
            request.arrival_tick = index as u64 * 70;
        }

        let transition_index = phase1.len();
        let transition_tick = phase1
            .last()
            .map(|request| request.arrival_tick + 5)
            .unwrap_or(5);
        let mut phase2 = WorkloadGenerator::generate(
            WorkloadPattern::ConcurrentHotKeys,
            scenario.phase2_requests,
            scenario.seed.wrapping_add(1000),
            1,
        );
        for (index, request) in phase2.iter_mut().enumerate() {
            request.request_id = format!("req_concurrent_hot_{index:05}");
            request.arrival_tick += transition_tick;
        }

        phase1.extend(phase2);
        (phase1, transition_tick, transition_index)
    }

    fn generate_tenant_dominance_shift(
        scenario: &TransitionScenario,
    ) -> (Vec<SyntheticRequest>, u64, usize) {
        let total = scenario.phase1_requests + scenario.phase2_requests;
        let switch_at = scenario.phase1_requests;
        let mut rng = DeterministicPrng::new(scenario.seed);
        let mut tick = 0u64;
        let mut requests = Vec::with_capacity(total);
        for index in 0..total {
            tick = tick.saturating_add(rng.gen_range_u64(1, 4));
            let phase_one = index < switch_at;
            let tenant_one_share = if phase_one { 80 } else { 20 };
            let tenant_one = rng.gen_range_usize(0, 99) < tenant_one_share;
            let tenant_id = if tenant_one { "tenant_01" } else { "tenant_02" };
            let identity = if tenant_one {
                format!("tenant_01:repeat_{:02}", rng.gen_range_usize(0, 3))
            } else {
                format!("tenant_02:churn_{index:05}")
            };
            requests.push(SyntheticRequest {
                request_id: format!("req_tenant_shift_{index:05}"),
                tenant_id: tenant_id.to_string(),
                execution_identity: identity.clone(),
                arrival_tick: tick,
                payload_bytes: if tenant_one { 1024 } else { 2048 },
                prompt: format!("Tenant composition task {identity}"),
                expected_tokens: 120,
                idempotency_key: Some(format!("idem_tenant_shift_{index:05}")),
                workspace_id: "ws_tenant_shift".to_string(),
                generation: 1,
                dependency_fingerprint: Some("tenant_shift_v1".to_string()),
                git_head: Some("main".to_string()),
                runtime_version: Some("rust".to_string()),
                tool_version: Some("v1".to_string()),
                is_side_effecting: false,
                relevant_file_hashes: None,
            });
        }
        let transition_tick = requests
            .get(switch_at)
            .map(|request| request.arrival_tick)
            .unwrap_or(0);
        (requests, transition_tick, switch_at)
    }

    /// Multi-tenant drift scenario: Tenant 1 switches from Repetitive to Uniform,
    /// while Tenant 2 remains Repetitive throughout the experiment.
    fn generate_multi_tenant_drift(
        scenario: &TransitionScenario,
    ) -> (Vec<SyntheticRequest>, u64, usize) {
        let mut rng = DeterministicPrng::new(scenario.seed);
        let total = scenario.phase1_requests + scenario.phase2_requests;
        let switch_point = scenario.phase1_requests;
        let mut requests = Vec::with_capacity(total);
        let mut tick = 0u64;

        let repetitive_keys: Vec<String> = (0..5).map(|k| format!("rep_key_{:02}", k)).collect();

        for i in 0..total {
            tick += rng.gen_range_u64(1, 5);
            let is_tenant_1 = (i % 2) == 0;
            let tenant_id = if is_tenant_1 {
                "tenant_01".to_string()
            } else {
                "tenant_02".to_string()
            };

            let key = if !is_tenant_1 {
                // Tenant 2 remains repetitive throughout
                let idx = rng.gen_range_usize(0, repetitive_keys.len() - 1);
                format!("{}:{}", tenant_id, repetitive_keys[idx])
            } else if i < switch_point {
                // Tenant 1 starts repetitive
                let idx = rng.gen_range_usize(0, repetitive_keys.len() - 1);
                format!("{}:{}", tenant_id, repetitive_keys[idx])
            } else {
                // Tenant 1 drifts into uniform random unique keys
                let unique_id = rng.gen_range_u64(10000, 99999);
                format!("{}:drift_key_{:05}", tenant_id, unique_id)
            };

            requests.push(SyntheticRequest {
                request_id: format!("req_drift_{:05}", i + 1),
                tenant_id,
                execution_identity: key.clone(),
                arrival_tick: tick,
                payload_bytes: 1024,
                prompt: format!("Prompt for {}", key),
                expected_tokens: 150,
                idempotency_key: Some(format!("idem_drift_{:05}", i + 1)),
                workspace_id: "ws_drift".to_string(),
                generation: 1,
                dependency_fingerprint: Some("fingerprint_drift".to_string()),
                git_head: Some("main".to_string()),
                runtime_version: Some("node-v20".to_string()),
                tool_version: Some("v1".to_string()),
                is_side_effecting: false,
                relevant_file_hashes: None,
            });
        }

        let transition_start_tick = requests
            .get(switch_point)
            .map(|r| r.arrival_tick)
            .unwrap_or(0);
        (requests, transition_start_tick, switch_point)
    }

    /// Adversarial oscillation: Periodically alternates between High Churn and Repetitive.
    fn generate_adversarial_oscillation(
        scenario: &TransitionScenario,
    ) -> (Vec<SyntheticRequest>, u64, usize) {
        let mut rng = DeterministicPrng::new(scenario.seed);
        let total = scenario.phase1_requests + scenario.phase2_requests;
        let chunk_size = 20usize;
        let mut requests = Vec::with_capacity(total);
        let mut tick = 0u64;

        let repetitive_keys: Vec<String> = (0..4).map(|k| format!("osc_key_{:02}", k)).collect();

        for i in 0..total {
            tick += rng.gen_range_u64(1, 4);
            let is_repetitive_chunk = ((i / chunk_size) % 2) == 0;

            let key = if is_repetitive_chunk {
                let idx = rng.gen_range_usize(0, repetitive_keys.len() - 1);
                format!("tenant_01:{}", repetitive_keys[idx])
            } else {
                let unique_id = rng.gen_range_u64(50000, 999999);
                format!("tenant_01:osc_churn_{:06}", unique_id)
            };

            requests.push(SyntheticRequest {
                request_id: format!("req_osc_{:05}", i + 1),
                tenant_id: "tenant_01".to_string(),
                execution_identity: key.clone(),
                arrival_tick: tick,
                payload_bytes: 1024,
                prompt: format!("Oscillation prompt {}", key),
                expected_tokens: 120,
                idempotency_key: Some(format!("idem_osc_{:05}", i + 1)),
                workspace_id: "ws_osc".to_string(),
                generation: 1,
                dependency_fingerprint: Some("fp_osc".to_string()),
                git_head: Some("main".to_string()),
                runtime_version: Some("v1".to_string()),
                tool_version: Some("v1".to_string()),
                is_side_effecting: false,
                relevant_file_hashes: None,
            });
        }

        let transition_start_tick = requests
            .get(chunk_size)
            .map(|r| r.arrival_tick)
            .unwrap_or(0);
        (requests, transition_start_tick, chunk_size)
    }
}
