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

// 19. JoyRide Execution Cache Engine: Budget pressure, priority-ranked LRU eviction,
// secret rejection, and invalidation semantics.
#[test]
fn test_19_joyride_engine_budget_pressure_lru_and_invalidation() {
    use galxai::core::joyride::{
        JoyRideBudgetConfig, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability, JoyRideEngine,
        JoyRideInvalidateTarget, JoyRideSafetyClassification, JoyRideSetMetadata,
        JoyRideValidationFingerprint,
    };
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let budget = JoyRideBudgetConfig {
        max_total_bytes: 1000, // Small budget for testing eviction
        max_entry_bytes: 400,
        ..Default::default()
    };

    let engine = JoyRideEngine::new(budget);

    // 1. Admission Control: Reject sensitive secrets
    let secret_meta = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::HotExecution,
        scope: JoyRideCacheScope::task("task_secret"),
        owner_task_id: "tenant_A".to_string(),
        ttl_ms: 10_000,
        estimated_bytes: None,
        fingerprint: "fp_secret".to_string(),
        workspace_fingerprint: String::new(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: None,
        admission_reason: "test".to_string(),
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
        "joyride:hot:secret",
        serde_json::json!({ "api_key": "sk-1234567890abcdef123456" }),
        secret_meta.clone(),
    );
    assert!(!res.accepted);
    assert_eq!(res.reason, "rejected_secrets");

    // 2. Admission Control: Reject Unsafe classification
    let mut unsafe_meta = secret_meta.clone();
    unsafe_meta.safety_classification = JoyRideSafetyClassification::Unsafe;
    let res_unsafe = engine.set(
        "joyride:hot:unsafe",
        serde_json::json!({ "safe_key": "value" }),
        unsafe_meta,
    );
    assert!(!res_unsafe.accepted);
    assert_eq!(res_unsafe.reason, "rejected_unsafe");

    // 3. Admission Control: Reject Oversized entry
    let mut oversize_meta = secret_meta.clone();
    oversize_meta.estimated_bytes = Some(500); // exceeds max_entry_bytes = 400
    let res_oversize = engine.set(
        "joyride:hot:oversize",
        serde_json::json!({ "data": "small" }),
        oversize_meta,
    );
    assert!(!res_oversize.accepted);
    assert_eq!(res_oversize.reason, "rejected_oversize");

    // 4. Memory pressure priority LRU eviction:
    // Insert HotExecution (rank 0, evicted first) and WorkspaceIndex (rank 4, evicted last)
    let cleaned_up = Arc::new(AtomicBool::new(false));
    let cleaned_up_clone = cleaned_up.clone();

    let hot_meta = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::HotExecution,
        scope: JoyRideCacheScope::task("task_hot"),
        owner_task_id: "tenant_A".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(300),
        fingerprint: "fp_hot".to_string(),
        workspace_fingerprint: "ws_1".to_string(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: Some(Arc::new(move |_| {
            cleaned_up_clone.store(true, Ordering::SeqCst);
        })),
        admission_reason: "hot_test".to_string(),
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
            .set("joyride:hot:1", serde_json::json!({ "k": 1 }), hot_meta)
            .accepted
    );

    let ws_meta = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::WorkspaceIndex,
        scope: JoyRideCacheScope::workspace("ws_1"),
        owner_task_id: "tenant_A".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(350),
        fingerprint: "fp_ws".to_string(),
        workspace_fingerprint: "ws_1".to_string(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: None,
        admission_reason: "ws_test".to_string(),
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
            .set("joyride:ws:1", serde_json::json!({ "k": 2 }), ws_meta)
            .accepted
    );

    // Now insert a third entry that triggers memory budget pressure (> 1000 total)
    let verify_meta = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::Verification,
        scope: JoyRideCacheScope::verification("v_1"),
        owner_task_id: "tenant_A".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(400),
        fingerprint: "fp_v".to_string(),
        workspace_fingerprint: "ws_1".to_string(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: None,
        admission_reason: "verify_test".to_string(),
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
            .set(
                "joyride:verify:1",
                serde_json::json!({ "k": 3 }),
                verify_meta
            )
            .accepted
    );

    // HotExecution (rank 0) should have been evicted to make room, triggering cleanup handler!
    assert!(cleaned_up.load(Ordering::SeqCst));
    assert!(engine.get("joyride:hot:1", None).is_none());
    // WorkspaceIndex (rank 4) and Verification (rank 3) remain!
    assert!(engine.get("joyride:ws:1", None).is_some());
    assert!(engine.get("joyride:verify:1", None).is_some());

    // 5. 11-point fingerprint validation (workspace fingerprint drift marks stale)
    let vf_mismatch = JoyRideValidationFingerprint {
        workspace_fingerprint: Some("ws_different_hash".to_string()),
        ..Default::default()
    };
    assert!(engine.get("joyride:ws:1", Some(&vf_mismatch)).is_none());

    // 6. Explicit Invalidation by Target
    let invalidated = engine.invalidate(JoyRideInvalidateTarget {
        cache_kind: Some(JoyRideCacheKind::WorkspaceIndex),
        ..Default::default()
    });
    assert_eq!(invalidated, 1);
    assert!(engine.get("joyride:ws:1", None).is_none());

    // 7. Verify stats & explainability
    let stats = engine.stats();
    assert!(stats.hit_count > 0);
    assert!(stats.eviction_count > 0);
    assert!(stats.rejected_unsafe_entry_count >= 2);

    let explanation = engine.explain("joyride:verify:1", None);
    assert!(explanation.exists);
    assert_eq!(
        explanation.validity,
        galxai::core::joyride::JoyRideValidity::Valid
    );
}

