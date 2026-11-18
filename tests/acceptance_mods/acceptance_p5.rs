// [LAYER: UI]
#![allow(unused_imports)]
use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{Duration, Utc};
use http_body_util::BodyExt;
use std::collections::{BTreeSet, HashMap};
use tower::ServiceExt;

use crate::acceptance_harness;
use acceptance_harness::{make_evidence, setup_tenant_a};

use galxai::api::build_router;
use galxai::build_default_fabric;
use galxai::domain::{
    Capability, ChatMessage, FabricError, ModelEvidence, NormalizedResult, ProviderKind, RunStatus,
    RunSubmissionRequest, SelectionPolicy, ShardAvailability, UsageRecord, WorkloadPool,
};
use galxai::execution::HeavensFabric;
use galxai::providers::SimulatedFault;

// 26. Per-Tier Budget Pressure Eviction and Active TTL Sweep
#[test]
fn test_26_per_tier_budget_enforcement_and_active_ttl_sweep() {
    use galxai::core::joyride::{
        JoyRideBudgetConfig, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability, JoyRideEngine,
        JoyRideSafetyClassification, JoyRideSetMetadata,
    };
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    // Budget with 500 bytes for HotExecution, 10_000 max total
    let mut budget = JoyRideBudgetConfig::default();
    budget
        .per_kind_budget_bytes
        .insert(JoyRideCacheKind::HotExecution, 500);
    budget.max_total_bytes = 10_000;
    let engine = JoyRideEngine::new(budget);

    let cleaned_up = Arc::new(AtomicBool::new(false));
    let cleaned_up_clone = cleaned_up.clone();

    let meta1 = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::HotExecution,
        scope: JoyRideCacheScope::task("t1"),
        owner_task_id: "tenant_A".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(300),
        fingerprint: "fp1".to_string(),
        workspace_fingerprint: String::new(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: Some(Arc::new(move |_| {
            cleaned_up_clone.store(true, Ordering::SeqCst);
        })),
        admission_reason: "t1".to_string(),
        safety_classification: JoyRideSafetyClassification::Workspace,
        generation: 1,
        dependency_fingerprint: None,
        lockfile_fingerprint: None,
        git_head: None,
        environment_fingerprint: None,
        runtime_version: None,
        tool_version: None,
        relevant_file_hashes: None,
    };
    assert!(
        engine
            .set("hot:1", serde_json::json!({"n": 1}), meta1.clone())
            .accepted
    );

    // Second HotExecution entry (300 bytes) -> 300 + 300 = 600 > kind_budget(500)
    // Even though total (600) is far below max_total_bytes (10_000), per-tier budget MUST evict hot:1!
    let mut meta2 = meta1.clone();
    meta2.fingerprint = "fp2".to_string();
    meta2.cleanup_handler = None;
    assert!(
        engine
            .set("hot:2", serde_json::json!({"n": 2}), meta2)
            .accepted
    );

    // hot:1 must be evicted by per-tier pressure, triggering cleanup handler!
    assert!(cleaned_up.load(Ordering::SeqCst));
    assert!(engine.get("hot:1", None).is_none());
    assert!(engine.get("hot:2", None).is_some());

    // Active TTL sweep test: insert entry with 1ms TTL
    let mut meta_ttl = meta1.clone();
    meta_ttl.ttl_ms = 1;
    meta_ttl.fingerprint = "fp_ttl".to_string();
    meta_ttl.cleanup_handler = None;
    assert!(
        engine
            .set("hot:ttl", serde_json::json!({"n": 3}), meta_ttl)
            .accepted
    );

    std::thread::sleep(std::time::Duration::from_millis(5));
    let swept = engine.sweep_expired();
    assert!(swept >= 1);
    assert!(engine.get("hot:ttl", None).is_none());
    assert!(engine.stats().expired_sweep_count >= 1);
}

