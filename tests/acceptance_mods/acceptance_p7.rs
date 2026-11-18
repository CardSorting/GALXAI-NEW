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

// 42. Reconciled Unknown Run Admitted to JoyRide Execution Cache & Whitespace-Only Prompts Rejected
#[test]
fn test_42_reconciled_unknown_run_admitted_to_joyride_cache_and_empty_prompt_rejected() {
    let fabric = build_default_fabric("test-secret-reconcile-cache");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_rec",
            ProviderKind::OpenAI,
            "sk-openai-rec",
            2,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_rec".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Reconcile Pool".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec!["shard_rec".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 2,
        })
        .unwrap();

    // 1. Whitespace-only prompts must be rejected with BadRequest at submit_run
    let empty_prompt_req = RunSubmissionRequest {
        model: "gpt-4o".to_string(),
        provider: Some(ProviderKind::OpenAI),
        pool_id: None,
        required_capabilities: vec![Capability::Reasoning],
        input: vec![ChatMessage {
            role: "user".to_string(),
            content: "   \n\t  \n  ".to_string(),
        }],
        stream: false,
        application_id: None,
        tenant_application_id: None,
    };
    let empty_err = fabric
        .submit_run("tenant_A", None, empty_prompt_req)
        .unwrap_err();
    assert!(matches!(empty_err, FabricError::BadRequest(_)));

    // 2. Submit valid request and trigger provider timeout to transition run to UNKNOWN
    fabric.providers.set_fault_for_api_key(
        "sk-openai-rec",
        SimulatedFault::Timeout {
            message: "Gateway timeout during inference".to_string(),
        },
    );

    let valid_req = RunSubmissionRequest {
        model: "gpt-4o".to_string(),
        provider: Some(ProviderKind::OpenAI),
        pool_id: None,
        required_capabilities: vec![Capability::Reasoning],
        input: vec![ChatMessage {
            role: "user".to_string(),
            content: "Compute deterministic theorem proof".to_string(),
        }],
        stream: false,
        application_id: None,
        tenant_application_id: None,
    };

    let sub1 = fabric
        .submit_run("tenant_A", None, valid_req.clone())
        .unwrap();
    let exec_err = fabric.process_next_queue_item().unwrap_err();
    assert!(matches!(
        exec_err,
        FabricError::ProviderError { timeout: true, .. }
    ));

    let unknown_run = fabric
        .ledger
        .get_run_for_tenant("tenant_A", &sub1.run_id)
        .unwrap();
    assert_eq!(unknown_run.status, RunStatus::Unknown);

    // 3. Reconcile the UNKNOWN run with recovered provider result
    let recovered = NormalizedResult {
        run_id: sub1.run_id.clone(),
        tenant_id: "tenant_A".to_string(),
        provider: ProviderKind::OpenAI,
        model: "gpt-4o".to_string(),
        shard_id: "shard_rec".to_string(),
        output_text: "Theorem QED proved successfully".to_string(),
        tool_calls: vec![],
        usage: UsageRecord {
            prompt_tokens: 15,
            completion_tokens: 30,
            total_tokens: 45,
        },
        completed_at: Utc::now(),
        application_id: None,
        tenant_application_id: None,
    };

    let reconciled = fabric
        .reconcile_unknown_run("tenant_A", &sub1.run_id, Some(recovered))
        .unwrap();
    assert_eq!(reconciled.status, RunStatus::Succeeded);

    // Clear the timeout fault so provider is healthy
    fabric.providers.clear_fault_for_api_key("sk-openai-rec");

    // 4. Submit identical request again: MUST hit JoyRide execution cache admitted during reconciliation!
    let sub2 = fabric.submit_run("tenant_A", None, valid_req).unwrap();
    assert_eq!(
        sub2.run_status,
        RunStatus::Succeeded,
        "Reconciled execution result must hit cache"
    );
    assert!(
        fabric.queue.is_empty(),
        "Cache hit must avoid worker queueing"
    );

    let metrics = fabric.efficiency_metrics();
    assert!(
        metrics.operations_avoided >= 1,
        "Cache hit must record operation avoided"
    );
    assert!(
        metrics.tokens_saved >= 45,
        "Cache hit must record tokens saved"
    );
}