// 20. Reusable Execution: Avoids repeated provider invocation, eliminates network round trips,
// and records economic attribution (avoided ops, saved tokens, avoided costs, saved bytes).
#[test]
fn test_20_execution_reuse_avoids_provider_call_and_attributes_savings() {
    let fabric = build_default_fabric("test-secret-reuse");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_reuse_1",
            ProviderKind::OpenAI,
            "sk-openai-reuse",
            2,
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
            pool_id: "pool_reuse".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "ReusePool".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec!["shard_reuse_1".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 5,
        })
        .unwrap();

    let initial_request = RunSubmissionRequest {
        model: "gpt-4o".to_string(),
        provider: Some(ProviderKind::OpenAI),
        pool_id: None,
        required_capabilities: vec![Capability::Reasoning],
        input: vec![ChatMessage {
            role: "user".to_string(),
            content: "What is the capital of France?".to_string(),
        }],
        stream: true,
        application_id: None,
        tenant_application_id: None,
    };

    // First submission: Cache MISS. Must route, queue, and execute through provider.
    let sub1 = fabric
        .submit_run("tenant_A", None, initial_request.clone())
        .unwrap();
    assert_eq!(sub1.run_status, RunStatus::Dispatched);

    // Worker executes run 1
    let executed = fabric.process_next_queue_item().unwrap().unwrap();
    assert_eq!(executed.status, RunStatus::Succeeded);

    // Initial metrics: 1 operation executed, 0 avoided
    let m1 = fabric.efficiency_metrics();
    assert_eq!(m1.operations_executed, 1);
    assert_eq!(m1.operations_avoided, 0);
    assert!(m1.tokens_consumed > 0);
    assert!(m1.bytes_transferred_external > 0);

    // Second submission with IDENTICAL query: In-Process JoyRide Cache HIT!
    // Must return Succeeded immediately without hitting queue or external provider.
    let sub2 = fabric
        .submit_run("tenant_A", None, initial_request.clone())
        .unwrap();
    assert_eq!(sub2.run_status, RunStatus::Succeeded);
    assert_ne!(sub1.run_id, sub2.run_id); // Different run_id (reusable work, not duplicate idem key!)

    // Queue must be EMPTY because run 2 was satisfied completely in-process!
    assert_eq!(fabric.queue.len(), 0);

    // Retrieve result for run 2: Result is valid and contains identical answer!
    let res2 = fabric.retrieve_result("tenant_A", &sub2.run_id).unwrap();
    assert!(res2.output_text.contains("[OpenAI:gpt-4o]"));

    // Check Infrastructure Efficiency Metrics:
    // Operations avoided = 1, tokens saved > 0, bytes served from memory > 0, costs avoided > 0!
    let m2 = fabric.efficiency_metrics();
    assert_eq!(m2.operations_executed, 1);
    assert_eq!(m2.operations_avoided, 1);
    assert!(m2.tokens_saved > 0);
    assert!(m2.bytes_served_from_memory > 0);
    assert!(m2.estimated_cost_cents_avoided > 0.0);
    assert!(m2.measured_latency_avoided_ms >= 250);

    // Tenant Isolation Invariant: tenant_B submitting the exact same query MUST NOT hit tenant_A's cache!
    // Register shard & pool for tenant_B
    fabric
        .shard_registry
        .register_shard(
            "tenant_B",
            "shard_reuse_b",
            ProviderKind::OpenAI,
            "sk-openai-b",
            2,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();
    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_reuse_b".to_string(),
            tenant_id: "tenant_B".to_string(),
            name: "ReusePoolB".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec!["shard_reuse_b".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 5,
        })
        .unwrap();

    let sub_b = fabric
        .submit_run("tenant_B", None, initial_request.clone())
        .unwrap();
    // tenant_B experiences a cache MISS and is dispatched to queue!
    assert_eq!(sub_b.run_status, RunStatus::Dispatched);
    assert_eq!(fabric.queue.len(), 1);
}

