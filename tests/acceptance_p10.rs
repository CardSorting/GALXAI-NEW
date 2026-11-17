// [LAYER: UI]
#![allow(unused_imports)]
use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{Duration, Utc};
use http_body_util::BodyExt;
use std::collections::{BTreeSet, HashMap};
use tower::ServiceExt;

#[path = "common/acceptance_harness.rs"]
mod acceptance_harness;
use acceptance_harness::{make_evidence, setup_tenant_a};

use galxai::api::build_router;
use galxai::build_default_fabric;
use galxai::domain::{
    Capability, ChatMessage, FabricError, ModelEvidence, NormalizedResult, ProviderKind, RunStatus,
    RunSubmissionRequest, SelectionPolicy, ShardAvailability, UsageRecord, WorkloadPool,
};
use galxai::execution::HeavensFabric;
use galxai::providers::SimulatedFault;

// 58. Workload Generator Distributions A through J
#[test]
fn test_58_workload_generator_distributions_a_through_j() {
    use galxai::{WorkloadGenerator, WorkloadPattern};
    use std::collections::HashSet;

    let seed = 42;
    let count = 50;

    // Workload A: Uniform Random (high uniqueness)
    let reqs_a = WorkloadGenerator::generate(WorkloadPattern::UniformRandom, count, seed, 1);
    let unique_keys_a: HashSet<_> = reqs_a.iter().map(|r| &r.execution_identity).collect();
    assert!(
        unique_keys_a.len() > count * 8 / 10,
        "Uniform workload must produce high key entropy"
    );

    // Workload B: Highly Repetitive (tiny population)
    let reqs_b = WorkloadGenerator::generate(WorkloadPattern::HighlyRepetitive, count, seed, 1);
    let unique_keys_b: HashSet<_> = reqs_b.iter().map(|r| &r.execution_identity).collect();
    assert!(
        unique_keys_b.len() <= 3,
        "Highly repetitive workload must be concentrated in <= 3 keys"
    );

    // Workload C: Zipfian Distribution (power law)
    let reqs_c = WorkloadGenerator::generate(WorkloadPattern::Zipfian, 200, seed, 1);
    let mut key_counts = std::collections::HashMap::new();
    for r in &reqs_c {
        *key_counts.entry(&r.execution_identity).or_insert(0) += 1;
    }
    let top_key_count = key_counts.values().max().copied().unwrap_or(0);
    assert!(
        top_key_count > 30,
        "Zipfian workload must demonstrate heavy head skew"
    );

    // Workload D: Bursty Traffic (clustering)
    let reqs_d = WorkloadGenerator::generate(WorkloadPattern::Bursty, count, seed, 1);
    let tight_arrivals = reqs_d
        .windows(2)
        .filter(|w| w[1].arrival_tick.saturating_sub(w[0].arrival_tick) <= 1)
        .count();
    assert!(
        tight_arrivals > 15,
        "Bursty workload must have tight clusters of arrivals"
    );

    // Workload E: Concurrent Hot Keys (exact same arrival tick)
    let reqs_e = WorkloadGenerator::generate(WorkloadPattern::ConcurrentHotKeys, count, seed, 1);
    let simultaneous = reqs_e
        .windows(2)
        .filter(|w| w[0].arrival_tick == w[1].arrival_tick)
        .count();
    assert!(
        simultaneous > 20,
        "Concurrent hot keys must share exact arrival ticks"
    );

    // Workload F: Multi-Tenant Isolation (multiple tenants, shared keys)
    let reqs_f = WorkloadGenerator::generate(WorkloadPattern::MultiTenant, count, seed, 5);
    let tenants: HashSet<_> = reqs_f.iter().map(|r| &r.tenant_id).collect();
    assert_eq!(
        tenants.len(),
        5,
        "Multi-tenant workload must span configured tenant population"
    );

    // Workload G: Large Payload Distribution
    let reqs_g = WorkloadGenerator::generate(WorkloadPattern::LargePayload, count, seed, 1);
    let max_payload = reqs_g.iter().map(|r| r.payload_bytes).max().unwrap_or(0);
    assert!(
        max_payload >= 1024 * 1024,
        "Large payload workload must include megabyte-scale objects"
    );

    // Workload H: High Churn
    let reqs_h = WorkloadGenerator::generate(WorkloadPattern::HighChurn, count, seed, 1);
    let unique_h: HashSet<_> = reqs_h.iter().map(|r| &r.execution_identity).collect();
    assert_eq!(
        unique_h.len(),
        count,
        "High churn workload must produce unique keys for every request"
    );

    // Workload I: Mixed Workload
    let reqs_i = WorkloadGenerator::generate(WorkloadPattern::Mixed, count, seed, 2);
    assert_eq!(reqs_i.len(), count);

    // Workload J: Adversarial Distribution
    let reqs_j = WorkloadGenerator::generate(WorkloadPattern::Adversarial, count, seed, 2);
    let has_side_effects = reqs_j.iter().any(|r| r.is_side_effecting);
    assert!(
        has_side_effects,
        "Adversarial workload must inject side-effecting operations"
    );

    // Extreme seed boundary test: seed = 0 and seed = u64::MAX
    let reqs_zero_seed = WorkloadGenerator::generate(WorkloadPattern::Zipfian, 100, 0, 1);
    assert_eq!(reqs_zero_seed.len(), 100);
    let reqs_max_seed = WorkloadGenerator::generate(WorkloadPattern::Zipfian, 100, u64::MAX, 1);
    assert_eq!(reqs_max_seed.len(), 100);
    assert_ne!(
        reqs_zero_seed[0].execution_identity,
        reqs_max_seed[0].execution_identity
    );
}

