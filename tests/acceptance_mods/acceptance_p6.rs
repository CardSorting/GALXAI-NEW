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

// 34. Secret Detection Precision & False Positive Elimination
#[test]
fn test_34_secret_detection_precision_and_false_positive_elimination() {
    use galxai::core::joyride::{
        JoyRideBudgetConfig, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability, JoyRideEngine,
        JoyRideSafetyClassification, JoyRideSetMetadata,
    };

    let engine = JoyRideEngine::new(JoyRideBudgetConfig::default());

    let make_meta = |task_id: &str| JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::HotExecution,
        scope: JoyRideCacheScope::task(task_id),
        owner_task_id: task_id.to_string(),
        ttl_ms: 60_000,
        estimated_bytes: None,
        fingerprint: format!("fp_{task_id}"),
        workspace_fingerprint: String::new(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: None,
        admission_reason: "precision_test".to_string(),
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

    // Words containing "sk-" (task-, disk-, risk-, flask-) must NOT be rejected!
    let legitimate_payloads = [
        (
            "key_task_1",
            serde_json::json!({"task-id": "task-42", "description": "Run task-based job"}),
        ),
        (
            "key_risk_mgmt",
            serde_json::json!({"analysis": "Perform risk-assessment and risk-adjusted pricing"}),
        ),
        (
            "key_disk_io",
            serde_json::json!({"metric": "disk-usage on /dev/disk-1"}),
        ),
        (
            "key_flask_api",
            serde_json::json!({"framework": "flask-app deployed on k8s"}),
        ),
    ];

    for (k, val) in &legitimate_payloads {
        let res = engine.set(k, val.clone(), make_meta("tenant_A"));
        assert!(
            res.accepted,
            "Legitimate payload with key '{k}' must be accepted, got: {}",
            res.reason
        );
    }

    // Authentic secret tokens MUST be rejected
    let secret_payloads = [
        (
            "key_sk_proj",
            serde_json::json!({"api_key": "sk-proj-abc123456789012345"}),
        ),
        (
            "key_sk_ant",
            serde_json::json!({"anthropic_key": "sk-ant-api03-abcdef1234567890"}),
        ),
        (
            "key_ghp",
            serde_json::json!({"github_token": "ghp_1234567890abcdef1234567890abcdef"}),
        ),
        (
            "key_bearer",
            serde_json::json!({"auth": "Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9"}),
        ),
        (
            "key_openai_raw",
            serde_json::json!({"token": "sk-1234567890abcdef1234567890abcdef"}),
        ),
    ];

    for (k, val) in &secret_payloads {
        let res = engine.set(k, val.clone(), make_meta("tenant_A"));
        assert!(
            !res.accepted,
            "Secret payload with key '{k}' must be rejected"
        );
        assert_eq!(res.reason, "rejected_secrets");
    }

    assert_eq!(engine.stats().rejected_unsafe_entry_count, 5);
}

// 35. Single-Flight Tool Call Bypass Allows Waiters to Execute Independently
#[test]
fn test_35_single_flight_tool_call_bypass_allows_waiters_to_execute() {
    let fabric = build_default_fabric("test-secret-flight-bypass");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_tool",
            ProviderKind::OpenAI,
            "sk-key-tool",
            4,
            vec![make_evidence("gpt-4o", &[Capability::ToolsAndCode])],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_tools".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Tools Pool".to_string(),
            required_capabilities: [Capability::ToolsAndCode].into_iter().collect(),
            supported_models: BTreeSet::new(),
            shard_ids: vec!["shard_tool".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 5,
        })
        .unwrap();

    let single_flight = &fabric.single_flight;
    let identity_key = "test_tool_call_flight_key";

    // Request 1 enters as leader
    let join_1 = single_flight.enter_or_wait(
        "tenant_A",
        identity_key,
        "run_leader",
        std::time::Duration::from_secs(5),
    );

    let leader_guard = match join_1 {
        galxai::core::joyride::FlightJoinResult::Leader(g) => g,
        _ => panic!("Expected run_leader to become leader"),
    };

    // Request 2 enters concurrently as a waiter in a background thread
    let sf_clone = single_flight.clone();
    let waiter_handle = std::thread::spawn(move || {
        sf_clone.enter_or_wait(
            "tenant_A",
            identity_key,
            "run_waiter",
            std::time::Duration::from_secs(5),
        )
    });

    // Give waiter a moment to register on the condvar
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(single_flight.waiters_count("tenant_A", identity_key), 1);

    // Leader finishes, but because result has side effects (tool calls), it signals bypass!
    single_flight.bypass("tenant_A", identity_key);
    let mut g = leader_guard;
    g.mark_completed();

    // Waiter must awaken with BypassOrFailed(None) — NOT an error or failure!
    let waiter_res = waiter_handle.join().unwrap();
    match waiter_res {
        galxai::core::joyride::FlightJoinResult::BypassOrFailed(None) => {
            // Expected: waiter is instructed to bypass and execute independently!
        }
        _ => panic!("Expected BypassOrFailed(None) for waiter"),
    }
}