// 21. TokenCompressionService & JoyRide Cache HTTP Management Gateway API
#[tokio::test]
async fn test_21_token_compression_and_cache_management_http_api() {
    use galxai::core::joyride::TokenCompressionService;

    // 1. Test TokenCompressionService
    let raw_messages = vec![
        ChatMessage {
            role: "system".to_string(),
            content: "You are a helpful assistant.   \n\n\n\n   Please respond succinctly.  "
                .to_string(),
        },
        ChatMessage {
            role: "user".to_string(),
            content: "Write a short summary.   \r\n\r\n\r\n   Ensure no trailing spaces.  "
                .to_string(),
        },
    ];

    let (optimized, metrics) = TokenCompressionService::optimize_chat_messages(&raw_messages);
    assert!(metrics.bytes_saved > 0);
    assert!(metrics.compression_ratio < 1.0);
    assert!(!optimized[0].content.contains("   "));
    assert!(!optimized[0].content.contains("\n\n\n"));

    // Output summarization windowing (65% head, 35% tail)
    let long_output = "A".repeat(1000);
    let summary = TokenCompressionService::summarize_output(&long_output, 100);
    assert!(summary.truncated);
    assert!(summary.summary_bytes < summary.original_bytes);
    assert!(summary.text.contains("[JoyRide summary truncated"));

    // 2. Test HTTP Gateway Cache Management Endpoints
    let fabric = build_default_fabric("test-secret-api-cache");
    setup_tenant_a(&fabric);
    let app = build_router(fabric);

    // GET /v1/cache/stats
    let req = Request::builder()
        .method("GET")
        .uri("/v1/cache/stats")
        .header("authorization", "Bearer token_tenant_A")
        .body(Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body_bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let stats_json: serde_json::Value = serde_json::from_slice(&body_bytes).unwrap();
    assert!(stats_json.get("cache").is_some());
    assert!(stats_json.get("efficiency").is_some());

    // POST /v1/compress
    let compress_req = Request::builder()
        .method("POST")
        .uri("/v1/compress")
        .header("authorization", "Bearer token_tenant_A")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&raw_messages).unwrap()))
        .unwrap();
    let compress_resp = app.clone().oneshot(compress_req).await.unwrap();
    assert_eq!(compress_resp.status(), StatusCode::OK);
    let c_body = compress_resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let c_json: serde_json::Value = serde_json::from_slice(&c_body).unwrap();
    assert!(c_json.get("optimized_messages").is_some());
    assert!(c_json.get("metrics").is_some());

    // POST /v1/cache/invalidate
    let inv_req = Request::builder()
        .method("POST")
        .uri("/v1/cache/invalidate")
        .header("authorization", "Bearer token_tenant_A")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"cache_kind":"hotExecution"}"#))
        .unwrap();
    let inv_resp = app.clone().oneshot(inv_req).await.unwrap();
    assert_eq!(inv_resp.status(), StatusCode::OK);
    let inv_body = inv_resp.into_body().collect().await.unwrap().to_bytes();
    let inv_json: serde_json::Value = serde_json::from_slice(&inv_body).unwrap();
    assert!(inv_json.get("invalidated_count").is_some());

    // GET /v1/cache/explain/non_existent_key
    let exp_req = Request::builder()
        .method("GET")
        .uri("/v1/cache/explain/joyride:hot:unknown")
        .header("authorization", "Bearer token_tenant_A")
        .body(Body::empty())
        .unwrap();
    let exp_resp = app.oneshot(exp_req).await.unwrap();
    assert_eq!(exp_resp.status(), StatusCode::OK);
    let exp_body = exp_resp.into_body().collect().await.unwrap().to_bytes();
    let exp_json: serde_json::Value = serde_json::from_slice(&exp_body).unwrap();
    assert_eq!(exp_json["exists"], false);
    assert_eq!(exp_json["validity"], "missing");
}