// 27. Content-Addressable Storage (CAS) Deduplication & Integrity Verification
#[test]
fn test_27_content_addressable_storage_deduplication_and_integrity_verification() {
    let fabric = build_default_fabric("test-secret-cas");

    let payload = b"Hello, Content Addressable Storage in GALX Fabric!".to_vec();

    // 1. Put CAS blob
    let (key1, hash1) = fabric.r2.put_cas_blob("tenant_A", payload.clone());
    assert!(key1.contains("tenants/tenant_A/cas/"));

    // 2. Put duplicate CAS blob -> deduplication, same key
    let (key2, hash2) = fabric.r2.put_cas_blob("tenant_A", payload.clone());
    assert_eq!(key1, key2);
    assert_eq!(hash1, hash2);

    // 3. Retrieve and verify cryptographic integrity
    let retrieved = fabric.r2.get_cas_blob("tenant_A", &hash1).unwrap();
    assert_eq!(retrieved, payload);

    // 4. Integrity verification failure: corrupt the stored bytes
    fabric
        .r2
        .put_bytes(&key1, b"Tampered malicious payload".to_vec());
    let tamper_result = fabric.r2.get_cas_blob("tenant_A", &hash1);
    assert!(tamper_result.is_err());
    match tamper_result {
        Err(FabricError::BadRequest(msg)) => {
            assert!(msg.contains("CAS integrity verification failed"));
        }
        other => panic!("expected CAS integrity verification error, got {other:?}"),
    }
}

// 28. Side-Effecting Tool Calls Bypass Execution Reuse
#[test]
fn test_28_side_effecting_tool_calls_bypass_reuse() {
    use galxai::core::joyride::ExecutionIdentityV1;

    let pure_result = NormalizedResult {
        run_id: "run_p".to_string(),
        tenant_id: "tenant_A".to_string(),
        provider: ProviderKind::OpenAI,
        model: "gpt-4o".to_string(),
        shard_id: "s1".to_string(),
        output_text: "Pure computation answer".to_string(),
        tool_calls: vec![],
        usage: UsageRecord::default(),
        completed_at: Utc::now(),
        application_id: None,
        tenant_application_id: None,
    };
    // Pure computation is safe to reuse
    assert!(ExecutionIdentityV1::is_result_safe_for_reuse(&pure_result));

    // Execution with tool calls (side effects, external state mutations) must FAIL CLOSED
    let mut mutating_result = pure_result.clone();
    mutating_result.tool_calls.push(serde_json::json!({
        "tool": "modify_database_record",
        "parameters": { "id": 42 }
    }));
    assert!(!ExecutionIdentityV1::is_result_safe_for_reuse(
        &mutating_result
    ));

    // Empty output is not safe for reuse
    let mut empty_result = pure_result.clone();
    empty_result.output_text = "   ".to_string();
    assert!(!ExecutionIdentityV1::is_result_safe_for_reuse(
        &empty_result
    ));
}

// 29. Cache Benchmarking & Disposable Infrastructure Resilience
#[test]
fn test_29_cache_benchmarks_and_resilience_under_adversarial_pressure() {
    use std::time::Instant;

    let fabric = build_default_fabric("test-secret-bench");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_bench_1",
            ProviderKind::OpenAI,
            "sk-openai-bench",
            2,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_bench".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "BenchPool".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec!["shard_bench_1".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 5,
        })
        .unwrap();

    let request = RunSubmissionRequest {
        model: "gpt-4o".to_string(),
        provider: Some(ProviderKind::OpenAI),
        pool_id: None,
        required_capabilities: vec![Capability::Reasoning],
        input: vec![ChatMessage {
            role: "user".to_string(),
            content: "Benchmark query for cache hit latency".to_string(),
        }],
        stream: false,
        application_id: None,
        tenant_application_id: None,
    };

    // Cold miss submission + worker execution
    let sub = fabric
        .submit_run("tenant_A", None, request.clone())
        .unwrap();
    assert_eq!(sub.run_status, RunStatus::Dispatched);
    let _ = fabric.process_next_queue_item().unwrap().unwrap();

    // Warm cache hits benchmark: 100 consecutive submissions
    let start = Instant::now();
    let iterations = 100;
    for _ in 0..iterations {
        let hit = fabric
            .submit_run("tenant_A", None, request.clone())
            .unwrap();
        assert_eq!(hit.run_status, RunStatus::Succeeded);
    }
    let total_duration = start.elapsed();
    let avg_latency_us = total_duration.as_micros() / iterations;
    assert!(
        avg_latency_us < 2000,
        "Cache hit avg latency was {avg_latency_us}us"
    );

    // Disposable Cache Resilience: losing cache entirely never destabilizes system
    fabric.joyride.clear();
    assert_eq!(fabric.joyride.stats().entry_count, 0);

    // Submission after cache wipe transparently routes and executes without failure!
    let recovery_sub = fabric
        .submit_run("tenant_A", None, request.clone())
        .unwrap();
    assert_eq!(recovery_sub.run_status, RunStatus::Dispatched);
    let recovered_run = fabric.process_next_queue_item().unwrap().unwrap();
    assert_eq!(recovered_run.status, RunStatus::Succeeded);
}