// 59. Synthetic Infrastructure Cost Model & Accounting Invariants
#[test]
fn test_59_synthetic_cost_model_accounting_invariants() {
    use galxai::{
        CostModelEvaluator, CostProfileKind, OperationAccounting, ResourceAccounting,
        SyntheticCostModel,
    };

    let model = SyntheticCostModel::balanced();
    assert_eq!(model.profile_kind, CostProfileKind::Balanced);

    let provider_model = SyntheticCostModel::provider_expensive();
    assert!(provider_model.provider_invocation_cost > model.provider_invocation_cost);

    let storage_model = SyntheticCostModel::storage_expensive();
    assert!(storage_model.database_write_cost > model.database_write_cost);

    let ops = OperationAccounting {
        provider_invocations: 10,
        gross_operations_avoided: 50,
        operations_moved: 30,
        single_flight_duplicate_leaders_avoided: 20,
        operations_deferred: 5, // Deferred writes in buffer
        ..Default::default()
    };

    let resources = ResourceAccounting {
        memory_time_byte_ticks: 1024 * 1024 * 100,
        ..Default::default()
    };

    // Calculate total cost and avoided cost
    let total_cost = CostModelEvaluator::calculate_total_cost(&model, &ops, &resources);
    assert!(total_cost > 0.0);

    let avoided_cost = CostModelEvaluator::calculate_gross_avoided_cost(&model, &ops);
    assert!(avoided_cost > total_cost);

    // Assert accounting invariants: valid accounting must pass
    assert!(CostModelEvaluator::assert_accounting_invariants(&ops).is_ok());

    // Invariant violation: if avoided < (coalesced + reused), must reject
    let mut bad_ops = ops.clone();
    bad_ops.gross_operations_avoided = 10; // less than 30 + 20
    assert!(CostModelEvaluator::assert_accounting_invariants(&bad_ops).is_err());

    // Invariant violation: if deferred operations are artificially counted as gross avoided, must reject
    let mut bad_deferred = ops.clone();
    bad_deferred.gross_operations_avoided += bad_deferred.operations_deferred;
    assert!(CostModelEvaluator::assert_accounting_invariants(&bad_deferred).is_err());
}