// 22. Canonical Versioned Identity & Semantic Collision Resistance
#[test]
fn test_22_canonical_versioned_identity_and_semantic_collision_resistance() {
    use galxai::core::joyride::ExecutionIdentityV1;

    let req_base = RunSubmissionRequest {
        model: "gpt-4o".to_string(),
        provider: Some(ProviderKind::OpenAI),
        pool_id: None,
        required_capabilities: vec![Capability::Reasoning, Capability::Streaming],
        input: vec![ChatMessage {
            role: "user".to_string(),
            content: "Calculate 42".to_string(),
        }],
        stream: true,
        application_id: None,
        tenant_application_id: None,
    };

    let id1 = ExecutionIdentityV1::from_submission("tenant_A", &req_base);
    let key1 = id1.compute_cache_key();

    // 1. Invariance to capability order and model casing/spacing
    let mut req_permuted = req_base.clone();
    req_permuted.model = "  GPT-4O ".to_string();
    req_permuted.required_capabilities = vec![Capability::Streaming, Capability::Reasoning];
    let id2 = ExecutionIdentityV1::from_submission("tenant_A", &req_permuted);
    let key2 = id2.compute_cache_key();
    assert_eq!(key1, key2);

    // 2. Collision resistance: Different capabilities
    let mut req_diff_caps = req_base.clone();
    req_diff_caps.required_capabilities = vec![Capability::Reasoning];
    let key_diff_caps =
        ExecutionIdentityV1::from_submission("tenant_A", &req_diff_caps).compute_cache_key();
    assert_ne!(key1.key, key_diff_caps.key);

    // 3. Collision resistance: Different provider
    let mut req_diff_prov = req_base.clone();
    req_diff_prov.provider = Some(ProviderKind::Anthropic);
    let key_diff_prov =
        ExecutionIdentityV1::from_submission("tenant_A", &req_diff_prov).compute_cache_key();
    assert_ne!(key1.key, key_diff_prov.key);

    // 4. Stream transparency: Transport stream flag does not mutate semantic execution identity
    let mut req_diff_stream = req_base.clone();
    req_diff_stream.stream = false;
    let key_diff_stream =
        ExecutionIdentityV1::from_submission("tenant_A", &req_diff_stream).compute_cache_key();
    assert_eq!(key1.key, key_diff_stream.key);

    // 5. Collision resistance: Different tenant
    let key_diff_tenant =
        ExecutionIdentityV1::from_submission("tenant_B", &req_base).compute_cache_key();
    assert_ne!(key1.key, key_diff_tenant.key);
    assert!(key1.key.contains("tenant_A"));
    assert!(key_diff_tenant.key.contains("tenant_B"));
}

// 23. Semantic-Preserving Compression: Code blocks and indentation preserved
#[test]
fn test_23_compression_preserves_code_blocks_and_markdown_indentation() {
    use galxai::core::joyride::TokenCompressionService;

    let code_input = "Please review this Python function:   \n\n\n```python\ndef fib(n):\n    if n <= 1:\n        return n\n    return fib(n - 1) + fib(n - 2)\n```\n\n\n   Ensure it handles edge cases.  ";
    let messages = vec![ChatMessage {
        role: "user".to_string(),
        content: code_input.to_string(),
    }];

    let (optimized, metrics) = TokenCompressionService::optimize_chat_messages(&messages);
    assert_eq!(metrics.code_blocks_preserved, 1);
    assert!(metrics.is_lossless);
    assert!(metrics.bytes_saved > 0);

    // Verify indentation inside the code fence was NOT destroyed
    let opt_text = &optimized[0].content;
    assert!(opt_text.contains("    if n <= 1:"));
    assert!(opt_text.contains("        return n"));
    assert!(opt_text.contains("    return fib(n - 1) + fib(n - 2)"));

    // Verify outside the fence, excess blank lines were collapsed
    assert!(!opt_text.contains("\n\n\n"));
}

