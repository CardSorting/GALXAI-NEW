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

// 51. Single-Flight Concurrent Race on Coordinator Shutdown & High-Frequency Ingress
#[test]
fn test_51_single_flight_concurrent_shutdown_flood_and_immediate_bypass() {
    use galxai::core::joyride::{FlightJoinResult, SingleFlightCoordinator};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    let coordinator = Arc::new(SingleFlightCoordinator::new());
    let running = Arc::new(AtomicBool::new(true));

    // Spawn 20 concurrent worker threads flooding the coordinator
    let mut handles = Vec::new();
    for i in 0..20 {
        let coord = coordinator.clone();
        let run_flag = running.clone();
        handles.push(std::thread::spawn(move || {
            let mut bypass_count = 0;
            let mut iter = 0;
            while run_flag.load(Ordering::Relaxed) && iter < 100 {
                iter += 1;
                let res = coord.enter_or_wait(
                    "tenant_A",
                    "flood_key",
                    &format!("run_flood_{i}_{iter}"),
                    Duration::from_millis(50),
                );
                match res {
                    FlightJoinResult::Leader(guard) => {
                        std::thread::sleep(Duration::from_millis(2));
                        guard.bypass();
                    }
                    FlightJoinResult::WaitSuccess(_) => {}
                    FlightJoinResult::BypassOrFailed(_) => {
                        bypass_count += 1;
                    }
                }
            }
            bypass_count
        }));
    }

    // Allow workers to start, then initiate coordinator shutdown mid-flight
    std::thread::sleep(Duration::from_millis(10));
    let _aborted = coordinator.shutdown();
    assert!(coordinator.is_shutdown());

    // Stop workers
    running.store(false, Ordering::Relaxed);

    // Any requests issued post-shutdown MUST bypass immediately
    let post_shutdown_res = coordinator.enter_or_wait(
        "tenant_A",
        "flood_key",
        "run_after_shutdown",
        Duration::from_secs(5),
    );
    assert!(matches!(
        post_shutdown_res,
        FlightJoinResult::BypassOrFailed(None)
    ));

    for h in handles {
        let _ = h.join().unwrap();
    }
    assert_eq!(coordinator.active_flights_count(), 0);
}

// 52. Single-Flight Actual Leader Thread Panic Unwinding Fault Injection
#[test]
fn test_52_single_flight_leader_thread_panic_unwinding_and_waiter_survival() {
    use galxai::core::joyride::{FlightJoinResult, SingleFlightCoordinator};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    let coordinator = Arc::new(SingleFlightCoordinator::new());
    let leader_ready = Arc::new(AtomicBool::new(false));
    let waiter_waiting = Arc::new(AtomicBool::new(false));

    // 1. Leader thread starts, signals readiness, waits until waiter registers, then panics
    let coord1 = coordinator.clone();
    let l_ready = leader_ready.clone();
    let w_waiting = waiter_waiting.clone();
    let leader_handle = std::thread::spawn(move || {
        let join = coord1.enter_or_wait(
            "tenant_A",
            "panic_key",
            "run_panicking_leader",
            Duration::from_secs(5),
        );
        let _guard = match join {
            FlightJoinResult::Leader(g) => g,
            _ => panic!("Expected leader"),
        };
        // Leader has acquired leadership
        l_ready.store(true, Ordering::SeqCst);

        // Wait until waiter has entered condvar wait
        while !w_waiting.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }

        // Deliberate sudden crash / panic while holding guard
        panic!("simulated sudden leader crash");
    });

    // Wait for leader to become ready
    while !leader_ready.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(5));
    }

    // 2. Waiter enters and begins waiting for leader
    let coord2 = coordinator.clone();
    let w_waiting_clone = waiter_waiting.clone();
    let waiter_handle = std::thread::spawn(move || {
        // Signal that waiter is about to block
        w_waiting_clone.store(true, Ordering::SeqCst);
        coord2.enter_or_wait(
            "tenant_A",
            "panic_key",
            "run_waiting_worker",
            Duration::from_secs(5),
        )
    });

    // Leader panic should unwind
    let leader_res = leader_handle.join();
    assert!(leader_res.is_err(), "Leader thread must panic");

    // 3. Waiter MUST awaken cleanly with BypassOrFailed(None) rather than hanging or panicking!
    let waiter_res = waiter_handle.join().unwrap();
    assert!(
        matches!(waiter_res, FlightJoinResult::BypassOrFailed(None)),
        "Waiter must receive BypassOrFailed(None) on leader panic, got: {:?}",
        match &waiter_res {
            FlightJoinResult::Leader(_) => "Leader",
            FlightJoinResult::WaitSuccess(_) => "WaitSuccess",
            FlightJoinResult::BypassOrFailed(_) => "BypassOrFailed",
        }
    );

    // 4. Coordinator registration must be cleanly cleaned up and completely unpoisoned
    assert_eq!(coordinator.active_flights_count(), 0);

    // 5. Subsequent leader registration on the same key must succeed without poison errors
    let next_join = coordinator.enter_or_wait(
        "tenant_A",
        "panic_key",
        "run_subsequent_leader",
        Duration::from_secs(5),
    );
    match next_join {
        FlightJoinResult::Leader(mut g) => {
            g.mark_completed();
        }
        _ => panic!("Subsequent leader registration must succeed"),
    }
}