// 36. Reused and Single-Flight Coalesced Runs Complete Event Stream Integrity
#[test]
fn test_36_reused_and_coalesced_runs_complete_event_stream_integrity() {
    let fabric = build_default_fabric("test-secret-events-integrity");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_s1",
            ProviderKind::OpenAI,
            "sk-key-events",
            4,
            vec![make_evidence(
                "gpt-4o",
                &[Capability::Reasoning, Capability::Streaming],
            )],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_ev".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Events Pool".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: BTreeSet::new(),
            shard_ids: vec!["shard_s1".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 5,
        })
        .unwrap();

    let submission_req = RunSubmissionRequest {
        model: "gpt-4o".to_string(),
        provider: Some(ProviderKind::OpenAI),
        pool_id: None,
        required_capabilities: vec![Capability::Reasoning],
        input: vec![ChatMessage {
            role: "user".to_string(),
            content: "Deterministic question for event integrity".to_string(),
        }],
        stream: true,
        application_id: None,
        tenant_application_id: None,
    };

    // 1. First run executes normally
    let sub1 = fabric
        .submit_run("tenant_A", None, submission_req.clone())
        .unwrap();
    let run1 = fabric.process_next_queue_item().unwrap().unwrap();
    assert_eq!(run1.status, RunStatus::Succeeded);

    let events1 = fabric
        .replay_events("tenant_A", &sub1.run_id, None)
        .unwrap();
    assert!(
        events1.len() >= 3,
        "Expected at least started, delta, completed"
    );
    assert_eq!(events1[0].event, "run.started");
    assert_eq!(events1[1].event, "response.delta");
    assert_eq!(events1.last().unwrap().event, "run.completed");

    // 2. Second run is submitted and hits the in-process JoyRide cache in submit_run!
    let sub2 = fabric
        .submit_run("tenant_A", None, submission_req.clone())
        .unwrap();
    // Cache hit delivers terminal Succeeded outcome immediately!
    assert_eq!(sub2.run_status, RunStatus::Succeeded);

    // Verify event replay from R2 for the cache-reused run: MUST have started, delta, and completed!
    let events2 = fabric
        .replay_events("tenant_A", &sub2.run_id, None)
        .unwrap();
    assert_eq!(
        events2.len(),
        3,
        "Cache-reused run must have started, delta, and completed events"
    );
    assert_eq!(events2[0].event, "run.started");
    assert_eq!(events2[1].event, "response.delta");
    assert!(events2[1].data["text"]
        .as_str()
        .unwrap()
        .contains("Normalized response to:"));
    assert_eq!(events2[2].event, "run.completed");
    assert_eq!(events2[2].data["reused_from_cache"], true);

    // Manifest must list all event segments
    let manifest2 = fabric.r2.load_manifest("tenant_A", &sub2.run_id).unwrap();
    assert_eq!(manifest2.event_segment_keys.len(), 3);
}