// 60. Direct vs GALX Comparative Strategy Matrix Across Baselines
#[test]
fn test_60_direct_vs_galx_comparative_strategy_matrix() {
    use galxai::{ExecutionStrategy, SimulationEngine, SyntheticCostModel, WorkloadPattern};

    let cost_model = SyntheticCostModel::balanced();

    // 1. Evaluate Highly Repetitive Workload (Expect massive JoyRide and Full GALX wins)
    let comp_rep = SimulationEngine::run_comparative_experiment(
        WorkloadPattern::HighlyRepetitive,
        42,
        40,
        &cost_model,
    );
    assert_eq!(
        comp_rep.reports.len(),
        6,
        "All 6 strategies must be evaluated"
    );
    assert!(
        matches!(
            comp_rep.lowest_cost_strategy,
            ExecutionStrategy::JoyRideOnly
                | ExecutionStrategy::FullGalx
                | ExecutionStrategy::AdaptiveGalx
        ),
        "JoyRide-based strategies must dominate on repetitive workloads"
    );
    let full_report = comp_rep
        .reports
        .iter()
        .find(|r| r.strategy == ExecutionStrategy::FullGalx)
        .unwrap();
    assert!(
        full_report.economics.savings_ratio_pct > 80.0,
        "Expected >80% savings on repetitive workload"
    );

    // 2. Evaluate Uniform Random Workload (Expect Direct Execution to win or match due to 0% reuse)
    let comp_uniform = SimulationEngine::run_comparative_experiment(
        WorkloadPattern::UniformRandom,
        42,
        30,
        &cost_model,
    );
    assert_eq!(
        comp_uniform.lowest_cost_strategy,
        ExecutionStrategy::DirectExecution,
        "Direct execution must win when locality is zero (no overhead penalty)"
    );
}

// 61. JoyRide Reuse Simulation Under Context Drift, Budget, and LRU Eviction
#[test]
fn test_61_joyride_reuse_under_context_drift_budget_and_lru() {
    use galxai::{JoyRideSimulator, SyntheticRequest};
    use std::collections::BTreeMap;

    let mut sim = JoyRideSimulator::new(10 * 1024, 100); // 10KB limit, 100 ticks TTL

    let mut base_req = SyntheticRequest {
        request_id: "req_01".to_string(),
        tenant_id: "tenant_alpha".to_string(),
        execution_identity: "task_compile".to_string(),
        arrival_tick: 10,
        payload_bytes: 1024,
        prompt: "Compile project".to_string(),
        expected_tokens: 100,
        idempotency_key: None,
        workspace_id: "ws_1".to_string(),
        generation: 1,
        dependency_fingerprint: Some("dep_v1".to_string()),
        git_head: Some("git_rev_a".to_string()),
        runtime_version: Some("node_v20".to_string()),
        tool_version: Some("tool_v1".to_string()),
        is_side_effecting: false,
        relevant_file_hashes: None,
    };

    // Initial miss
    assert!(sim.lookup(&base_req, 10).is_none());

    // Admit entry
    sim.admit(&base_req, "Compiled binary artifact".to_string(), 10);
    assert_eq!(sim.admissions, 1);

    // Exact match -> Hit!
    assert!(sim.lookup(&base_req, 15).is_some());
    assert_eq!(sim.valid_reuses, 1);

    // Drift 1: Git head change -> Rejection!
    let mut req_drift_git = base_req.clone();
    req_drift_git.git_head = Some("git_rev_b".to_string());
    assert!(sim.lookup(&req_drift_git, 20).is_none());
    assert_eq!(sim.rejected_reuses, 1);

    // Drift 2: Relevant file hash mutation -> Rejection!
    let mut hashes_a = BTreeMap::new();
    hashes_a.insert("main.rs".to_string(), "hash_abc".to_string());
    base_req.relevant_file_hashes = Some(hashes_a.clone());
    sim.admit(&base_req, "Compiled with hash".to_string(), 25);

    let mut req_mutated_hash = base_req.clone();
    let mut hashes_b = BTreeMap::new();
    hashes_b.insert("main.rs".to_string(), "hash_MUTATED".to_string());
    req_mutated_hash.relevant_file_hashes = Some(hashes_b);
    assert!(sim.lookup(&req_mutated_hash, 30).is_none());

    // Side-effecting request must never reuse
    let mut req_side_effect = base_req.clone();
    req_side_effect.is_side_effecting = true;
    assert!(sim.lookup(&req_side_effect, 35).is_none());

    // TTL Expiration at tick 150
    assert!(sim.lookup(&base_req, 150).is_none());
    assert!(sim.invalidations > 0);
}