// 53. CAS Referential Integrity, Deletion Safety, HTTP Endpoints & Garbage Collection
#[tokio::test]
async fn test_53_cas_referential_integrity_http_endpoints_and_garbage_collection() {
    let fabric = build_default_fabric("test-secret-cas-ref");
    setup_tenant_a(&fabric);
    let app = build_router(fabric.clone());

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_cas_ref",
            ProviderKind::OpenAI,
            "sk-openai-cas-ref",
            5,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_cas_ref".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "CAS Ref Pool".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec!["shard_cas_ref".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 5,
        })
        .unwrap();

    // 1. Submit and execute a run that creates input and result CAS entries
    let sub = fabric
        .submit_run(
            "tenant_A",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: None,
                required_capabilities: vec![Capability::Reasoning],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "CAS referential integrity test payload".to_string(),
                }],
                stream: false,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();
    let run = fabric.process_next_queue_item().unwrap().unwrap();
    assert_eq!(run.status, RunStatus::Succeeded);

    let manifest = fabric.r2.load_manifest("tenant_A", &sub.run_id).unwrap();
    let result_hash = manifest.result_checksum_sha256;

    // 2. Verify CAS blob is recognized as actively referenced
    assert!(fabric.r2.is_cas_blob_referenced("tenant_A", &result_hash));

    // 3. Deletion of actively referenced CAS blob MUST be rejected with BadRequest
    let del_err = fabric
        .r2
        .delete_cas_blob("tenant_A", &result_hash)
        .unwrap_err();
    assert!(matches!(del_err, FabricError::BadRequest(_)));
    assert!(fabric.r2.cas_blob_exists("tenant_A", &result_hash));

    // 4. HTTP DELETE on actively referenced CAS blob -> 400 Bad Request
    let req_del_ref = Request::builder()
        .method("DELETE")
        .uri(format!("/v1/cas/{result_hash}"))
        .header("authorization", "Bearer token_tenant_A")
        .body(Body::empty())
        .unwrap();
    let resp_del_ref = app.clone().oneshot(req_del_ref).await.unwrap();
    assert_eq!(resp_del_ref.status(), StatusCode::BAD_REQUEST);

    // 5. HTTP HEAD on existing CAS blob -> 200 OK with x-content-sha256 header and empty body
    let req_head = Request::builder()
        .method("HEAD")
        .uri(format!("/v1/cas/{result_hash}"))
        .header("authorization", "Bearer token_tenant_A")
        .body(Body::empty())
        .unwrap();
    let resp_head = app.clone().oneshot(req_head).await.unwrap();
    assert_eq!(resp_head.status(), StatusCode::OK);
    assert_eq!(
        resp_head
            .headers()
            .get("x-content-sha256")
            .unwrap()
            .to_str()
            .unwrap(),
        result_hash.to_ascii_lowercase()
    );

    // 6. Upload an unreferenced standalone CAS blob
    let unref_payload = b"Standalone unreferenced artifact for GC test".to_vec();
    let (_, unref_hash) = fabric.r2.put_cas_blob("tenant_A", unref_payload);
    assert!(!fabric.r2.is_cas_blob_referenced("tenant_A", &unref_hash));

    // 7. HTTP DELETE on unreferenced blob -> 204 No Content
    let req_del_unref = Request::builder()
        .method("DELETE")
        .uri(format!("/v1/cas/{unref_hash}"))
        .header("authorization", "Bearer token_tenant_A")
        .body(Body::empty())
        .unwrap();
    let resp_del_unref = app.clone().oneshot(req_del_unref).await.unwrap();
    assert_eq!(resp_del_unref.status(), StatusCode::NO_CONTENT);
    assert!(!fabric.r2.cas_blob_exists("tenant_A", &unref_hash));

    // 8. Upload another unreferenced blob and run garbage_collect_cas_blobs
    let gc_payload = b"Garbage collect candidate".to_vec();
    let (_, gc_hash) = fabric.r2.put_cas_blob("tenant_A", gc_payload);
    let collected = fabric.r2.garbage_collect_cas_blobs("tenant_A").unwrap();
    assert!(collected.contains(&gc_hash));
    assert!(!fabric.r2.cas_blob_exists("tenant_A", &gc_hash));
    // Referenced result blob must still exist safely!
    assert!(fabric.r2.cas_blob_exists("tenant_A", &result_hash));
}

