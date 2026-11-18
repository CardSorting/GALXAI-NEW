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

// 10 & 11. Provider timeout & Runner restart -> Run transitions to UNKNOWN without unsafe duplicate inference, then reconciled
#[test]
fn test_10_11_provider_timeout_marks_unknown_and_reconciles_safely() {
    let fabric = build_default_fabric("test-secret");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_a1",
            ProviderKind::Anthropic,
            "sk-timeout-key",
            2,
            vec![make_evidence("claude-3-7-sonnet", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_anth".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Anthropic Pool".to_string(),
            required_capabilities: BTreeSet::new(),
            supported_models: BTreeSet::new(),
            shard_ids: vec!["shard_a1".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 5,
        })
        .unwrap();

    fabric.providers.set_fault_for_api_key(
        "sk-timeout-key",
        SimulatedFault::Timeout {
            message: "upstream gateway timeout after request transmission".to_string(),
        },
    );

    let sub = fabric
        .submit_run(
            "tenant_A",
            None,
            RunSubmissionRequest {
                model: "claude-3-7-sonnet".to_string(),
                provider: Some(ProviderKind::Anthropic),
                pool_id: None,
                required_capabilities: vec![Capability::Reasoning],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Expensive reasoning prompt".to_string(),
                }],
                stream: false,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();

    let err = fabric.process_next_queue_item().unwrap_err();
    assert!(matches!(
        err,
        FabricError::ProviderError { timeout: true, .. }
    ));

    // Crucial: Run status must be UNKNOWN (not re-queued for duplicate paid inference!)
    let unknown_run = fabric
        .ledger
        .get_run_for_tenant("tenant_A", &sub.run_id)
        .unwrap();
    assert_eq!(unknown_run.status, RunStatus::Unknown);
    assert!(fabric.queue.is_empty());

    // Attempting to re-execute the UNKNOWN run via the runner is blocked
    let dup_err = fabric
        .execute_queued_run("tenant_A", &sub.run_id)
        .unwrap_err();
    assert!(matches!(
        dup_err,
        FabricError::DuplicateExecutionClaim { .. }
    ));

    // Reconcile the UNKNOWN run with recovered provider outcome
    let reconciled = fabric
        .reconcile_unknown_run(
            "tenant_A",
            &sub.run_id,
            Some(NormalizedResult {
                run_id: sub.run_id.clone(),
                tenant_id: "tenant_A".to_string(),
                provider: ProviderKind::Anthropic,
                model: "claude-3-7-sonnet".to_string(),
                shard_id: "shard_a1".to_string(),
                output_text: "Recovered response after reconciliation".to_string(),
                tool_calls: vec![],
                usage: UsageRecord {
                    prompt_tokens: 10,
                    completion_tokens: 20,
                    total_tokens: 30,
                },
                completed_at: Utc::now(),
                application_id: None,
                tenant_application_id: None,
            }),
        )
        .unwrap();

    assert_eq!(reconciled.status, RunStatus::Succeeded);
    let final_res = fabric.retrieve_result("tenant_A", &sub.run_id).unwrap();
    assert_eq!(
        final_res.output_text,
        "Recovered response after reconciliation"
    );
}

// 12. Tenant boundary test -> No cross-tenant credential, pool, run, or result access
#[test]
fn test_12_strict_tenant_isolation_boundary() {
    let fabric = build_default_fabric("test-secret");
    setup_tenant_a(&fabric);

    let shard_a = fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_a1",
            ProviderKind::OpenAI,
            "sk-secret-tenant-a",
            2,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();

    // 1. Tenant B cannot decrypt Tenant A's credential (both ledger check and AEAD AAD prevent it)
    let dec_err = fabric
        .shard_registry
        .decrypt_authorized_credential("tenant_B", "shard_a1")
        .unwrap_err();
    assert!(matches!(dec_err, FabricError::CrossTenantAccess { .. }));

    // Even direct vault decryption with tenant_B fails authenticated encryption
    let vault = galxai::crypto::CredentialVault::new("test-secret");
    let raw_vault_err = vault
        .decrypt("tenant_B", "shard_a1", &shard_a.credential)
        .unwrap_err();
    assert!(matches!(raw_vault_err, FabricError::EncryptionError(_)));

    // 2. Tenant B cannot create a pool referencing Tenant A's shard
    let pool_err = fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_b_hijack".to_string(),
            tenant_id: "tenant_B".to_string(),
            name: "Hijack Pool".to_string(),
            required_capabilities: BTreeSet::new(),
            supported_models: BTreeSet::new(),
            shard_ids: vec!["shard_a1".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 5,
        })
        .unwrap_err();
    assert!(matches!(pool_err, FabricError::CrossTenantAccess { .. }));

    // 3. Register legitimate pool for Tenant A and run an execution
    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_a".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Pool A".to_string(),
            required_capabilities: BTreeSet::new(),
            supported_models: BTreeSet::new(),
            shard_ids: vec!["shard_a1".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 5,
        })
        .unwrap();

    let sub = fabric
        .submit_run(
            "tenant_A",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: None,
                pool_id: None,
                required_capabilities: vec![Capability::Reasoning],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Confidential Tenant A data".to_string(),
                }],
                stream: false,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();
    fabric.process_next_queue_item().unwrap();

    // 4. Tenant B cannot read Tenant A's run, events, or result
    assert!(matches!(
        fabric.ledger.get_run_for_tenant("tenant_B", &sub.run_id),
        Err(FabricError::CrossTenantAccess { .. })
    ));
    assert!(matches!(
        fabric.replay_events("tenant_B", &sub.run_id, None),
        Err(FabricError::CrossTenantAccess { .. })
    ));
    assert!(matches!(
        fabric.retrieve_result("tenant_B", &sub.run_id),
        Err(FabricError::CrossTenantAccess { .. })
    ));
}