// 37. CAS HTTP Gateway Endpoints and Cryptographic Integrity Verification
#[tokio::test]
async fn test_37_cas_http_endpoints_and_integrity_verification() {
    let fabric = build_default_fabric("test-secret-cas-http");
    setup_tenant_a(&fabric);
    let app = build_router(fabric);

    let test_data = b"Arbitrary binary artifact for CAS storage and retrieval: 1234567890".to_vec();

    // 1. POST /v1/cas to upload blob for tenant_A
    let req_post = Request::builder()
        .method("POST")
        .uri("/v1/cas")
        .header("authorization", "Bearer token_tenant_A")
        .body(Body::from(test_data.clone()))
        .unwrap();

    let resp_post = app.clone().oneshot(req_post).await.unwrap();
    assert_eq!(resp_post.status(), StatusCode::CREATED);
    let post_body = resp_post.into_body().collect().await.unwrap().to_bytes();
    let post_json: serde_json::Value = serde_json::from_slice(&post_body).unwrap();
    let hash = post_json["hash"].as_str().unwrap();
    assert!(!hash.is_empty());
    assert_eq!(post_json["bytes"], test_data.len());

    // 2. GET /v1/cas/:hash by authorized tenant_A
    let req_get = Request::builder()
        .method("GET")
        .uri(format!("/v1/cas/{hash}"))
        .header("authorization", "Bearer token_tenant_A")
        .body(Body::empty())
        .unwrap();

    let resp_get = app.clone().oneshot(req_get).await.unwrap();
    assert_eq!(resp_get.status(), StatusCode::OK);
    let get_body = resp_get.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(get_body.as_ref(), test_data.as_slice());

    // 3. Strict tenant isolation: Tenant B CANNOT read Tenant A's CAS blob!
    let req_cross = Request::builder()
        .method("GET")
        .uri(format!("/v1/cas/{hash}"))
        .header("authorization", "Bearer token_tenant_B")
        .body(Body::empty())
        .unwrap();

    let resp_cross = app.clone().oneshot(req_cross).await.unwrap();
    assert_eq!(resp_cross.status(), StatusCode::NOT_FOUND);

    // 4. Non-existent CAS hash returns NOT_FOUND
    let req_missing = Request::builder()
        .method("GET")
        .uri("/v1/cas/0000000000000000000000000000000000000000000000000000000000000000")
        .header("authorization", "Bearer token_tenant_A")
        .body(Body::empty())
        .unwrap();

    let resp_missing = app.clone().oneshot(req_missing).await.unwrap();
    assert_eq!(resp_missing.status(), StatusCode::NOT_FOUND);
}