// 62. Single-Flight Coordination Leader Drop, Failover, and Bypass
#[test]
fn test_62_single_flight_coordination_leader_drop_and_bypass() {
    use galxai::{SingleFlightEntryResult, SingleFlightSimulator};

    let mut sf = SingleFlightSimulator::new(50); // 50 ticks timeout

    // Request 1 arrives -> Elected Leader
    let res1 = sf.enter_or_wait("tenant_1", "hot_calc", "req_1", 10, false);
    let leader_id = match res1 {
        SingleFlightEntryResult::ElectedLeader { leader_run_id } => leader_run_id,
        _ => panic!("Expected ElectedLeader"),
    };

    // Requests 2 & 3 arrive concurrently -> Joined Waiters
    let res2 = sf.enter_or_wait("tenant_1", "hot_calc", "req_2", 10, false);
    let res3 = sf.enter_or_wait("tenant_1", "hot_calc", "req_3", 10, false);
    assert!(matches!(res2, SingleFlightEntryResult::JoinedWait { .. }));
    assert!(matches!(res3, SingleFlightEntryResult::JoinedWait { .. }));

    // Leader completes -> Both waiters awakened with success
    let awakened = sf.complete_leader("tenant_1", "hot_calc", &leader_id, 25);
    assert_eq!(awakened.len(), 2);
    assert_eq!(sf.duplicate_executions_avoided, 2);

    // Test Failover: Leader drops/panics
    let res4 = sf.enter_or_wait("tenant_1", "failing_task", "req_4", 30, false);
    let leader4 = match res4 {
        SingleFlightEntryResult::ElectedLeader { leader_run_id } => leader_run_id,
        _ => panic!("Expected ElectedLeader"),
    };
    let _ = sf.enter_or_wait("tenant_1", "failing_task", "req_5", 30, false);

    let failover_waiters = sf.failover_leader("tenant_1", "failing_task", &leader4);
    assert_eq!(failover_waiters.len(), 1);
    assert_eq!(sf.failovers_triggered, 1);
    assert!(
        sf.bypasses > 0,
        "Waiters must be awakened via bypass failover"
    );
}

// 63. BroccoliDB Storage Buffering, Write Coalescing, and Durability Exposure
#[test]
fn test_63_broccolidb_buffering_write_coalescing_and_durability_exposure() {
    use galxai::buffering_sim::{BroccoliBufferingSimulator, BufferingMode};

    let mut buf = BroccoliBufferingSimulator::new(
        BufferingMode::Adaptive {
            batch_threshold: 5,
            interval_ticks: 50,
        },
        1024 * 1024,
    );

    // Write 1 to key_A
    buf.write("t1", "key_A", "val_1".to_string(), 10);
    assert_eq!(buf.current_deferred_operations, 1);
    assert_eq!(buf.persisted_writes, 0);

    // Write 2 to key_A (Coalesced! Should not increase deferred writes)
    buf.write("t1", "key_A", "val_2_updated".to_string(), 15);
    assert_eq!(buf.writes_coalesced, 1);
    assert_eq!(buf.current_deferred_operations, 1);

    // Read through: should read unpersisted buffer without database read
    let read_val = buf.read("t1", "key_A");
    assert_eq!(read_val, "val_2_updated");
    assert_eq!(buf.duplicate_reads_eliminated, 1);
    assert_eq!(buf.database_reads, 0);

    // Flush threshold reached: writes to 4 more distinct keys trigger flush
    for i in 1..=4 {
        buf.write("t1", &format!("key_{i}"), format!("val_{i}"), 20);
    }

    assert_eq!(buf.flushes_performed, 1);
    assert_eq!(
        buf.persisted_writes, 1,
        "Batched flush should perform 1 database write"
    );
    assert_eq!(buf.current_deferred_operations, 0);
    assert!(buf.max_durability_exposure_ticks >= 10);
}