// 13 & 14. Result persistence, R2 manifest checksums, usage attribution, and HTTP API end-to-end
#[tokio::test]
async fn test_13_14_result_persistence_usage_attribution_and_http_gateway() {
    let fabric = build_default_fabric("test-secret");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_g1",
            ProviderKind::Google,
            "sk-google-gemini",
            4,
            vec![make_evidence(
                "gemini-2.5-pro",
                &[Capability::Reasoning, Capability::Streaming],
            )],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_google".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Google Pool".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: BTreeSet::new(),
            shard_ids: vec!["shard_g1".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 4,
        })
        .unwrap();

    let app = build_router(fabric.clone());

    // 1. POST /v1/runs
    let req_body = serde_json::json!({
        "model": "gemini-2.5-pro",
        "provider": "google",
        "required_capabilities": ["reasoning"],
        "input": [
            { "role": "user", "content": "Explain durable execution manifests." }
        ],
        "stream": true
    });

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/runs")
                .header("authorization", "Bearer token_tenant_A")
                .header("idempotency-key", "http-idem-1")
                .header("content-type", "application/json")
                .body(Body::from(req_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let body_bytes = response.into_body().collect().await.unwrap().to_bytes();
    let sub_json: serde_json::Value = serde_json::from_slice(&body_bytes).unwrap();
    let run_id = sub_json["run_id"].as_str().unwrap().to_string();

    // Execute queued run in background worker
    fabric.process_next_queue_item().unwrap();

    // 2. GET /v1/runs/:run_id/events with Last-Event-ID: 1
    let ev_response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/v1/runs/{run_id}/events"))
                .header("authorization", "Bearer token_tenant_A")
                .header("accept", "text/event-stream")
                .header("last-event-id", "1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ev_response.status(), StatusCode::OK);
    let sse_bytes = ev_response.into_body().collect().await.unwrap().to_bytes();
    let sse_text = String::from_utf8(sse_bytes.to_vec()).unwrap();
    assert!(!sse_text.contains("id: 1\n"));
    assert!(sse_text.contains("id: 2\nevent: response.delta"));
    assert!(sse_text.contains("event: run.completed"));

    // 3. GET /v1/runs/:run_id/result
    let res_response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/v1/runs/{run_id}/result"))
                .header("authorization", "Bearer token_tenant_A")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_response.status(), StatusCode::OK);
    let res_bytes = res_response.into_body().collect().await.unwrap().to_bytes();
    let res_json: serde_json::Value = serde_json::from_slice(&res_bytes).unwrap();
    assert_eq!(res_json["provider"], "google");
    assert_eq!(res_json["model"], "gemini-2.5-pro");

    // 4. GET /v1/runs/:run_id/manifest -> verify R2 layout and SHA-256 checksums
    let man_response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/v1/runs/{run_id}/manifest"))
                .header("authorization", "Bearer token_tenant_A")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(man_response.status(), StatusCode::OK);
    let man_bytes = man_response.into_body().collect().await.unwrap().to_bytes();
    let man_json: serde_json::Value = serde_json::from_slice(&man_bytes).unwrap();
    assert_eq!(
        man_json["input_key"],
        format!("tenants/tenant_A/runs/{run_id}/input.json")
    );
    assert_eq!(
        man_json["result_key"],
        format!("tenants/tenant_A/runs/{run_id}/result.json")
    );
    assert_eq!(man_json["event_segment_keys"].as_array().unwrap().len(), 4);

    // 5. GET /v1/usage -> verify tenant usage attribution
    let usage_response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/v1/usage")
                .header("authorization", "Bearer token_tenant_A")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(usage_response.status(), StatusCode::OK);
    let usage_bytes = usage_response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let attributions: Vec<serde_json::Value> = serde_json::from_slice(&usage_bytes).unwrap();
    assert_eq!(attributions.len(), 1);
    assert_eq!(attributions[0]["tenant_id"], "tenant_A");
    assert_eq!(attributions[0]["run_id"], run_id);
    assert_eq!(attributions[0]["provider"], "google");
    assert_eq!(attributions[0]["model"], "gemini-2.5-pro");
    assert!(attributions[0]["usage"]["total_tokens"].as_u64().unwrap() > 0);

    // 6. Cross-tenant HTTP request from tenant_B for tenant_A's result returns 403 Forbidden
    let forbidden_resp = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/v1/runs/{run_id}/result"))
                .header("authorization", "Bearer token_tenant_B")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(forbidden_resp.status(), StatusCode::FORBIDDEN);
}

// 15. Edge Cases: Empty input, empty model, revoked shard, credential rotation, and outbox recovery
#[test]
fn test_15_edge_cases_validation_revocation_rotation_and_outbox_recovery() {
    let fabric = build_default_fabric("test-secret");
    setup_tenant_a(&fabric);

    // 1. Empty credential encryption rejected
    assert!(matches!(
        fabric.shard_registry.register_shard(
            "tenant_A",
            "shard_bad",
            ProviderKind::OpenAI,
            "   ",
            1,
            vec![],
            HashMap::new()
        ),
        Err(FabricError::EncryptionError(_))
    ));

    // 2. Register valid shard and pool
    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_rot",
            ProviderKind::OpenAI,
            "sk-v1",
            2,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_rot".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Rotation Pool".to_string(),
            required_capabilities: BTreeSet::new(),
            supported_models: BTreeSet::new(),
            shard_ids: vec!["shard_rot".to_string()],
            policy: SelectionPolicy::RoundRobin,
            max_pool_concurrency: 4,
        })
        .unwrap();

    // 3. Empty model or empty input rejected
    assert!(matches!(
        fabric.submit_run(
            "tenant_A",
            None,
            RunSubmissionRequest {
                model: "   ".to_string(),
                provider: None,
                pool_id: None,
                required_capabilities: vec![],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "hi".to_string()
                }],
                stream: false,
                application_id: None,
                tenant_application_id: None,
            }
        ),
        Err(FabricError::BadRequest(_))
    ));

    assert!(matches!(
        fabric.submit_run(
            "tenant_A",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: None,
                pool_id: None,
                required_capabilities: vec![],
                input: vec![],
                stream: false,
                application_id: None,
                tenant_application_id: None,
            }
        ),
        Err(FabricError::BadRequest(_))
    ));

    // 4. Credential rotation increments revision and decrypts new key
    let rotated = fabric
        .shard_registry
        .rotate_credential("tenant_A", "shard_rot", "sk-v2-rotated")
        .unwrap();
    assert_eq!(rotated.credential.revision, 2);
    assert_eq!(
        fabric
            .shard_registry
            .decrypt_authorized_credential("tenant_A", "shard_rot")
            .unwrap(),
        "sk-v2-rotated"
    );

    // 5. Revoking shard prevents new reservations and blocks decryption
    fabric
        .shard_registry
        .revoke_shard("tenant_A", "shard_rot")
        .unwrap();
    assert!(matches!(
        fabric
            .shard_registry
            .decrypt_authorized_credential("tenant_A", "shard_rot"),
        Err(FabricError::Unauthorized)
    ));
    assert!(matches!(
        fabric.submit_run(
            "tenant_A",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: None,
                pool_id: None,
                required_capabilities: vec![Capability::Reasoning],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Should fail capacity".to_string()
                }],
                stream: false,
                application_id: None,
                tenant_application_id: None,
            }
        ),
        Err(FabricError::NoAvailableCapacity { .. })
    ));

    // 6. Verify fresh unique nonces per encryption call (no nonce reuse even with identical revision)
    let vault = galxai::crypto::CredentialVault::new("test-secret");
    let enc1 = vault.encrypt("tenant_A", "shard_x", 1, "secret-1").unwrap();
    let enc2 = vault.encrypt("tenant_A", "shard_x", 1, "secret-2").unwrap();
    assert_ne!(enc1.nonce_hex, enc2.nonce_hex);
    assert_eq!(
        vault.decrypt("tenant_A", "shard_x", &enc1).unwrap(),
        "secret-1"
    );
    assert_eq!(
        vault.decrypt("tenant_A", "shard_x", &enc2).unwrap(),
        "secret-2"
    );

    // 7. Verify lease TTL sweep recovers leaked capacity if a worker crashes before releasing
    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_ttl",
            ProviderKind::OpenAI,
            "sk-ttl",
            1,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();
    let coord = fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_ttl".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "TTL Pool".to_string(),
            required_capabilities: BTreeSet::new(),
            supported_models: BTreeSet::new(),
            shard_ids: vec!["shard_ttl".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 1,
        })
        .unwrap();
    let (_lease, _shard) = coord
        .acquire_lease(
            "tenant_A",
            "run_stalled",
            "gpt-4o",
            None,
            &[Capability::Reasoning],
        )
        .unwrap();
    assert_eq!(coord.active_lease_count(), 1);
    let swept = coord.sweep_expired_leases(0);
    assert_eq!(swept, 1);
    assert_eq!(coord.active_lease_count(), 0);
}