// 30. Concurrent Single-Flight Coordination & Zero Duplicate Leader Invariant
#[test]
fn test_30_concurrent_single_flight_coordination_and_zero_duplicate_leader() {
    use galxai::core::joyride::{FlightJoinResult, SingleFlightCoordinator};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Barrier};
    use std::thread;
    use std::time::Duration;

    let coordinator = Arc::new(SingleFlightCoordinator::new());
    let thread_count = 10;
    let barrier = Arc::new(Barrier::new(thread_count));
    let leader_count = Arc::new(AtomicUsize::new(0));
    let waiter_success_count = Arc::new(AtomicUsize::new(0));

    let sample_result = NormalizedResult {
        run_id: "leader_run".to_string(),
        tenant_id: "tenant_A".to_string(),
        provider: ProviderKind::OpenAI,
        model: "gpt-4o".to_string(),
        shard_id: "shard_1".to_string(),
        output_text: "Single-flight coalesced response".to_string(),
        tool_calls: vec![],
        usage: UsageRecord::default(),
        completed_at: Utc::now(),
        application_id: None,
        tenant_application_id: None,
    };

    let mut handles = Vec::new();
    for i in 0..thread_count {
        let coord = coordinator.clone();
        let b = barrier.clone();
        let leaders = leader_count.clone();
        let waiters = waiter_success_count.clone();
        let res = sample_result.clone();

        handles.push(thread::spawn(move || {
            b.wait(); // Release all threads at the exact same instant
            match coord.enter_or_wait(
                "tenant_A",
                "identical_key_42",
                &format!("run_{i}"),
                Duration::from_secs(5),
            ) {
                FlightJoinResult::Leader(mut guard) => {
                    leaders.fetch_add(1, Ordering::SeqCst);
                    // Simulate provider execution delay while holding flight open
                    thread::sleep(Duration::from_millis(50));
                    coord.complete("tenant_A", "identical_key_42", &res);
                    guard.mark_completed();
                }
                FlightJoinResult::WaitSuccess(coalesced) => {
                    assert_eq!(coalesced.output_text, "Single-flight coalesced response");
                    waiters.fetch_add(1, Ordering::SeqCst);
                }
                FlightJoinResult::BypassOrFailed(err) => {
                    panic!("Unexpected bypass or failure for thread {i}: {err:?}");
                }
            }
        }));
    }

    for h in handles {
        h.join().unwrap();
    }

    // Atomic leader invariant: EXACTLY 1 thread became leader, all other 9 threads coalesced
    assert_eq!(leader_count.load(Ordering::SeqCst), 1);
    assert_eq!(
        waiter_success_count.load(Ordering::SeqCst),
        thread_count - 1
    );
    assert_eq!(coordinator.active_flights_count(), 0);
}