// 54. Execution Reconciliation Idempotent Settlement & Terminal State Protection
#[test]
fn test_54_reconciliation_idempotent_settlement_and_terminal_protection() {
    let fabric = build_default_fabric("test-secret-reconcile-idempotent");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_rec_idem",
            ProviderKind::OpenAI,
            "sk-openai-rec-idem",
            2,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_rec_idem".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Reconcile Idem Pool".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec!["shard_rec_idem".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 2,
        })
        .unwrap();

    fabric.providers.set_fault_for_api_key(
        "sk-openai-rec-idem",
        SimulatedFault::Timeout {
            message: "Provider timeout for idempotent reconciliation".to_string(),
        },
    );

    let sub = fabric
        .submit_run(
            "tenant_A",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: None,
                required_capabilities: vec![Capability::Reasoning],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Idempotent reconciliation proof".to_string(),
                }],
                stream: false,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();

    let _ = fabric.process_next_queue_item().unwrap_err();
    assert_eq!(
        fabric
            .ledger
            .get_run_for_tenant("tenant_A", &sub.run_id)
            .unwrap()
            .status,
        RunStatus::Unknown
    );

    let rec_res = NormalizedResult {
        run_id: sub.run_id.clone(),
        tenant_id: "tenant_A".to_string(),
        provider: ProviderKind::OpenAI,
        model: "gpt-4o".to_string(),
        shard_id: "shard_rec_idem".to_string(),
        output_text: "Idempotently reconciled result".to_string(),
        tool_calls: vec![],
        usage: UsageRecord::default(),
        completed_at: Utc::now(),
        application_id: None,
        tenant_application_id: None,
    };

    // 1. First reconciliation settles run to Succeeded
    let first = fabric
        .reconcile_unknown_run("tenant_A", &sub.run_id, Some(rec_res.clone()))
        .unwrap();
    assert_eq!(first.status, RunStatus::Succeeded);

    // 2. Duplicate reconciliation request MUST return Ok(run) (idempotent settlement)
    let duplicate = fabric
        .reconcile_unknown_run("tenant_A", &sub.run_id, Some(rec_res.clone()))
        .unwrap();
    assert_eq!(duplicate.status, RunStatus::Succeeded);
    assert_eq!(duplicate.run_id, sub.run_id);

    // 3. Test Terminal Failure Protection: Run reconciled as Failed cannot be resurrected by late response
    let sub_fail = fabric
        .submit_run(
            "tenant_A",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: None,
                required_capabilities: vec![Capability::Reasoning],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Fail reconciliation proof".to_string(),
                }],
                stream: false,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();

    let _ = fabric.process_next_queue_item().unwrap_err();
    assert_eq!(
        fabric
            .ledger
            .get_run_for_tenant("tenant_A", &sub_fail.run_id)
            .unwrap()
            .status,
        RunStatus::Unknown
    );

    // Reconcile as Failed (provider confirms inference never happened)
    let failed_run = fabric
        .reconcile_unknown_run("tenant_A", &sub_fail.run_id, None)
        .unwrap();
    assert_eq!(failed_run.status, RunStatus::Failed);

    // Late provider response arrives after run is already Failed -> MUST BE REJECTED!
    let late_res = NormalizedResult {
        run_id: sub_fail.run_id.clone(),
        tenant_id: "tenant_A".to_string(),
        provider: ProviderKind::OpenAI,
        model: "gpt-4o".to_string(),
        shard_id: "shard_rec_idem".to_string(),
        output_text: "Late zombie response".to_string(),
        tool_calls: vec![],
        usage: UsageRecord::default(),
        completed_at: Utc::now(),
        application_id: None,
        tenant_application_id: None,
    };
    let late_err = fabric
        .reconcile_unknown_run("tenant_A", &sub_fail.run_id, Some(late_res))
        .unwrap_err();
    assert!(matches!(
        late_err,
        FabricError::InvalidStateTransition {
            from: RunStatus::Failed,
            to: RunStatus::Reconciling
        }
    ));
    assert_eq!(
        fabric
            .ledger
            .get_run_for_tenant("tenant_A", &sub_fail.run_id)
            .unwrap()
            .status,
        RunStatus::Failed
    );
}