// 38. Automatic Pre-Execution Token Compression & Efficiency Attribution
#[test]
fn test_38_automatic_pre_execution_token_compression_and_efficiency_attribution() {
    let fabric = build_default_fabric("test-secret-token-comp");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_comp",
            ProviderKind::OpenAI,
            "sk-key-comp",
            4,
            vec![make_evidence(
                "gpt-4o",
                &[Capability::Reasoning, Capability::ToolsAndCode],
            )],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_comp".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Compression Pool".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: BTreeSet::new(),
            shard_ids: vec!["shard_comp".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 5,
        })
        .unwrap();

    // Submit a run with redundant whitespace outside code block, but exact code block indentation
    let bloated_content = "Please analyze this function:   \n\n\n\n```python\n    def calculate_total(a, b):\n        # 4 spaces indentation must be preserved\n        return a + b\n```\n\n\n   Thank you!   ";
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
                    content: bloated_content.to_string(),
                }],
                stream: true,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();

    // Verify efficiency metrics recorded compression reduction
    let metrics = fabric.efficiency_metrics();
    assert!(
        metrics.bytes_reduced_compression > 0,
        "Expected bytes_reduced_compression to be attributed"
    );
    assert!(
        metrics.tokens_estimated_saved > 0,
        "Expected tokens_estimated_saved to be attributed"
    );

    // Execute run
    let settled = fabric.process_next_queue_item().unwrap().unwrap();
    assert_eq!(settled.status, RunStatus::Succeeded);

    // Verify stored input in R2 has preserved code block indentation verbatim
    let stored_input = fabric.r2.load_input("tenant_A", &sub.run_id).unwrap();
    let stored_text = &stored_input[0].content;
    assert!(
        stored_text.contains("    def calculate_total(a, b):"),
        "Code indentation must be verbatim"
    );
    assert!(stored_text.contains("        # 4 spaces indentation must be preserved"));
    assert!(
        !stored_text.contains("   \n\n\n\n"),
        "Redundant blank lines outside code block must be cleaned"
    );

    // Semantic reuse check: Submit identical request but with slightly different whitespace outside code block
    let slightly_different_whitespace = "Please analyze this function: \n\n```python\n    def calculate_total(a, b):\n        # 4 spaces indentation must be preserved\n        return a + b\n```\n\nThank you!";
    let sub2 = fabric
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
                    content: slightly_different_whitespace.to_string(),
                }],
                stream: true,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();

    // Because normalized text is identical, JoyRide execution cache hits!
    assert_eq!(
        sub2.run_status,
        RunStatus::Succeeded,
        "Normalized request must hit execution cache"
    );

    let post_metrics = fabric.efficiency_metrics();
    assert!(
        post_metrics.operations_avoided >= 1,
        "Cache reuse operation avoided must be incremented"
    );
}

// 39. End-to-End Concurrent Single-Flight Tool-Call Bypass & Independent Execution Under Pool Limits
#[test]
fn test_39_concurrent_single_flight_tool_call_bypass_under_pool_limits() {
    let fabric = build_default_fabric("test-secret-sf-tool-pool");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_tc",
            ProviderKind::OpenAI,
            "sk-tool-concurrent",
            2,
            vec![make_evidence(
                "gpt-4o",
                &[Capability::Reasoning, Capability::ToolsAndCode],
            )],
            HashMap::new(),
        )
        .unwrap();

    let pool = fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_tc".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Tool Concurrent Pool".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: BTreeSet::new(),
            shard_ids: vec!["shard_tc".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 2,
        })
        .unwrap();

    // Configure provider adapter to produce side-effecting tool calls for this key
    fabric.providers.set_tool_calls_for_api_key(
        "sk-tool-concurrent",
        vec![serde_json::json!({
            "tool": "modify_inventory_record",
            "parameters": { "sku": "ITEM-99", "quantity": 5 }
        })],
    );

    let request = RunSubmissionRequest {
        model: "gpt-4o".to_string(),
        provider: Some(ProviderKind::OpenAI),
        pool_id: Some("pool_tc".to_string()),
        required_capabilities: vec![Capability::Reasoning],
        input: vec![ChatMessage {
            role: "user".to_string(),
            content: "Execute database mutation tool".to_string(),
        }],
        stream: true,
        application_id: None,
        tenant_application_id: None,
    };

    // 1. Submit Run 1 and Run 2 into queue (occupies both pool reservation slots)
    let sub1 = fabric
        .submit_run("tenant_A", None, request.clone())
        .unwrap();
    let sub2 = fabric
        .submit_run("tenant_A", None, request.clone())
        .unwrap();
    assert_eq!(fabric.queue.len(), 2);
    assert_eq!(pool.active_lease_count(), 2);

    // 2. 3rd concurrent submission while capacity is exhausted must fail with NoAvailableCapacity
    let err3 = fabric
        .submit_run("tenant_A", None, request.clone())
        .unwrap_err();
    assert!(matches!(err3, FabricError::NoAvailableCapacity { .. }));

    // 3. Concurrently process Run 1 and Run 2
    let fabric_clone = fabric.clone();
    let h1 = std::thread::spawn(move || fabric_clone.process_next_queue_item().unwrap().unwrap());

    let fabric_clone2 = fabric.clone();
    let h2 = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(15));
        fabric_clone2.process_next_queue_item().unwrap().unwrap()
    });

    let res1 = h1.join().unwrap();
    let res2 = h2.join().unwrap();

    assert_eq!(res1.status, RunStatus::Succeeded);
    assert_eq!(res2.status, RunStatus::Succeeded);

    // 4. Verify tool calls were present in both executions
    let _manifest1 = fabric.r2.load_manifest("tenant_A", &sub1.run_id).unwrap();
    let _manifest2 = fabric.r2.load_manifest("tenant_A", &sub2.run_id).unwrap();
    let result1 = fabric.r2.load_result("tenant_A", &sub1.run_id).unwrap();
    let result2 = fabric.r2.load_result("tenant_A", &sub2.run_id).unwrap();
    assert_eq!(result1.tool_calls.len(), 1);
    assert_eq!(result2.tool_calls.len(), 1);

    // 5. Events must contain response.tool_call
    let events1 = fabric
        .replay_events("tenant_A", &sub1.run_id, None)
        .unwrap();
    assert!(events1.iter().any(|e| e.event == "response.tool_call"));

    // 6. Because result contained tool calls, it was NOT cached in JoyRide (fail-closed)
    let metrics = fabric.efficiency_metrics();
    assert_eq!(
        metrics.operations_avoided, 0,
        "Tool calls must not be reused"
    );
    assert_eq!(
        metrics.operations_executed, 2,
        "Both runs must execute independently"
    );

    // 7. Pool leases must be fully released back to 0
    assert_eq!(pool.active_lease_count(), 0);

    // 8. 3rd submission now succeeds because capacity was restored
    let sub3 = fabric.submit_run("tenant_A", None, request).unwrap();
    assert_eq!(sub3.run_status, RunStatus::Dispatched);
}