// 31. Single-Flight Provider Timeout Failure Propagation (No Blind Retry)
#[test]
fn test_31_single_flight_timeout_failure_marks_unknown_without_blind_retry() {
    use galxai::core::joyride::{FlightJoinResult, SingleFlightCoordinator};
    use std::time::Duration;

    // 1. Direct SingleFlightCoordinator failure propagation verification
    let coord = SingleFlightCoordinator::new();
    let join_leader =
        coord.enter_or_wait("tenant_A", "key_timeout", "run_1", Duration::from_secs(5));
    let mut leader_guard = match join_leader {
        FlightJoinResult::Leader(g) => g,
        _ => panic!("Expected leader"),
    };

    let coord_clone = coord.clone();
    let waiter_handle = std::thread::spawn(move || {
        coord_clone.enter_or_wait("tenant_A", "key_timeout", "run_2", Duration::from_secs(5))
    });

    std::thread::sleep(Duration::from_millis(20));

    // Leader encounters timeout failure and notifies waiters
    coord.fail(
        "tenant_A",
        "key_timeout",
        FabricError::ProviderError {
            provider: ProviderKind::OpenAI,
            message: "Upstream gateway timed out".to_string(),
            rate_limited: false,
            timeout: true,
        },
    );
    leader_guard.mark_completed();

    let waiter_res = waiter_handle.join().unwrap();
    match waiter_res {
        FlightJoinResult::BypassOrFailed(Some(FabricError::ProviderError { timeout, .. })) => {
            assert!(timeout, "Expected timeout failure propagated to waiter");
        }
        other => panic!(
            "Expected BypassOrFailed with ProviderError timeout, got {:?}",
            std::mem::discriminant(&other)
        ),
    }

    // 2. End-to-end fabric execution authority: provider timeout marks UNKNOWN and releases lease
    let fabric = build_default_fabric("test-secret-sf-fail");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_fail_1",
            ProviderKind::OpenAI,
            "sk-openai-fail",
            2,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();

    let pool_coord = fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_fail".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "FailPool".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec!["shard_fail_1".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 5,
        })
        .unwrap();

    let req = RunSubmissionRequest {
        model: "gpt-4o".to_string(),
        provider: Some(ProviderKind::OpenAI),
        pool_id: None,
        required_capabilities: vec![Capability::Reasoning],
        input: vec![ChatMessage {
            role: "user".to_string(),
            content: "Timeout query".to_string(),
        }],
        stream: false,
        application_id: None,
        tenant_application_id: None,
    };

    let sub1 = fabric.submit_run("tenant_A", None, req).unwrap();
    fabric.providers.set_fault_for_api_key(
        "sk-openai-fail",
        SimulatedFault::Timeout {
            message: "Upstream gateway timed out".to_string(),
        },
    );

    // Leader executes queued run 1 which encounters timeout
    let res1 = fabric.process_next_queue_item();
    assert!(res1.is_err());

    // Verify run 1 transitioned to Unknown and lease was released
    let r1 = fabric
        .ledger
        .get_run_for_tenant("tenant_A", &sub1.run_id)
        .unwrap();
    assert_eq!(r1.status, RunStatus::Unknown);
    assert_eq!(pool_coord.active_lease_count(), 0);
}