// 64. CAS Deduplication and Strict Tenant Isolation
#[test]
fn test_64_cas_deduplication_and_strict_tenant_isolation() {
    use galxai::CasSimulator;

    let mut cas = CasSimulator::new();
    let payload = b"Deterministic payload content for cryptographic CAS deduplication";

    // Tenant A stores payload -> Uploads blob
    let hash_a = cas.store_cas("tenant_A", payload, 10);
    assert_eq!(cas.storage_writes, 1);
    assert_eq!(cas.bytes_avoided, 0);

    // Tenant A stores identical payload again -> Deduplicated!
    let hash_a2 = cas.store_cas("tenant_A", payload, 15);
    assert_eq!(hash_a, hash_a2);
    assert_eq!(cas.duplicate_blobs_detected, 1);
    assert_eq!(cas.storage_operations_avoided, 1);
    assert!(cas.bytes_avoided > 0);

    // Tenant B stores identical payload -> STRICT TENANT ISOLATION!
    // Must NOT deduplicate across tenant boundaries!
    let hash_b = cas.store_cas("tenant_B", payload, 20);
    assert_eq!(hash_a, hash_b);
    assert_eq!(
        cas.storage_writes, 2,
        "Tenant B must perform its own upload"
    );
    assert_eq!(
        cas.duplicate_blobs_detected, 1,
        "Cross-tenant deduplication is strictly prohibited"
    );

    // Test garbage collection
    cas.release_reference("tenant_A", &hash_a);
    cas.release_reference("tenant_A", &hash_a); // now 0 references
    let collected = cas.garbage_collect("tenant_A");
    assert_eq!(collected, 1);
}

// 65. Virtual Resource Manager Multi-Dimensional Capacity
#[test]
fn test_65_virtual_resource_manager_multidimensional_pressure() {
    use galxai::{ResourceLimits, VirtualResourceManager};

    let limits = ResourceLimits {
        max_memory_bytes: 1024,
        max_storage_bytes: 4096,
        max_concurrent_executions: 2,
        max_queue_depth: 3,
        bandwidth_limit_kb_per_tick: 10,
        max_cpu_units_per_tick: 5000,
    };

    let mut rm = VirtualResourceManager::new(limits);

    // Queue capacity test
    assert!(rm.enqueue());
    assert!(rm.enqueue());
    assert!(rm.enqueue());
    assert!(!rm.enqueue(), "Queue limit of 3 exceeded");

    // Concurrency limit test
    assert!(rm.acquire_slot());
    assert!(rm.acquire_slot());
    assert!(!rm.acquire_slot(), "Execution slots limited to 2");

    // Memory budget test
    assert!(rm.allocate_memory(800));
    assert!(
        !rm.allocate_memory(500),
        "Memory allocation must fail when budget exceeded"
    );

    // Time advance and memory-time integration
    rm.advance_time(10);
    let snap = rm.snapshot();
    assert_eq!(snap.peak_memory_bytes, 800);
    assert_eq!(snap.memory_time_byte_ticks, 8000);
    assert_eq!(snap.queue_saturation_events, 1);
}

// 66. Failure Injection and Adversarial Correctness
#[test]
fn test_66_failure_injection_and_adversarial_correctness() {
    use galxai::{
        ExecutionStrategy, FaultInjectionConfig, ResourceLimits, SimulationEngine,
        SyntheticCostModel, WorkloadPattern,
    };

    let fault_config = FaultInjectionConfig {
        enabled: true,
        provider_timeout_rate: 0.25, // 25% timeouts
        storage_write_failure_rate: 0.0,
        leader_panic_rate: 0.0,
        leader_disappearance_rate: 0.0,
        stale_cache_rate: 0.0,
        late_completion_rate: 0.0,
        memory_exhaustion_rate: 0.0,
    };

    let report = SimulationEngine::run_experiment(
        "fault_test",
        ExecutionStrategy::FullGalx,
        WorkloadPattern::Mixed,
        42,
        50,
        &SyntheticCostModel::balanced(),
        ResourceLimits::default(),
        fault_config,
        None,
    );

    assert!(
        report.executions.failed_requests > 0,
        "Fault injector must induce accounted failures"
    );
    assert_eq!(
        report.executions.succeeded_requests + report.executions.failed_requests,
        report.executions.total_requests,
        "Every request must terminate authoritatively"
    );
}