// 40. CAS HTTP Gateway Integrity Validation, Headers, Normalization & Bad Request Rejection
#[tokio::test]
async fn test_40_cas_http_gateway_integrity_validation_and_bad_request_rejection() {
    let fabric = build_default_fabric("test-secret-cas-v2");
    setup_tenant_a(&fabric);
    let app = build_router(fabric);

    let test_bytes = b"Cryptographic content for integrity validation: 987654321".to_vec();
    let correct_hash = galxai::plumbing::crypto::sha256_hex(&test_bytes);
    let bad_hash = "1111111111111111111111111111111111111111111111111111111111111111";

    // 1. Upload with matching x-content-sha256 header -> 201 Created
    let req_ok = Request::builder()
        .method("POST")
        .uri("/v1/cas")
        .header("authorization", "Bearer token_tenant_A")
        .header("x-content-sha256", &correct_hash)
        .body(Body::from(test_bytes.clone()))
        .unwrap();

    let resp_ok = app.clone().oneshot(req_ok).await.unwrap();
    assert_eq!(resp_ok.status(), StatusCode::CREATED);

    // 2. Upload with mismatched x-content-sha256 header -> 400 Bad Request
    let req_mismatch = Request::builder()
        .method("POST")
        .uri("/v1/cas")
        .header("authorization", "Bearer token_tenant_A")
        .header("x-content-sha256", bad_hash)
        .body(Body::from(test_bytes.clone()))
        .unwrap();

    let resp_mismatch = app.clone().oneshot(req_mismatch).await.unwrap();
    assert_eq!(resp_mismatch.status(), StatusCode::BAD_REQUEST);

    // 3. Upload with malformed x-content-sha256 header (not 64 hex chars) -> 400 Bad Request
    let req_malformed_header = Request::builder()
        .method("POST")
        .uri("/v1/cas")
        .header("authorization", "Bearer token_tenant_A")
        .header("x-content-sha256", "not-a-valid-sha256-hash")
        .body(Body::from(test_bytes.clone()))
        .unwrap();

    let resp_malformed_header = app.clone().oneshot(req_malformed_header).await.unwrap();
    assert_eq!(resp_malformed_header.status(), StatusCode::BAD_REQUEST);

    // 4. Upload with digest header format: "sha-256=<hash>"
    let req_digest = Request::builder()
        .method("POST")
        .uri("/v1/cas")
        .header("authorization", "Bearer token_tenant_A")
        .header("digest", format!("sha-256={correct_hash}"))
        .body(Body::from(test_bytes.clone()))
        .unwrap();

    let resp_digest = app.clone().oneshot(req_digest).await.unwrap();
    assert_eq!(resp_digest.status(), StatusCode::CREATED);

    // 5. GET with uppercase hash normalizes and returns 200 OK + x-content-sha256 header
    let upper_hash = correct_hash.to_ascii_uppercase();
    let req_get_upper = Request::builder()
        .method("GET")
        .uri(format!("/v1/cas/{upper_hash}"))
        .header("authorization", "Bearer token_tenant_A")
        .body(Body::empty())
        .unwrap();

    let resp_get_upper = app.clone().oneshot(req_get_upper).await.unwrap();
    assert_eq!(resp_get_upper.status(), StatusCode::OK);
    assert_eq!(
        resp_get_upper.headers().get("x-content-sha256").unwrap(),
        correct_hash.as_str()
    );

    // 6. GET with malformed hash -> 400 Bad Request
    let req_get_malformed = Request::builder()
        .method("GET")
        .uri("/v1/cas/bad-hash-xyz-not-hex")
        .header("authorization", "Bearer token_tenant_A")
        .body(Body::empty())
        .unwrap();

    let resp_get_malformed = app.clone().oneshot(req_get_malformed).await.unwrap();
    assert_eq!(resp_get_malformed.status(), StatusCode::BAD_REQUEST);
}

