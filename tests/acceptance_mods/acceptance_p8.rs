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

// 46. JoyRide Complete 11-Point Validation Suite (Independent & Combinatorial)
#[test]
fn test_46_joyride_complete_11_point_validation_suite() {
    use galxai::core::joyride::{
        JoyRideBudgetConfig, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability, JoyRideEngine,
        JoyRideSafetyClassification, JoyRideSetMetadata, JoyRideValidationFingerprint,
    };
    use std::collections::BTreeMap;

    let engine = JoyRideEngine::new(JoyRideBudgetConfig::default());

    let mut base_files = BTreeMap::new();
    base_files.insert("src/lib.rs".to_string(), "hash_abc123".to_string());
    base_files.insert("Cargo.lock".to_string(), "hash_lock999".to_string());

    let meta = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::HotExecution,
        scope: JoyRideCacheScope::task("tenant_11"),
        owner_task_id: "tenant_11".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: None,
        fingerprint: "fp_orig".to_string(),
        workspace_fingerprint: "ws_fp_v1".to_string(),
        approval_boundary_id: "approval_tier_2".to_string(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: None,
        admission_reason: "11_point_test".to_string(),
        safety_classification: JoyRideSafetyClassification::Workspace,
        generation: 42,
        dependency_fingerprint: Some("dep_fp_1".to_string()),
        lockfile_fingerprint: Some("lock_fp_1".to_string()),
        git_head: Some("git_rev_commit_a".to_string()),
        environment_fingerprint: Some("env_fp_prod".to_string()),
        runtime_version: Some("rustc-1.84".to_string()),
        tool_version: Some("tool_v2".to_string()),
        relevant_file_hashes: Some(base_files.clone()),
    };

    let set_res = engine.set(
        "key_11_point",
        serde_json::json!({ "result": "valid" }),
        meta.clone(),
    );
    assert!(set_res.accepted);

    // Baseline: Query without validation -> Hit
    assert!(engine
        .get_for_tenant("tenant_11", "key_11_point", None)
        .is_some());

    // 1. Test every single validation point independently with a DRIFT value (must fail):
    let check_drift = |vf: JoyRideValidationFingerprint, name: &str| {
        assert!(
            engine
                .get_for_tenant("tenant_11", "key_11_point", Some(&vf))
                .is_none(),
            "Drift on {name} must cause cache miss"
        );
        let exp = engine.explain_for_tenant("key_11_point", Some(&vf), Some("tenant_11"));
        assert_eq!(
            exp.validity,
            galxai::core::joyride::JoyRideValidity::Stale,
            "Drift on {name} must mark validity as Stale"
        );
    };

    // Point 1: workspace_fingerprint drift
    check_drift(
        JoyRideValidationFingerprint {
            workspace_fingerprint: Some("ws_fp_MODIFIED".to_string()),
            fingerprint: None,
            approval_boundary_id: None,
            generation: None,
            dependency_fingerprint: None,
            lockfile_fingerprint: None,
            git_head: None,
            environment_fingerprint: None,
            runtime_version: None,
            tool_version: None,
            relevant_file_hashes: None,
        },
        "workspace_fingerprint",
    );

    // Point 2: fingerprint drift
    check_drift(
        JoyRideValidationFingerprint {
            workspace_fingerprint: None,
            fingerprint: Some("fp_MODIFIED".to_string()),
            approval_boundary_id: None,
            generation: None,
            dependency_fingerprint: None,
            lockfile_fingerprint: None,
            git_head: None,
            environment_fingerprint: None,
            runtime_version: None,
            tool_version: None,
            relevant_file_hashes: None,
        },
        "fingerprint",
    );

    // Point 3: approval_boundary_id drift
    check_drift(
        JoyRideValidationFingerprint {
            workspace_fingerprint: None,
            fingerprint: None,
            approval_boundary_id: Some("approval_tier_MODIFIED".to_string()),
            generation: None,
            dependency_fingerprint: None,
            lockfile_fingerprint: None,
            git_head: None,
            environment_fingerprint: None,
            runtime_version: None,
            tool_version: None,
            relevant_file_hashes: None,
        },
        "approval_boundary_id",
    );

    // Point 4: generation drift
    check_drift(
        JoyRideValidationFingerprint {
            workspace_fingerprint: None,
            fingerprint: None,
            approval_boundary_id: None,
            generation: Some(999),
            dependency_fingerprint: None,
            lockfile_fingerprint: None,
            git_head: None,
            environment_fingerprint: None,
            runtime_version: None,
            tool_version: None,
            relevant_file_hashes: None,
        },
        "generation",
    );

    // Point 5: dependency_fingerprint drift
    check_drift(
        JoyRideValidationFingerprint {
            workspace_fingerprint: None,
            fingerprint: None,
            approval_boundary_id: None,
            generation: None,
            dependency_fingerprint: Some("dep_MODIFIED".to_string()),
            lockfile_fingerprint: None,
            git_head: None,
            environment_fingerprint: None,
            runtime_version: None,
            tool_version: None,
            relevant_file_hashes: None,
        },
        "dependency_fingerprint",
    );

    // Point 6: lockfile_fingerprint drift
    check_drift(
        JoyRideValidationFingerprint {
            workspace_fingerprint: None,
            fingerprint: None,
            approval_boundary_id: None,
            generation: None,
            dependency_fingerprint: None,
            lockfile_fingerprint: Some("lock_MODIFIED".to_string()),
            git_head: None,
            environment_fingerprint: None,
            runtime_version: None,
            tool_version: None,
            relevant_file_hashes: None,
        },
        "lockfile_fingerprint",
    );

    // Point 7: git_head drift
    check_drift(
        JoyRideValidationFingerprint {
            workspace_fingerprint: None,
            fingerprint: None,
            approval_boundary_id: None,
            generation: None,
            dependency_fingerprint: None,
            lockfile_fingerprint: None,
            git_head: Some("git_rev_MODIFIED".to_string()),
            environment_fingerprint: None,
            runtime_version: None,
            tool_version: None,
            relevant_file_hashes: None,
        },
        "git_head",
    );

    // Point 8: environment_fingerprint drift
    check_drift(
        JoyRideValidationFingerprint {
            workspace_fingerprint: None,
            fingerprint: None,
            approval_boundary_id: None,
            generation: None,
            dependency_fingerprint: None,
            lockfile_fingerprint: None,
            git_head: None,
            environment_fingerprint: Some("env_MODIFIED".to_string()),
            runtime_version: None,
            tool_version: None,
            relevant_file_hashes: None,
        },
        "environment_fingerprint",
    );

    // Point 9: runtime_version drift
    check_drift(
        JoyRideValidationFingerprint {
            workspace_fingerprint: None,
            fingerprint: None,
            approval_boundary_id: None,
            generation: None,
            dependency_fingerprint: None,
            lockfile_fingerprint: None,
            git_head: None,
            environment_fingerprint: None,
            runtime_version: Some("rustc-1.85".to_string()),
            tool_version: None,
            relevant_file_hashes: None,
        },
        "runtime_version",
    );

    // Point 10: tool_version drift
    check_drift(
        JoyRideValidationFingerprint {
            workspace_fingerprint: None,
            fingerprint: None,
            approval_boundary_id: None,
            generation: None,
            dependency_fingerprint: None,
            lockfile_fingerprint: None,
            git_head: None,
            environment_fingerprint: None,
            runtime_version: None,
            tool_version: Some("tool_v3".to_string()),
            relevant_file_hashes: None,
        },
        "tool_version",
    );

    // Point 11: relevant_file_hashes drift
    let mut modified_files = base_files.clone();
    modified_files.insert("src/lib.rs".to_string(), "hash_MODIFIED".to_string());
    check_drift(
        JoyRideValidationFingerprint {
            workspace_fingerprint: None,
            fingerprint: None,
            approval_boundary_id: None,
            generation: None,
            dependency_fingerprint: None,
            lockfile_fingerprint: None,
            git_head: None,
            environment_fingerprint: None,
            runtime_version: None,
            tool_version: None,
            relevant_file_hashes: Some(modified_files),
        },
        "relevant_file_hashes",
    );

    // Reset entry to valid state
    let _ = engine.set(
        "key_11_point_combo",
        serde_json::json!({ "result": "combo" }),
        meta,
    );

    // Combinatorial verification: all 11 points matching simultaneously -> Valid HIT!
    let matching_combo = JoyRideValidationFingerprint {
        workspace_fingerprint: Some("ws_fp_v1".to_string()),
        fingerprint: Some("fp_orig".to_string()),
        approval_boundary_id: Some("approval_tier_2".to_string()),
        generation: Some(42),
        dependency_fingerprint: Some("dep_fp_1".to_string()),
        lockfile_fingerprint: Some("lock_fp_1".to_string()),
        git_head: Some("git_rev_commit_a".to_string()),
        environment_fingerprint: Some("env_fp_prod".to_string()),
        runtime_version: Some("rustc-1.84".to_string()),
        tool_version: Some("tool_v2".to_string()),
        relevant_file_hashes: Some(base_files),
    };

    assert!(engine
        .get_for_tenant("tenant_11", "key_11_point_combo", Some(&matching_combo))
        .is_some());
    let exp_combo = engine.explain_for_tenant(
        "key_11_point_combo",
        Some(&matching_combo),
        Some("tenant_11"),
    );
    assert_eq!(
        exp_combo.validity,
        galxai::core::joyride::JoyRideValidity::Valid
    );
}