// 55. JoyRide Invalidation & Clear Mutex Panic Resilience
#[test]
fn test_55_joyride_invalidation_and_clear_panic_resilience() {
    use galxai::core::joyride::{
        JoyRideBudgetConfig, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability, JoyRideEngine,
        JoyRideInvalidateTarget, JoyRideSafetyClassification, JoyRideSetMetadata,
    };
    use std::sync::Arc;

    let engine = JoyRideEngine::new(JoyRideBudgetConfig::default());

    let panicking_handler = Arc::new(|_entry: &_| {
        panic!("deliberate panic inside cleanup handler for invalidate and clear tests");
    });

    let make_meta = |key: &str| JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::TaskLocal,
        scope: JoyRideCacheScope::task("tenant_inv_panic"),
        owner_task_id: "tenant_inv_panic".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(100),
        fingerprint: format!("fp_{key}"),
        workspace_fingerprint: String::new(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: Some(panicking_handler.clone()),
        admission_reason: "panic_test".to_string(),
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

    let _ = engine.set("k1", serde_json::json!({"v": 1}), make_meta("k1"));
    let _ = engine.set("k2", serde_json::json!({"v": 2}), make_meta("k2"));

    // 1. Invalidate targeting k1 with a panicking cleanup handler MUST NOT panic or poison the lock
    let target = JoyRideInvalidateTarget {
        scope: Some(JoyRideCacheScope::task("tenant_inv_panic")),
        cache_kind: Some(JoyRideCacheKind::TaskLocal),
        owner_task_id: Some("tenant_inv_panic".to_string()),
        workspace_fingerprint: None,
        approval_boundary_id: None,
        reason: None,
    };
    let invalidated = engine.invalidate(target);
    assert_eq!(invalidated, 2);

    // 2. Set another entry and test clear() with panicking cleanup handler
    let _ = engine.set("k3", serde_json::json!({"v": 3}), make_meta("k3"));
    engine.clear();

    // 3. Verify engine mutex is completely healthy and operational
    let post_set = engine.set("k4", serde_json::json!({"v": 4}), make_meta("k4"));
    assert!(post_set.accepted);
    assert_eq!(
        engine.get_for_tenant("tenant_inv_panic", "k4", None),
        Some(serde_json::json!({"v": 4}))
    );
}

// 56. JoyRide Rejection of Missing Optional Fingerprint Fields
#[test]
fn test_56_joyride_rejection_of_missing_optional_fingerprint_fields() {
    use galxai::core::joyride::{
        JoyRideBudgetConfig, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability, JoyRideEngine,
        JoyRideSafetyClassification, JoyRideSetMetadata, JoyRideValidationFingerprint,
    };

    let engine = JoyRideEngine::new(JoyRideBudgetConfig::default());

    // Entry registered WITHOUT git_head, dependency_fingerprint, or environment
    let meta = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::HotExecution,
        scope: JoyRideCacheScope::task("tenant_missing_fp"),
        owner_task_id: "tenant_missing_fp".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: None,
        fingerprint: "fp_base".to_string(),
        workspace_fingerprint: String::new(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: None,
        admission_reason: "test_missing_fp".to_string(),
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

    let _ = engine.set("key_missing_fp", serde_json::json!({"data": "value"}), meta);

    // Query 1: Baseline query without validation -> Hit
    assert!(engine
        .get_for_tenant("tenant_missing_fp", "key_missing_fp", None)
        .is_some());

    // Query 2: Caller requires git_head = Some("git_rev_commit_x"), but entry has None -> MUST BE REJECTED!
    let vf_git = JoyRideValidationFingerprint {
        workspace_fingerprint: None,
        fingerprint: None,
        approval_boundary_id: None,
        generation: None,
        dependency_fingerprint: None,
        lockfile_fingerprint: None,
        git_head: Some("git_rev_commit_x".to_string()),
        environment_fingerprint: None,
        runtime_version: None,
        tool_version: None,
        relevant_file_hashes: None,
    };
    assert!(
        engine
            .get_for_tenant("tenant_missing_fp", "key_missing_fp", Some(&vf_git))
            .is_none(),
        "Entry lacking git_head must not match caller requiring git_head"
    );

    // Query 3: Caller requires dependency_fingerprint = Some("dep_required"), entry has None -> MUST BE REJECTED!
    let vf_dep = JoyRideValidationFingerprint {
        workspace_fingerprint: None,
        fingerprint: None,
        approval_boundary_id: None,
        generation: None,
        dependency_fingerprint: Some("dep_required".to_string()),
        lockfile_fingerprint: None,
        git_head: None,
        environment_fingerprint: None,
        runtime_version: None,
        tool_version: None,
        relevant_file_hashes: None,
    };
    assert!(
        engine.get_for_tenant("tenant_missing_fp", "key_missing_fp", Some(&vf_dep)).is_none(),
        "Entry lacking dependency_fingerprint must not match caller requiring dependency_fingerprint"
    );
}

// ==============================================================================
// ZENITH COMMISSION 7: SYNTHETIC INFRASTRUCTURE LABORATORY ACCEPTANCE SUITE
// Tests 57 - 68: Determinism, Workloads A-J, Cost Invariants, Strategy Harness,
// JoyRide Drift, Single-Flight, Buffering, CAS Isolation, Resources, Faults,
// Adaptive Heuristics, Sensitivity Sweeps & Break-Even Discovery.
// ==============================================================================

// 57. Deterministic Simulation Reproducibility (Bit-Exact Across Runs)
#[test]
fn test_57_deterministic_simulation_reproducibility() {
    use galxai::{
        ExecutionStrategy, FaultInjectionConfig, ResourceLimits, SimulationEngine,
        SyntheticCostModel, WorkloadPattern,
    };

    let seed = 133742;
    let cost_model = SyntheticCostModel::balanced();

    // Run 1 with seed
    let report1 = SimulationEngine::run_experiment(
        "run1",
        ExecutionStrategy::FullGalx,
        WorkloadPattern::Mixed,
        seed,
        60,
        &cost_model,
        ResourceLimits::default(),
        FaultInjectionConfig::default(),
        None,
    );

    // Run 2 with identical seed
    let report2 = SimulationEngine::run_experiment(
        "run2",
        ExecutionStrategy::FullGalx,
        WorkloadPattern::Mixed,
        seed,
        60,
        &cost_model,
        ResourceLimits::default(),
        FaultInjectionConfig::default(),
        None,
    );

    // Bit-exact reproducibility assertions
    assert_eq!(
        report1.operations, report2.operations,
        "Operations must be bit-exact across identical seeds"
    );
    assert_eq!(
        report1.resources, report2.resources,
        "Resource consumption must be bit-exact"
    );
    assert_eq!(
        report1.executions, report2.executions,
        "Execution outcomes must be bit-exact"
    );
    assert_eq!(
        report1.performance, report2.performance,
        "Performance percentiles must be bit-exact"
    );
    assert_eq!(
        report1.economics.total_synthetic_cost,
        report2.economics.total_synthetic_cost
    );
    assert_eq!(
        report1.economics.net_synthetic_savings,
        report2.economics.net_synthetic_savings
    );

    // Run with different seed should produce distinct results
    let report_diff = SimulationEngine::run_experiment(
        "diff_seed",
        ExecutionStrategy::FullGalx,
        WorkloadPattern::Mixed,
        seed + 999,
        60,
        &cost_model,
        ResourceLimits::default(),
        FaultInjectionConfig::default(),
        None,
    );
    assert_ne!(
        report1.performance.total_simulated_ticks,
        report_diff.performance.total_simulated_ticks
    );
}