// 32. Per-Task Memory Budget Enforcement & Stale-First Eviction Priority
#[test]
fn test_32_per_task_memory_budget_enforcement_and_stale_first_eviction() {
    use galxai::core::joyride::{
        JoyRideBudgetConfig, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability, JoyRideEngine,
        JoyRideInvalidationReason, JoyRideSafetyClassification, JoyRideSetMetadata,
    };
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    // Configure budget: 1000 bytes max per task, 300 max artifact, 2000 max total bytes
    let budget = JoyRideBudgetConfig {
        max_per_task_bytes: 1000,
        max_artifact_bytes: 300,
        max_total_bytes: 2_000,
        ..Default::default()
    };
    let engine = JoyRideEngine::new(budget);

    // 1. Oversized scratch artifact rejection (> max_artifact_bytes)
    let meta_oversized_artifact = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::ScratchArtifact,
        scope: JoyRideCacheScope::scratch("sc_1"),
        owner_task_id: "tenant_A".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(400), // > 300
        fingerprint: "fp_sc_over".to_string(),
        workspace_fingerprint: String::new(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: None,
        admission_reason: "artifact_test".to_string(),
        safety_classification: JoyRideSafetyClassification::Workspace,
        generation: 1,
        dependency_fingerprint: None,
        lockfile_fingerprint: None,
        git_head: None,
        environment_fingerprint: None,
        runtime_version: None,
        tool_version: None,
        relevant_file_hashes: None,
    };
    let res = engine.set(
        "sc:over",
        serde_json::json!({}),
        meta_oversized_artifact.clone(),
    );
    assert!(!res.accepted);
    assert_eq!(res.reason, "rejected_oversized_artifact");

    // 2. Per-task budget enforcement:
    // Insert 600 bytes for tenant_A
    let cleaned_a1 = Arc::new(AtomicBool::new(false));
    let cleaned_a1_clone = cleaned_a1.clone();
    let meta_a1 = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::TaskLocal,
        scope: JoyRideCacheScope::task("tA"),
        owner_task_id: "tenant_A".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(600),
        fingerprint: "fp_a1".to_string(),
        workspace_fingerprint: String::new(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: Some(Arc::new(move |_| {
            cleaned_a1_clone.store(true, Ordering::SeqCst);
        })),
        admission_reason: "a1".to_string(),
        safety_classification: JoyRideSafetyClassification::TaskLocal,
        generation: 1,
        dependency_fingerprint: None,
        lockfile_fingerprint: None,
        git_head: None,
        environment_fingerprint: None,
        runtime_version: None,
        tool_version: None,
        relevant_file_hashes: None,
    };
    assert!(
        engine
            .set("task:a1", serde_json::json!({}), meta_a1)
            .accepted
    );

    // Insert 600 bytes for tenant_B (succeeds independently)
    let meta_b1 = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::TaskLocal,
        scope: JoyRideCacheScope::task("tB"),
        owner_task_id: "tenant_B".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(600),
        fingerprint: "fp_b1".to_string(),
        workspace_fingerprint: String::new(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: None,
        admission_reason: "b1".to_string(),
        safety_classification: JoyRideSafetyClassification::TaskLocal,
        generation: 1,
        dependency_fingerprint: None,
        lockfile_fingerprint: None,
        git_head: None,
        environment_fingerprint: None,
        runtime_version: None,
        tool_version: None,
        relevant_file_hashes: None,
    };
    assert!(
        engine
            .set("task:b1", serde_json::json!({}), meta_b1)
            .accepted
    );

    // Insert another 600 bytes for tenant_A -> 600 + 600 = 1200 > max_per_task_bytes (1000)
    // Must evict task:a1 to make room, while task:b1 remains untouched!
    let mut meta_a2 = meta_oversized_artifact;
    meta_a2.cache_kind = JoyRideCacheKind::TaskLocal;
    meta_a2.estimated_bytes = Some(600);
    meta_a2.fingerprint = "fp_a2".to_string();
    meta_a2.owner_task_id = "tenant_A".to_string();
    assert!(
        engine
            .set("task:a2", serde_json::json!({}), meta_a2)
            .accepted
    );

    assert!(
        cleaned_a1.load(Ordering::SeqCst),
        "task:a1 must be evicted under tenant_A task pressure"
    );
    assert!(engine.get("task:a1", None).is_none());
    assert!(engine.get("task:a2", None).is_some());
    assert!(
        engine.get("task:b1", None).is_some(),
        "tenant_B entries must remain untouched"
    );

    // 3. Stale-first eviction priority:
    // WorkspaceIndex (eviction rank 4) marked stale vs HotExecution (rank 0, valid)
    let meta_ws = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::WorkspaceIndex,
        scope: JoyRideCacheScope::workspace("ws"),
        owner_task_id: "tenant_C".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(600),
        fingerprint: "fp_ws".to_string(),
        workspace_fingerprint: String::new(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: None,
        admission_reason: "ws".to_string(),
        safety_classification: JoyRideSafetyClassification::Workspace,
        generation: 1,
        dependency_fingerprint: None,
        lockfile_fingerprint: None,
        git_head: None,
        environment_fingerprint: None,
        runtime_version: None,
        tool_version: None,
        relevant_file_hashes: None,
    };
    assert!(
        engine
            .set("ws:stale", serde_json::json!({}), meta_ws)
            .accepted
    );
    engine.mark_stale("ws:stale", JoyRideInvalidationReason::ManualStaleMark);

    let meta_hot = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::HotExecution,
        scope: JoyRideCacheScope::task("tC"),
        owner_task_id: "tenant_C".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(600),
        fingerprint: "fp_hot".to_string(),
        workspace_fingerprint: String::new(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: None,
        admission_reason: "hot".to_string(),
        safety_classification: JoyRideSafetyClassification::Workspace,
        generation: 1,
        dependency_fingerprint: None,
        lockfile_fingerprint: None,
        git_head: None,
        environment_fingerprint: None,
        runtime_version: None,
        tool_version: None,
        relevant_file_hashes: None,
    };
    assert!(
        engine
            .set("hot:valid", serde_json::json!({}), meta_hot)
            .accepted
    );

    // Stale WorkspaceIndex must be evicted first under memory pressure
    assert!(engine.get("ws:stale", None).is_none());
    assert!(engine.get("hot:valid", None).is_some());
}