// 67. Adaptive Optimization Decision Heuristics
#[test]
fn test_67_adaptive_optimization_decision_engine() {
    use galxai::{AdaptiveDecisionEngine, SyntheticCostModel, SyntheticRequest};

    let cost_model = SyntheticCostModel::balanced();

    let mut req = SyntheticRequest {
        request_id: "req_ad".to_string(),
        tenant_id: "t1".to_string(),
        execution_identity: "key_ad".to_string(),
        arrival_tick: 1,
        payload_bytes: 1024,
        prompt: "task".to_string(),
        expected_tokens: 50,
        idempotency_key: None,
        workspace_id: "ws".to_string(),
        generation: 1,
        dependency_fingerprint: None,
        git_head: None,
        runtime_version: None,
        tool_version: None,
        is_side_effecting: false,
        relevant_file_hashes: None,
    };

    // Low memory pressure -> Admit
    let dec1 = AdaptiveDecisionEngine::decide_cache_admission(&req, 0.2, &cost_model);
    assert!(dec1.allow);

    // Side-effecting request -> Reject
    req.is_side_effecting = true;
    let dec2 = AdaptiveDecisionEngine::decide_cache_admission(&req, 0.2, &cost_model);
    assert!(!dec2.allow);

    // Tiny payload CAS decision
    let cas_dec = AdaptiveDecisionEngine::decide_cas_usage(32, &cost_model);
    assert!(cas_dec.allow); // under balanced model hashing is cheap

    // Extreme memory pressure -> Deny write buffering
    let buf_dec = AdaptiveDecisionEngine::decide_buffering(0.95, &cost_model);
    assert!(
        !buf_dec.allow,
        "Extreme memory pressure must force immediate persistence"
    );
}

// 68. Parameter Sensitivity Sweeps & Break-Even Discovery
#[test]
fn test_68_parameter_sensitivity_sweeps_and_break_even_detection() {
    use galxai::{ExecutionStrategy, SensitivityEngine, WorkloadPattern};

    // 1. Mixed Workload: Provider Cost Multiplier Sweep
    let multipliers = [0.1, 0.5, 1.0, 2.0, 5.0];
    let sweep = SensitivityEngine::sweep_provider_cost(
        WorkloadPattern::Mixed,
        ExecutionStrategy::FullGalx,
        42,
        40,
        &multipliers,
    );

    assert_eq!(sweep.points.len(), 5);
    assert!(
        sweep.break_even_threshold.is_some(),
        "Break-even threshold must be detected on mixed workload"
    );
    let point_high = sweep.points.last().unwrap();
    assert!(point_high.net_savings > 0.0);

    // 2. Cache Capacity Sweep: Investigate diminishing returns
    let capacities = [2, 8, 32, 128];
    let cap_sweep = SensitivityEngine::sweep_cache_capacity(
        WorkloadPattern::Zipfian,
        ExecutionStrategy::FullGalx,
        42,
        40,
        &capacities,
    );
    assert_eq!(cap_sweep.points.len(), 4);
    assert!(cap_sweep.points[0].total_cost > 0.0);
}