// 47. JoyRide Panic-Resilience on Cleanup Handler Failure & Budget Pressure
#[test]
fn test_47_joyride_panic_resilience_and_memory_pressure_accounting() {
    use galxai::core::joyride::{
        JoyRideBudgetConfig, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability, JoyRideEngine,
        JoyRideSafetyClassification, JoyRideSetMetadata,
    };
    use std::sync::Arc;

    let budget = JoyRideBudgetConfig {
        max_total_bytes: 2000,
        max_entry_bytes: 1000,
        ..Default::default()
    };

    let engine = JoyRideEngine::new(budget);

    // 1. Entry with panicking cleanup handler
    let panicking_handler = Arc::new(|_entry: &_| {
        panic!("deliberate cleanup handler panic for fault injection");
    });

    let meta = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::HotExecution,
        scope: JoyRideCacheScope::task("tenant_panic"),
        owner_task_id: "tenant_panic".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(300),
        fingerprint: "fp_panic".to_string(),
        workspace_fingerprint: String::new(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: Some(panicking_handler),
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

    let set1 = engine.set("key_panic", serde_json::json!({ "v": 1 }), meta.clone());
    assert!(set1.accepted);

    // 2. Overwrite the entry (triggers remove_and_cleanup and executes the panicking handler)
    // MUST NOT unwind or poison the cache mutex!
    let set2 = engine.set("key_panic", serde_json::json!({ "v": 2 }), meta);
    assert!(set2.accepted);

    // 3. Verify cache is fully operational and unpoisoned
    let val = engine.get_for_tenant("tenant_panic", "key_panic", None);
    assert_eq!(val, Some(serde_json::json!({ "v": 2 })));

    // 4. Test oversized entry rejection
    let oversized_meta = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::HotExecution,
        scope: JoyRideCacheScope::task("tenant_panic"),
        owner_task_id: "tenant_panic".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(5000),
        fingerprint: "fp_oversized".to_string(),
        workspace_fingerprint: String::new(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: None,
        admission_reason: "oversized_test".to_string(),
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
    let set_oversized = engine.set(
        "key_oversized",
        serde_json::json!({ "huge": true }),
        oversized_meta,
    );
    assert!(!set_oversized.accepted);
    assert_eq!(set_oversized.reason, "rejected_oversize");
}

// 48. CAS Adversarial Suite: Empty Payloads, Conflicting Headers & Deduplication
#[tokio::test]
async fn test_48_cas_adversarial_suite_empty_payloads_conflicting_headers_and_deduplication() {
    let fabric = build_default_fabric("test-secret-cas-adv");
    setup_tenant_a(&fabric);
    let app = build_router(fabric.clone());

    // 1. Upload empty CAS payload -> 201 Created with valid SHA-256 (e3b0c442...)
    let empty_hash = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    let req_empty = Request::builder()
        .method("POST")
        .uri("/v1/cas")
        .header("authorization", "Bearer token_tenant_A")
        .body(Body::empty())
        .unwrap();
    let resp_empty = app.clone().oneshot(req_empty).await.unwrap();
    assert_eq!(resp_empty.status(), StatusCode::CREATED);
    let body_bytes = resp_empty.into_body().collect().await.unwrap().to_bytes();
    let json_empty: serde_json::Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(json_empty["hash"], empty_hash);

    // 2. GET empty CAS payload -> 200 OK
    let req_get_empty = Request::builder()
        .method("GET")
        .uri(format!("/v1/cas/{empty_hash}"))
        .header("authorization", "Bearer token_tenant_A")
        .body(Body::empty())
        .unwrap();
    let resp_get_empty = app.clone().oneshot(req_get_empty).await.unwrap();
    assert_eq!(resp_get_empty.status(), StatusCode::OK);

    // 3. Upload with conflicting digest headers -> 400 Bad Request ("conflicting CAS digest headers")
    let test_bytes = b"Sample payload for conflicting headers test".to_vec();
    let req_conflicting = Request::builder()
        .method("POST")
        .uri("/v1/cas")
        .header("authorization", "Bearer token_tenant_A")
        .header(
            "x-content-sha256",
            "1111111111111111111111111111111111111111111111111111111111111111",
        )
        .header(
            "digest",
            "sha-256=2222222222222222222222222222222222222222222222222222222222222222",
        )
        .body(Body::from(test_bytes.clone()))
        .unwrap();
    let resp_conflicting = app.clone().oneshot(req_conflicting).await.unwrap();
    assert_eq!(resp_conflicting.status(), StatusCode::BAD_REQUEST);

    // 4. Upload with RFC 3230 comma-separated multiple digest algorithms -> 201 Created
    let actual_hash = galxai::plumbing::crypto::sha256_hex(&test_bytes);
    let req_multi_algo = Request::builder()
        .method("POST")
        .uri("/v1/cas")
        .header("authorization", "Bearer token_tenant_A")
        .header(
            "digest",
            format!("id-sha-256=ignored, sha-256={actual_hash}"),
        )
        .body(Body::from(test_bytes.clone()))
        .unwrap();
    let resp_multi = app.clone().oneshot(req_multi_algo).await.unwrap();
    assert_eq!(resp_multi.status(), StatusCode::CREATED);

    // 5. Upload with mismatched digest -> 400 Bad Request AND unverified bytes NOT stored in R2
    let bad_payload = b"Payload that should not be stored".to_vec();
    let bad_payload_hash = galxai::plumbing::crypto::sha256_hex(&bad_payload);
    let req_mismatch = Request::builder()
        .method("POST")
        .uri("/v1/cas")
        .header("authorization", "Bearer token_tenant_A")
        .header(
            "x-content-sha256",
            "3333333333333333333333333333333333333333333333333333333333333333",
        )
        .body(Body::from(bad_payload))
        .unwrap();
    let resp_mismatch = app.clone().oneshot(req_mismatch).await.unwrap();
    assert_eq!(resp_mismatch.status(), StatusCode::BAD_REQUEST);
    assert!(!fabric.r2.cas_blob_exists("tenant_A", &bad_payload_hash));

    // 6. Test delete_cas_blob
    let del_ok = fabric.r2.delete_cas_blob("tenant_A", &actual_hash).unwrap();
    assert!(del_ok);
    assert!(!fabric.r2.cas_blob_exists("tenant_A", &actual_hash));
}

// 49. Cross-Tenant Security & Indistinguishable Probing
#[tokio::test]
async fn test_49_cross_tenant_security_and_indistinguishable_probing() {
    let fabric = build_default_fabric("test-secret-tenant-sec");
    setup_tenant_a(&fabric);
    let app = build_router(fabric.clone());

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_sec_A",
            ProviderKind::OpenAI,
            "sk-openai-secret-a",
            2,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_sec_a".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Pool Sec A".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec!["shard_sec_A".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 2,
        })
        .unwrap();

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
                    content: "Secret Tenant A payload".to_string(),
                }],
                stream: false,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();

    let secret_bytes = b"Top secret Tenant A blob".to_vec();
    let (_, secret_hash) = fabric.r2.put_cas_blob("tenant_A", secret_bytes);

    // 1. Tenant B probes Tenant A's run -> 403 Forbidden
    let req_run = Request::builder()
        .method("GET")
        .uri(format!("/v1/runs/{}", sub.run_id))
        .header("authorization", "Bearer token_tenant_B")
        .body(Body::empty())
        .unwrap();
    let resp_run = app.clone().oneshot(req_run).await.unwrap();
    assert_eq!(resp_run.status(), StatusCode::FORBIDDEN);

    // 2. Tenant B probes Tenant A's CAS blob -> 404 Not Found (indistinguishable from nonexistent blob)
    let req_cas = Request::builder()
        .method("GET")
        .uri(format!("/v1/cas/{secret_hash}"))
        .header("authorization", "Bearer token_tenant_B")
        .body(Body::empty())
        .unwrap();
    let resp_cas = app.clone().oneshot(req_cas).await.unwrap();
    assert_eq!(resp_cas.status(), StatusCode::NOT_FOUND);

    // 3. Tenant B probes a completely nonexistent CAS hash -> 404 Not Found
    let fake_hash = "4444444444444444444444444444444444444444444444444444444444444444";
    let req_cas_fake = Request::builder()
        .method("GET")
        .uri(format!("/v1/cas/{fake_hash}"))
        .header("authorization", "Bearer token_tenant_B")
        .body(Body::empty())
        .unwrap();
    let resp_cas_fake = app.clone().oneshot(req_cas_fake).await.unwrap();
    assert_eq!(resp_cas_fake.status(), StatusCode::NOT_FOUND);

    // 4. Tenant B probes explain for Tenant A's key -> returns validity: missing, exists: false
    let exp_req = Request::builder()
        .method("GET")
        .uri("/v1/cache/explain/some_tenant_a_key")
        .header("authorization", "Bearer token_tenant_B")
        .body(Body::empty())
        .unwrap();
    let exp_resp = app.oneshot(exp_req).await.unwrap();
    let body_bytes = exp_resp.into_body().collect().await.unwrap().to_bytes();
    let exp_json: serde_json::Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(exp_json["exists"], false);
    assert_eq!(exp_json["validity"], "missing");
}