// 41. Single-Flight Dropped Leader Failover Resilience & Stale Eviction Awakening
#[test]
fn test_41_single_flight_dropped_leader_failover_and_stale_eviction() {
    use galxai::core::joyride::{FlightJoinResult, SingleFlightCoordinator};
    use std::time::Duration;

    let coordinator = SingleFlightCoordinator::new();

    // 1. Leader enters flight
    let join1 = coordinator.enter_or_wait(
        "tenant_A",
        "key_dropped_leader",
        "run_lead",
        Duration::from_secs(5),
    );
    let leader_guard = match join1 {
        FlightJoinResult::Leader(g) => g,
        _ => panic!("Expected leader"),
    };

    // 2. Waiter enters concurrently
    let coord_clone = coordinator.clone();
    let waiter_handle = std::thread::spawn(move || {
        coord_clone.enter_or_wait(
            "tenant_A",
            "key_dropped_leader",
            "run_waiter",
            Duration::from_secs(5),
        )
    });

    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(
        coordinator.waiters_count("tenant_A", "key_dropped_leader"),
        1
    );

    // 3. Leader drops unexpectedly (e.g. panic or cancellation) without calling complete or fail
    drop(leader_guard);

    // 4. Waiter MUST awaken with BypassOrFailed(None) — NOT an error or panic!
    let waiter_result = waiter_handle.join().unwrap();
    match waiter_result {
        FlightJoinResult::BypassOrFailed(None) => {
            // Expected: waiter is cleanly signaled to bypass and execute independently!
        }
        other => panic!(
            "Expected BypassOrFailed(None) on leader drop, got: {:?}",
            std::mem::discriminant(&other)
        ),
    }

    // 5. Active flight is cleaned up
    assert_eq!(coordinator.active_flights_count(), 0);
}