// 69. Synthetic Laboratory Full Adversarial Faults, Reconciliation & Disappearance
#[test]
fn test_69_synthetic_laboratory_full_adversarial_reconciliation_and_disappearance() {
    use galxai::{
        ExecutionStrategy, FaultInjectionConfig, ResourceLimits, SimulationEngine,
        SingleFlightSimulator, SyntheticCostModel, WorkloadPattern,
    };

    // 1. Single-Flight Simulator explicit timeout eviction
    let mut sf = SingleFlightSimulator::new(30); // 30 ticks timeout
    let _ = sf.enter_or_wait("tenant_1", "task_key", "req_lead", 10, false);
    let _ = sf.enter_or_wait("tenant_1", "task_key", "req_waiter1", 12, false);
    let _ = sf.enter_or_wait("tenant_1", "task_key", "req_waiter2", 15, false);

    // At tick 20 (not timed out yet)
    let evicted_early = sf.check_timeouts(20);
    assert!(evicted_early.is_empty());

    // At tick 45 (> 30 ticks since tick 10): leader timed out!
    let evicted = sf.check_timeouts(45);
    assert_eq!(evicted.len(), 1);
    assert_eq!(
        evicted[0].1.len(),
        2,
        "Both waiters must be returned on timeout eviction"
    );
    assert_eq!(sf.failovers_triggered, 1);
    assert_eq!(sf.bypasses, 2);

    // 2. Full simulation with leader disappearance, timeouts, and reconciliation
    let fault_config = FaultInjectionConfig {
        enabled: true,
        provider_timeout_rate: 0.20,
        storage_write_failure_rate: 0.10,
        leader_panic_rate: 0.10,
        leader_disappearance_rate: 0.10,
        stale_cache_rate: 0.10,
        late_completion_rate: 0.10,
        memory_exhaustion_rate: 0.10,
    };

    let report = SimulationEngine::run_experiment(
        "adversarial_laboratory",
        ExecutionStrategy::FullGalx,
        WorkloadPattern::Mixed,
        42,
        60,
        &SyntheticCostModel::balanced(),
        ResourceLimits::default(),
        fault_config,
        None,
    );

    // Authoritative settlement check
    assert_eq!(
        report.executions.succeeded_requests + report.executions.failed_requests,
        report.executions.total_requests,
        "Every request must terminate authoritatively despite severe adversarial faults"
    );

    // Reconciliations or accounted outcomes must have occurred
    assert!(
        report.executions.reconciliations > 0
            || report.executions.recovered_requests > 0
            || report.executions.failed_requests > 0,
        "Adversarial faults must trigger fault injection and reconciliation pathways"
    );

    // Synthetic CPU units must be accounted for
    assert!(report.resources.synthetic_cpu_units > 0);
}

// 70. Multi-Dimensional Sensitivity Sweeps: Concurrency, Storage Cost & Failure Rate
#[test]
fn test_70_multidimensional_sensitivity_sweeps_concurrency_zipf_storage() {
    use galxai::{ExecutionStrategy, SensitivityEngine, WorkloadPattern};

    let seed = 42;
    let count = 40;

    // 1. Concurrency slots sweep
    let slots = [1, 2, 4, 8, 16];
    let concurrency_sweep = SensitivityEngine::sweep_concurrency(
        WorkloadPattern::ConcurrentHotKeys,
        ExecutionStrategy::FullGalx,
        seed,
        count,
        &slots,
    );
    assert_eq!(concurrency_sweep.points.len(), 5);
    let p95_slot1 = concurrency_sweep.points[0].p95_latency;
    let p95_slot16 = concurrency_sweep.points[4].p95_latency;
    assert!(
        p95_slot1 >= p95_slot16,
        "Lower concurrency limit must increase queueing latency"
    );

    // 2. Storage cost multiplier sweep
    let storage_mults = [0.1, 0.5, 1.0, 5.0, 10.0];
    let storage_sweep = SensitivityEngine::sweep_storage_cost(
        WorkloadPattern::LargePayload,
        ExecutionStrategy::FullGalx,
        seed,
        count,
        &storage_mults,
    );
    assert_eq!(storage_sweep.points.len(), 5);
    assert!(storage_sweep.points[4].total_cost > storage_sweep.points[0].total_cost);

    // 3. Failure rate sweep
    let failure_rates = [0.0, 0.1, 0.2, 0.4];
    let failure_sweep = SensitivityEngine::sweep_failure_rate(
        WorkloadPattern::Mixed,
        ExecutionStrategy::FullGalx,
        seed,
        count,
        &failure_rates,
    );
    assert_eq!(failure_sweep.points.len(), 4);
    assert_eq!(failure_sweep.points[0].parameter_value, 0.0);
}