// 43. Single-Flight Obsolete Leader Replacement & Late Completion Race Resilience
#[test]
fn test_43_single_flight_obsolete_leader_replacement_and_late_completion_race() {
    use galxai::core::joyride::{FlightJoinResult, SingleFlightCoordinator};
    use std::time::Duration;

    let coordinator = SingleFlightCoordinator::new();

    // 1. Leader 1 enters flight
    let join1 = coordinator.enter_or_wait_with_stale_threshold(
        "tenant_A",
        "key_competing",
        "run_leader_1",
        Duration::from_secs(5),
        Duration::from_millis(30),
    );
    let guard1 = match join1 {
        FlightJoinResult::Leader(g) => g,
        _ => panic!("Expected leader 1"),
    };

    // 2. Waiter 1 enters and waits for Leader 1
    let coord_clone = coordinator.clone();
    let waiter_1_handle = std::thread::spawn(move || {
        coord_clone.enter_or_wait_with_stale_threshold(
            "tenant_A",
            "key_competing",
            "run_waiter_1",
            Duration::from_secs(5),
            Duration::from_millis(30),
        )
    });

    std::thread::sleep(Duration::from_millis(15));
    assert_eq!(coordinator.waiters_count("tenant_A", "key_competing"), 1);

    // 3. Stale threshold (30ms) elapses while Leader 1 is slow
    std::thread::sleep(Duration::from_millis(35));

    // 4. Leader 2 enters and triggers stale eviction of Leader 1
    let join2 = coordinator.enter_or_wait_with_stale_threshold(
        "tenant_A",
        "key_competing",
        "run_leader_2",
        Duration::from_secs(5),
        Duration::from_millis(30),
    );
    let guard2 = match join2 {
        FlightJoinResult::Leader(g) => g,
        _ => panic!("Expected leader 2"),
    };

    // Waiter 1 must have been awakened with Bypass!
    let w1_res = waiter_1_handle.join().unwrap();
    assert!(matches!(w1_res, FlightJoinResult::BypassOrFailed(None)));

    // 5. Waiter 2 enters and waits for Leader 2
    let coord_clone2 = coordinator.clone();
    let waiter_2_handle = std::thread::spawn(move || {
        coord_clone2.enter_or_wait_with_stale_threshold(
            "tenant_A",
            "key_competing",
            "run_waiter_2",
            Duration::from_secs(5),
            Duration::from_millis(30),
        )
    });
    std::thread::sleep(Duration::from_millis(15));
    assert_eq!(coordinator.waiters_count("tenant_A", "key_competing"), 1);
    assert_eq!(
        coordinator.in_flight_leader("tenant_A", "key_competing"),
        Some("run_leader_2".to_string())
    );

    // 6. Obsolete Leader 1 now completes late!
    let dummy_res_1 = NormalizedResult {
        run_id: "run_leader_1".to_string(),
        tenant_id: "tenant_A".to_string(),
        provider: ProviderKind::OpenAI,
        model: "gpt-4o".to_string(),
        shard_id: "shard_1".to_string(),
        output_text: "Obsolete result from leader 1".to_string(),
        tool_calls: vec![],
        usage: UsageRecord::default(),
        completed_at: Utc::now(),
        application_id: None,
        tenant_application_id: None,
    };
    guard1.complete(&dummy_res_1);

    // CRITICAL: Leader 1's late completion MUST NOT remove Leader 2 from flights or complete Waiter 2!
    assert_eq!(
        coordinator.in_flight_leader("tenant_A", "key_competing"),
        Some("run_leader_2".to_string())
    );
    assert_eq!(coordinator.waiters_count("tenant_A", "key_competing"), 1);

    // 7. Leader 2 completes successfully with its authoritative result
    let dummy_res_2 = NormalizedResult {
        run_id: "run_leader_2".to_string(),
        tenant_id: "tenant_A".to_string(),
        provider: ProviderKind::OpenAI,
        model: "gpt-4o".to_string(),
        shard_id: "shard_2".to_string(),
        output_text: "Authoritative result from leader 2".to_string(),
        tool_calls: vec![],
        usage: UsageRecord::default(),
        completed_at: Utc::now(),
        application_id: None,
        tenant_application_id: None,
    };
    guard2.complete(&dummy_res_2);

    let w2_res = waiter_2_handle.join().unwrap();
    match w2_res {
        FlightJoinResult::WaitSuccess(res) => {
            assert_eq!(res.output_text, "Authoritative result from leader 2");
            assert_eq!(res.run_id, "run_leader_2");
        }
        _ => panic!("Expected WaitSuccess for waiter 2"),
    }

    assert_eq!(coordinator.active_flights_count(), 0);
}

// 44. Single-Flight Coordinator Shutdown & Condvar Absolute Deadlines
#[test]
fn test_44_single_flight_coordinator_shutdown_and_condvar_absolute_deadlines() {
    use galxai::core::joyride::{FlightJoinResult, SingleFlightCoordinator};
    use std::time::Duration;

    let coordinator = SingleFlightCoordinator::new();

    // 1. Leader enters flight
    let join_lead = coordinator.enter_or_wait(
        "tenant_A",
        "key_shutdown",
        "run_shutdown_leader",
        Duration::from_secs(10),
    );
    let _guard = match join_lead {
        FlightJoinResult::Leader(g) => g,
        _ => panic!("Expected leader"),
    };

    // 2. Launch 4 concurrent waiters
    let mut handles = Vec::new();
    for i in 0..4 {
        let coord_clone = coordinator.clone();
        handles.push(std::thread::spawn(move || {
            coord_clone.enter_or_wait(
                "tenant_A",
                "key_shutdown",
                &format!("run_shutdown_waiter_{i}"),
                Duration::from_secs(10),
            )
        }));
    }

    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(coordinator.waiters_count("tenant_A", "key_shutdown"), 4);

    // 3. Coordinator shutdown triggers graceful abort of all flights
    let aborted_count = coordinator.shutdown();
    assert_eq!(aborted_count, 1);

    // 4. All waiters must wake up cleanly with Bypass without hanging
    for h in handles {
        let res = h.join().unwrap();
        assert!(matches!(res, FlightJoinResult::BypassOrFailed(None)));
    }

    assert_eq!(coordinator.active_flights_count(), 0);
}