// 24. Concurrency & Pre-Execution Cache Interception: Coalesces identical runs
#[test]
fn test_24_single_flight_coalesces_concurrent_identical_requests() {
    let fabric = build_default_fabric("test-secret-sf");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_sf_1",
            ProviderKind::OpenAI,
            "sk-openai-sf",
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
            pool_id: "pool_sf".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "SingleFlightPool".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec!["shard_sf_1".to_string()],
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
            content: "Concurrent inference test query".to_string(),
        }],
        stream: true,
        application_id: None,
        tenant_application_id: None,
    };

    // Submit Run 1 and Run 2 into queue before processing
    let sub1 = fabric
        .submit_run("tenant_A", None, request.clone())
        .unwrap();
    let sub2 = fabric
        .submit_run("tenant_A", None, request.clone())
        .unwrap();
    assert_eq!(fabric.queue.len(), 2);

    // Process Run 1: Worker executes paid provider inference and populates cache
    let res1 = fabric.process_next_queue_item().unwrap().unwrap();
    assert_eq!(res1.status, RunStatus::Succeeded);

    // Process Run 2: Pre-execution queue-time cache interception satisfies Run 2 without provider call!
    let res2 = fabric.process_next_queue_item().unwrap().unwrap();
    assert_eq!(res2.status, RunStatus::Succeeded);

    // Metrics verification: Exactly 1 external operation executed, 1 operation avoided through reuse!
    let m = fabric.efficiency_metrics();
    assert_eq!(m.operations_executed, 1);
    assert_eq!(m.operations_avoided, 1);
    assert!(m.tokens_saved > 0);

    // Verify both runs have independent, valid result manifests in R2
    let manifest1 = fabric.r2.load_manifest("tenant_A", &sub1.run_id).unwrap();
    let manifest2 = fabric.r2.load_manifest("tenant_A", &sub2.run_id).unwrap();
    assert_eq!(manifest1.terminal_status, RunStatus::Succeeded);
    assert_eq!(manifest2.terminal_status, RunStatus::Succeeded);
    assert_ne!(manifest1.run_id, manifest2.run_id);
}

// 25. Strict Tenant Cache Isolation & HTTP Explain Security
#[tokio::test]
async fn test_25_strict_tenant_cache_isolation_and_explain_security() {
    use galxai::core::joyride::{
        JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability, JoyRideSafetyClassification,
        JoyRideSetMetadata,
    };

    let fabric = build_default_fabric("test-secret-iso");
    setup_tenant_a(&fabric);
    let app = build_router(fabric.clone());

    // Tenant A sets an entry
    let meta = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::HotExecution,
        scope: JoyRideCacheScope::task("tenant_A"),
        owner_task_id: "tenant_A".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(100),
        fingerprint: "fp_iso_1".to_string(),
        workspace_fingerprint: String::new(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: None,
        admission_reason: "iso_test".to_string(),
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
    fabric.joyride.set(
        "joyride:exec:tenant_A:secret_key",
        serde_json::json!({"secret": "data"}),
        meta,
    );

    // Tenant A can retrieve it
    assert!(fabric
        .joyride
        .get_for_tenant("tenant_A", "joyride:exec:tenant_A:secret_key", None)
        .is_some());

    // Tenant B attempting to retrieve Tenant A's entry is strictly DENIED
    assert!(fabric
        .joyride
        .get_for_tenant("tenant_B", "joyride:exec:tenant_A:secret_key", None)
        .is_none());
    let stats = fabric.joyride.stats();
    assert_eq!(stats.cross_tenant_access_denied_count, 1);

    // Tenant B calls /v1/cache/explain for Tenant A's key via HTTP
    let exp_req = Request::builder()
        .method("GET")
        .uri("/v1/cache/explain/joyride:exec:tenant_A:secret_key")
        .header("authorization", "Bearer token_tenant_B")
        .body(Body::empty())
        .unwrap();
    let exp_resp = app.oneshot(exp_req).await.unwrap();
    assert_eq!(exp_resp.status(), StatusCode::OK);
    let body_bytes = exp_resp.into_body().collect().await.unwrap().to_bytes();
    let exp_json: serde_json::Value = serde_json::from_slice(&body_bytes).unwrap();
    // Must fail-closed: exists = false, validity = missing, no metadata leaked!
    assert_eq!(exp_json["exists"], false);
    assert_eq!(exp_json["validity"], "missing");
}