// 33. Key Replacement Invokes Cleanup Handler & Updates Accounting
#[test]
fn test_33_key_replacement_invokes_cleanup_handler_and_updates_accounting() {
    use galxai::core::joyride::{
        JoyRideBudgetConfig, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability, JoyRideEngine,
        JoyRideSafetyClassification, JoyRideSetMetadata,
    };
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let engine = JoyRideEngine::new(JoyRideBudgetConfig::default());
    let cleaned_old = Arc::new(AtomicBool::new(false));
    let cleaned_old_clone = cleaned_old.clone();

    let meta_v1 = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::HotExecution,
        scope: JoyRideCacheScope::task("t1"),
        owner_task_id: "tenant_A".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(150),
        fingerprint: "fp_v1".to_string(),
        workspace_fingerprint: String::new(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: Some(Arc::new(move |_| {
            cleaned_old_clone.store(true, Ordering::SeqCst);
        })),
        admission_reason: "v1".to_string(),
        safety_classification: JoyRideSafetyClassification::Workspace,
        generation: 1,
        dependency_fingerprint: None,
        lockfile_fingerprint: None,
        git_head: None,
        environment_fingerprint: None,
        runtime_version: None,
        tool_version: None,
        relevant_file_hashes: None,
    };
    assert!(
        engine
            .set("key_replace_test", serde_json::json!({"ver": 1}), meta_v1)
            .accepted
    );
    assert!(!cleaned_old.load(Ordering::SeqCst));

    // Replace the existing key with version 2
    let meta_v2 = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::HotExecution,
        scope: JoyRideCacheScope::task("t1"),
        owner_task_id: "tenant_A".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(250),
        fingerprint: "fp_v2".to_string(),
        workspace_fingerprint: String::new(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: None,
        admission_reason: "v2".to_string(),
        safety_classification: JoyRideSafetyClassification::Workspace,
        generation: 1,
        dependency_fingerprint: None,
        lockfile_fingerprint: None,
        git_head: None,
        environment_fingerprint: None,
        runtime_version: None,
        tool_version: None,
        relevant_file_hashes: None,
    };
    assert!(
        engine
            .set("key_replace_test", serde_json::json!({"ver": 2}), meta_v2)
            .accepted
    );

    // Old entry's cleanup handler MUST have been called!
    assert!(
        cleaned_old.load(Ordering::SeqCst),
        "Replacing an existing key must invoke old entry's cleanup handler"
    );

    // Value must be updated to version 2
    let val = engine.get("key_replace_test", None).unwrap();
    assert_eq!(val["ver"], 2);

    // Entry count should still be 1 (replaced, not duplicated)
    assert_eq!(engine.stats().entry_count, 1);
}