// 45. Reconciled Unknown Run Adversarial Integrity & Tenant Boundary Isolation
#[test]
fn test_45_reconciled_unknown_run_adversarial_integrity_and_tenant_isolation() {
    let fabric = build_default_fabric("test-secret-reconcile-isolation");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_adv",
            ProviderKind::OpenAI,
            "sk-openai-adv",
            2,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_adv".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Adversarial Reconcile Pool".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec!["shard_adv".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 2,
        })
        .unwrap();

    fabric.providers.set_fault_for_api_key(
        "sk-openai-adv",
        SimulatedFault::Timeout {
            message: "Provider timeout forced".to_string(),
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
                    content: "Adversarial run target".to_string(),
                }],
                stream: false,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();

    let _ = fabric.process_next_queue_item().unwrap_err();
    let run = fabric
        .ledger
        .get_run_for_tenant("tenant_A", &sub.run_id)
        .unwrap();
    assert_eq!(run.status, RunStatus::Unknown);

    // 1. Attack 1: Cross-tenant recovered result injection
    let cross_tenant_res = NormalizedResult {
        run_id: sub.run_id.clone(),
        tenant_id: "tenant_B".to_string(), // Mismatched tenant!
        provider: ProviderKind::OpenAI,
        model: "gpt-4o".to_string(),
        shard_id: "shard_adv".to_string(),
        output_text: "Malicious injection".to_string(),
        tool_calls: vec![],
        usage: UsageRecord::default(),
        completed_at: Utc::now(),
        application_id: None,
        tenant_application_id: None,
    };
    let err1 = fabric
        .reconcile_unknown_run("tenant_A", &sub.run_id, Some(cross_tenant_res))
        .unwrap_err();
    assert!(matches!(err1, FabricError::CrossTenantAccess { .. }));
    // Verify run status was rolled back to Unknown (not wedged in Reconciling)
    assert_eq!(
        fabric
            .ledger
            .get_run_for_tenant("tenant_A", &sub.run_id)
            .unwrap()
            .status,
        RunStatus::Unknown
    );

    // 2. Attack 2: Run ID spoofing
    let mismatched_run_id_res = NormalizedResult {
        run_id: "run_spoofed_999".to_string(), // Mismatched run_id!
        tenant_id: "tenant_A".to_string(),
        provider: ProviderKind::OpenAI,
        model: "gpt-4o".to_string(),
        shard_id: "shard_adv".to_string(),
        output_text: "Malicious run id".to_string(),
        tool_calls: vec![],
        usage: UsageRecord::default(),
        completed_at: Utc::now(),
        application_id: None,
        tenant_application_id: None,
    };
    let err2 = fabric
        .reconcile_unknown_run("tenant_A", &sub.run_id, Some(mismatched_run_id_res))
        .unwrap_err();
    assert!(matches!(err2, FabricError::BadRequest(_)));
    assert_eq!(
        fabric
            .ledger
            .get_run_for_tenant("tenant_A", &sub.run_id)
            .unwrap()
            .status,
        RunStatus::Unknown
    );

    // 3. Attack 3: Model spoofing
    let mismatched_model_res = NormalizedResult {
        run_id: sub.run_id.clone(),
        tenant_id: "tenant_A".to_string(),
        provider: ProviderKind::OpenAI,
        model: "claude-3-5-sonnet".to_string(), // Mismatched model!
        shard_id: "shard_adv".to_string(),
        output_text: "Malicious model".to_string(),
        tool_calls: vec![],
        usage: UsageRecord::default(),
        completed_at: Utc::now(),
        application_id: None,
        tenant_application_id: None,
    };
    let err3 = fabric
        .reconcile_unknown_run("tenant_A", &sub.run_id, Some(mismatched_model_res))
        .unwrap_err();
    assert!(matches!(err3, FabricError::BadRequest(_)));
    assert_eq!(
        fabric
            .ledger
            .get_run_for_tenant("tenant_A", &sub.run_id)
            .unwrap()
            .status,
        RunStatus::Unknown
    );

    // 4. Honest reconciliation: Valid result matching tenant, run_id, and model
    let valid_res = NormalizedResult {
        run_id: sub.run_id.clone(),
        tenant_id: "tenant_A".to_string(),
        provider: ProviderKind::OpenAI,
        model: "gpt-4o".to_string(),
        shard_id: "shard_adv".to_string(),
        output_text: "Verified reconciled response".to_string(),
        tool_calls: vec![],
        usage: UsageRecord {
            prompt_tokens: 10,
            completion_tokens: 20,
            total_tokens: 30,
        },
        completed_at: Utc::now(),
        application_id: None,
        tenant_application_id: None,
    };
    let reconciled = fabric
        .reconcile_unknown_run("tenant_A", &sub.run_id, Some(valid_res))
        .unwrap();
    assert_eq!(reconciled.status, RunStatus::Succeeded);
}