// 50. Empirical Infrastructure Economics & Comparative Efficiency Benchmark
#[test]
fn test_50_empirical_infrastructure_economics_and_efficiency_benchmark() {
    let fabric = build_default_fabric("test-secret-benchmark");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_bench",
            ProviderKind::OpenAI,
            "sk-openai-bench",
            10,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_bench".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Benchmark Pool".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec!["shard_bench".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 10,
        })
        .unwrap();

    let prompt = vec![ChatMessage {
        role: "user".to_string(),
        content: "Empirical benchmark prompt for infrastructure efficiency attribution".to_string(),
    }];

    // 1. Initial execution (Cache Miss & Cold Start)
    let _sub1 = fabric
        .submit_run(
            "tenant_A",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: None,
                required_capabilities: vec![Capability::Reasoning],
                input: prompt.clone(),
                stream: false,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();
    let executed_run = fabric.process_next_queue_item().unwrap().unwrap();
    assert_eq!(executed_run.status, RunStatus::Succeeded);

    // Baseline metrics after 1 execution
    let m1 = fabric.efficiency_metrics();
    assert_eq!(m1.operations_executed, 1);
    assert_eq!(m1.operations_avoided, 0);

    // 2. High-volume repeat requests (JoyRide In-Process Execution Cache Hits)
    let repeat_count = 10;
    for _ in 0..repeat_count {
        let sub = fabric
            .submit_run(
                "tenant_A",
                None,
                RunSubmissionRequest {
                    model: "gpt-4o".to_string(),
                    provider: Some(ProviderKind::OpenAI),
                    pool_id: None,
                    required_capabilities: vec![Capability::Reasoning],
                    input: prompt.clone(),
                    stream: false,
                    application_id: None,
                    tenant_application_id: None,
                },
            )
            .unwrap();
        assert_eq!(sub.run_status, RunStatus::Succeeded);
    }

    // 3. Verify Empirical Infrastructure Efficiency Attribution
    let m2 = fabric.efficiency_metrics();
    assert_eq!(
        m2.operations_executed, 1,
        "Only 1 external provider call should occur"
    );
    assert_eq!(
        m2.operations_avoided, repeat_count,
        "All 10 repeat operations avoided"
    );
    assert!(
        m2.bytes_served_from_memory > 0,
        "Bytes served from memory must be accounted"
    );
    assert!(
        m2.bytes_avoided_through_reuse > 0,
        "External transfer bytes avoided"
    );
    assert!(m2.tokens_saved > 0, "Tokens saved must be accumulated");
    assert!(
        m2.estimated_cost_cents_avoided > 0.0,
        "Cost saved must be calculated"
    );
    assert!(
        m2.measured_latency_avoided_ms >= repeat_count * 250,
        "Latency avoided must be attributed"
    );
}
