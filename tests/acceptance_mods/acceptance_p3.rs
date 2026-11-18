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

// 16. Runner crash/restart recovery (`recover_stalled_runs`) and Mode A live `StreamHubDO::subscribe` streaming
#[test]
fn test_16_runner_restart_recovery_and_live_stream_hub_delivery() {
    let fabric = build_default_fabric("test-secret");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_live",
            ProviderKind::OpenAI,
            "sk-live-key",
            4,
            vec![make_evidence(
                "gpt-4o",
                &[Capability::Reasoning, Capability::Streaming],
            )],
            HashMap::new(),
        )
        .unwrap();

    let coord = fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_live".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Live Pool".to_string(),
            required_capabilities: BTreeSet::new(),
            supported_models: BTreeSet::new(),
            shard_ids: vec!["shard_live".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 4,
        })
        .unwrap();

    // Part A: Mode A Live Streaming via `StreamHubDO::subscribe`
    let sub_live = fabric
        .submit_run(
            "tenant_A",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: None,
                required_capabilities: vec![Capability::Streaming],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Stream live tokens".to_string(),
                }],
                stream: true,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();

    let mut live_rx = fabric.stream_hub.subscribe("tenant_A", &sub_live.run_id);
    let settled_live = fabric.process_next_queue_item().unwrap().unwrap();
    assert_eq!(settled_live.status, RunStatus::Succeeded);

    let mut received_live = Vec::new();
    while let Ok(ev) = live_rx.try_recv() {
        received_live.push(ev);
    }
    assert_eq!(received_live.len(), 4);
    assert_eq!(received_live[0].event, "run.started");
    assert_eq!(received_live[1].event, "response.delta");
    assert_eq!(received_live[2].event, "response.delta");
    assert_eq!(received_live[3].event, "run.completed");

    // Part B: Runner crash/restart recovery (`recover_stalled_runs`)
    // Case B1: Run was submitted (`Dispatched`, unclaimed), but queue message was lost on restart
    let sub_unclaimed = fabric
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
                    content: "Unclaimed run before restart".to_string(),
                }],
                stream: false,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();
    // Simulate queue loss before any runner claimed the execution
    let _ = fabric.queue.dequeue();
    assert!(fabric.queue.is_empty());

    // Case B2: Run was claimed (`Streaming`) and runner crashed mid-stream before R2 result was written
    let sub_in_flight = fabric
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
                    content: "In-flight run interrupted by crash".to_string(),
                }],
                stream: true,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();
    let _ = fabric.queue.dequeue();
    let (_claimed_run, _attempt) = fabric
        .ledger
        .claim_execution("tenant_A", &sub_in_flight.run_id)
        .unwrap();

    // Case B3: Run was claimed (`Streaming`), wrote `result.json` to R2, then runner crashed before ledger settlement
    let sub_r2_saved = fabric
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
                    content: "Run with result already in R2 before crash".to_string(),
                }],
                stream: false,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();
    let _ = fabric.queue.dequeue();
    let (claimed_saved, _) = fabric
        .ledger
        .claim_execution("tenant_A", &sub_r2_saved.run_id)
        .unwrap();
    let saved_res = NormalizedResult {
        run_id: sub_r2_saved.run_id.clone(),
        tenant_id: "tenant_A".to_string(),
        provider: ProviderKind::OpenAI,
        model: "gpt-4o".to_string(),
        shard_id: claimed_saved.shard_id.clone().unwrap(),
        output_text: "Persisted in R2 right before crash".to_string(),
        tool_calls: vec![],
        usage: UsageRecord {
            prompt_tokens: 8,
            completion_tokens: 12,
            total_tokens: 20,
        },
        completed_at: Utc::now(),
        application_id: None,
        tenant_application_id: None,
    };
    let result_key = galxai::storage::R2ObjectStore::result_key("tenant_A", &sub_r2_saved.run_id);
    fabric
        .r2
        .put_bytes(&result_key, serde_json::to_vec(&saved_res).unwrap());

    assert_eq!(coord.active_lease_count(), 3);

    // Execute `recover_stalled_runs` after runner restart!
    let recovered = fabric.recover_stalled_runs().unwrap();
    assert_eq!(recovered.len(), 3);

    // Verify B2 transitioned to UNKNOWN and released its lease (without re-queuing paid inference!)
    let b2_state = fabric
        .ledger
        .get_run_for_tenant("tenant_A", &sub_in_flight.run_id)
        .unwrap();
    assert_eq!(b2_state.status, RunStatus::Unknown);

    // Verify B3 recovered from R2 `result.json`, settled as SUCCEEDED, and released its lease
    let b3_state = fabric
        .ledger
        .get_run_for_tenant("tenant_A", &sub_r2_saved.run_id)
        .unwrap();
    assert_eq!(b3_state.status, RunStatus::Succeeded);
    assert_eq!(
        fabric
            .retrieve_result("tenant_A", &sub_r2_saved.run_id)
            .unwrap()
            .output_text,
        "Persisted in R2 right before crash"
    );

    // Verify B1 was re-queued and can now execute to completion
    assert_eq!(fabric.queue.len(), 1);
    let b1_settled = fabric.process_next_queue_item().unwrap().unwrap();
    assert_eq!(b1_settled.run_id, sub_unclaimed.run_id);
    assert_eq!(b1_settled.status, RunStatus::Succeeded);
    assert_eq!(coord.active_lease_count(), 0);
}

// 17. Developer Console & Management HTTP API (`POST/GET /v1/shards`, `POST/GET /v1/pools`, `GET /v1/runs`)
#[tokio::test]
async fn test_17_management_http_api_shards_pools_and_run_history() {
    let fabric = build_default_fabric("test-secret");
    setup_tenant_a(&fabric);
    let app = build_router(fabric.clone());

    // 1. POST /v1/shards -> register shard via HTTP API
    let shard_req = serde_json::json!({
        "shard_id": "shard_http_1",
        "provider": "openai",
        "api_key": "sk-http-managed-key",
        "max_concurrency": 3,
        "model_evidence": [
            {
                "model_id": "gpt-4o",
                "capabilities": ["reasoning", "streaming"],
                "verified_at": Utc::now(),
                "expires_at": null
            }
        ],
        "provider_config": { "org": "org-heav3ns" }
    });

    let shard_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/shards")
                .header("authorization", "Bearer token_tenant_A")
                .header("content-type", "application/json")
                .body(Body::from(shard_req.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(shard_resp.status(), StatusCode::CREATED);

    // 2. GET /v1/shards -> list tenant shards (isolated per tenant)
    let list_shards_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/v1/shards")
                .header("authorization", "Bearer token_tenant_A")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_shards_resp.status(), StatusCode::OK);
    let shards_bytes = list_shards_resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let shards_json: Vec<serde_json::Value> = serde_json::from_slice(&shards_bytes).unwrap();
    assert_eq!(shards_json.len(), 1);
    assert_eq!(shards_json[0]["shard_id"], "shard_http_1");
    assert_eq!(shards_json[0]["credential"]["revision"], 1);
    assert!(shards_json[0]["credential"].get("ciphertext_hex").is_none());
    assert!(shards_json[0]["credential"].get("nonce_hex").is_none());

    // Cross-tenant shard ID collision via POST /v1/shards is rejected with 403 Forbidden
    let hijack_shard_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/shards")
                .header("authorization", "Bearer token_tenant_B")
                .header("content-type", "application/json")
                .body(Body::from(shard_req.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(hijack_shard_resp.status(), StatusCode::FORBIDDEN);

    // Tenant B sees 0 shards
    let list_shards_b = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/v1/shards")
                .header("authorization", "Bearer token_tenant_B")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let shards_b_bytes = list_shards_b
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let shards_b_json: Vec<serde_json::Value> = serde_json::from_slice(&shards_b_bytes).unwrap();
    assert!(shards_b_json.is_empty());

    // 3. POST /v1/pools -> register workload pool via HTTP API
    let pool_req = serde_json::json!({
        "pool_id": "pool_http_1",
        "name": "HTTP Managed Reasoning Pool",
        "required_capabilities": ["reasoning"],
        "supported_models": ["gpt-4o"],
        "shard_ids": ["shard_http_1"],
        "max_pool_concurrency": 5
    });

    let pool_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/pools")
                .header("authorization", "Bearer token_tenant_A")
                .header("content-type", "application/json")
                .body(Body::from(pool_req.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pool_resp.status(), StatusCode::CREATED);

    // Cross-tenant pool ID collision via POST /v1/pools is rejected with 403 Forbidden
    let hijack_pool_req = serde_json::json!({
        "pool_id": "pool_http_1",
        "name": "Hijack Pool",
        "shard_ids": []
    });
    let hijack_pool_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/pools")
                .header("authorization", "Bearer token_tenant_B")
                .header("content-type", "application/json")
                .body(Body::from(hijack_pool_req.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(hijack_pool_resp.status(), StatusCode::FORBIDDEN);

    // 4. GET /v1/pools -> list tenant pools
    let list_pools_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/v1/pools")
                .header("authorization", "Bearer token_tenant_A")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_pools_resp.status(), StatusCode::OK);
    let pools_bytes = list_pools_resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let pools_json: Vec<serde_json::Value> = serde_json::from_slice(&pools_bytes).unwrap();
    assert_eq!(pools_json.len(), 1);
    assert_eq!(pools_json[0]["pool_id"], "pool_http_1");

    // 5. Submit a run and list run history via GET /v1/runs
    let run_req = serde_json::json!({
        "model": "gpt-4o",
        "required_capabilities": ["reasoning"],
        "input": [{ "role": "user", "content": "Console test run" }],
        "stream": false
    });
    let submit_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/runs")
                .header("authorization", "Bearer token_tenant_A")
                .header("content-type", "application/json")
                .body(Body::from(run_req.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(submit_resp.status(), StatusCode::ACCEPTED);
    fabric.process_next_queue_item().unwrap();

    let list_runs_resp = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/v1/runs")
                .header("authorization", "Bearer token_tenant_A")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_runs_resp.status(), StatusCode::OK);
    let runs_bytes = list_runs_resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let runs_json: Vec<serde_json::Value> = serde_json::from_slice(&runs_bytes).unwrap();
    assert_eq!(runs_json.len(), 1);
    assert_eq!(runs_json[0]["status"], "SUCCEEDED");
    assert_eq!(runs_json[0]["pool_id"], "pool_http_1");
    assert_eq!(runs_json[0]["shard_id"], "shard_http_1");
}

// 18. Documentation Suite Integrity: Knowledgebase, Wiki, ADRs, Post-Mortems, Playbooks, Link Validation & Joy-Zoning Compliance
#[test]
fn test_18_documentation_knowledgebase_wiki_adrs_postmortems_playbooks_integrity() {
    use galxai::core::joyride::{
        create_run_hot_cache_key, summarize_joyride_command_output, JoyRideBudgetConfig,
    };
    use galxai::domain::{
        ShardAdmissionSpecification, ShardCapabilitySpecification, Specification, TenantId,
    };
    use galxai::plumbing::joy_zoning::validate_joy_zoning;
    use galxai::plumbing::sync::SharedState;
    use std::path::Path;

    let expected_docs = [
        "README.md",
        "docs/README.md",
        // Knowledgebase
        "docs/knowledgebase/README.md",
        "docs/knowledgebase/01-system-architecture.md",
        "docs/knowledgebase/02-domain-model-and-state-machine.md",
        "docs/knowledgebase/03-security-and-tenant-isolation.md",
        "docs/knowledgebase/04-api-reference-and-delivery-modes.md",
        "docs/knowledgebase/05-joyride-cache-and-joy-zoning.md",
        // Wiki
        "docs/wiki/README.md",
        "docs/wiki/Home.md",
        "docs/wiki/Getting-Started-and-Developer-Guide.md",
        "docs/wiki/Federation-Shards-and-Pools.md",
        "docs/wiki/Durable-Execution-and-R2-Storage-Layout.md",
        "docs/wiki/FAQ-and-Troubleshooting.md",
        // ADRs
        "docs/adr/README.md",
        "docs/adr/ADR-0001-federated-byok-shard-and-pool-architecture.md",
        "docs/adr/ADR-0002-durable-execution-runs-and-transactional-outbox.md",
        "docs/adr/ADR-0003-tenant-bound-aead-credential-encryption.md",
        "docs/adr/ADR-0004-r2-immutable-event-segments-and-manifest-durability.md",
        "docs/adr/ADR-0005-unknown-run-state-and-no-unsafe-retry-on-timeout.md",
        "docs/adr/ADR-0006-joy-zoning-v10-ddd-and-poison-resilient-state.md",
        // Post-Mortems
        "docs/post-mortems/README.md",
        "docs/post-mortems/PM-001-duplicate-paid-inference-on-upstream-timeout.md",
        "docs/post-mortems/PM-002-lost-runs-between-ledger-commit-and-queue-dispatch.md",
        "docs/post-mortems/PM-003-aes-gcm-deterministic-nonce-reuse-on-same-revision.md",
        "docs/post-mortems/PM-004-leaked-shard-leases-and-rwlock-poison-cascade.md",
        "docs/post-mortems/PM-005-stale-capability-admission-and-rate-limit-thrashing.md",
        // Playbooks
        "docs/playbooks/README.md",
        "docs/playbooks/PB-001-reconciling-unknown-and-stalled-runs.md",
        "docs/playbooks/PB-002-shard-credential-rotation-and-emergency-revocation.md",
        "docs/playbooks/PB-003-handling-provider-rate-limits-and-pool-exhaustion.md",
        "docs/playbooks/PB-004-flushing-transactional-outbox-and-queue-recovery.md",
        "docs/playbooks/PB-005-joy-zoning-audit-and-joyride-cache-operations.md",
        // Governance & Sovereign Specifications
        "SOUL.md",
        "AGENTS.md",
        "VALIDATION_REPORT.md",
        "docs/CONSTITUTION.md",
        "docs/PROJECT_MAP.md",
        "spec/00-CANONICAL-MODEL.md",
        "spec/01-SYNTAX-AND-HEADERS.md",
        "spec/02-DEPENDENCY-AND-COMPOSITION-RULES.md",
        "spec/03-METRICS-AND-FORENSICS.md",
        "spec/04-ENFORCEMENT-AND-LENIENCY.md",
        "spec/05-PORTABLE-SUBSTRATE-TRINITY.md",
        "workflows/01-TRIAD-AUDIT-PLANNING.md",
        "workflows/02-TACTICAL-REFACTORING-SOPS.md",
        "workflows/03-ADOPTING-IN-EXISTING-PROJECTS.md",
        "workflows/04-EXECUTION-ERGONOMICS-JOYRIDE.md",
        "workflows/05-PORTABLE-SPIDER-AND-BROCCOLIDB.md",
    ];

    for rel_path in expected_docs {
        let content = std::fs::read_to_string(rel_path)
            .unwrap_or_else(|e| panic!("Expected documentation file {rel_path} to exist: {e}"));
        assert!(
            content.len() > 200,
            "Documentation file {rel_path} should have substantive content"
        );

        // Verify Joy-Zoning v10 header tag compliance on every Markdown doc
        let jz = validate_joy_zoning(rel_path, &content);
        assert!(
            jz.success,
            "Joy-Zoning validation failed for {rel_path}: {:?}",
            jz.errors
        );

        // Verify every file:// link in the document resolves to an existing path on disk
        // and that any #Lxx or #Lxx-Lyy line-number anchor is within the target file's line bounds
        let prefix = "file:///Users/bozoegg/Desktop/GALXAI/";
        let mut search_from = 0;
        while let Some(pos) = content[search_from..].find(prefix) {
            let start = search_from + pos + prefix.len();
            let rest = &content[start..];
            let full_end = rest.find([')', ' ', '\n', '"']).unwrap_or(rest.len());
            let target_with_anchor = &rest[..full_end];
            let (target_rel, anchor_opt) = match target_with_anchor.split_once('#') {
                Some((p, a)) => (p, Some(a)),
                None => (target_with_anchor, None),
            };
            assert!(
                Path::new(target_rel).exists(),
                "Broken file:// link in {rel_path} -> {target_rel} does not exist"
            );
            if let Some(anchor) = anchor_opt {
                if let Some(line_spec) = anchor.strip_prefix('L') {
                    let target_text = std::fs::read_to_string(target_rel).unwrap();
                    let total_lines = target_text.lines().count();
                    let (start_line, end_line) = match line_spec.split_once("-L") {
                        Some((s, e)) => (
                            s.parse::<usize>().expect("valid start line"),
                            e.parse::<usize>().expect("valid end line"),
                        ),
                        None => {
                            let l = line_spec.parse::<usize>().expect("valid line number");
                            (l, l)
                        }
                    };
                    assert!(
                        start_line >= 1 && start_line <= end_line && end_line <= total_lines,
                        "Out-of-bounds line anchor in {rel_path} -> {target_rel}#{anchor} (file has {total_lines} lines)"
                    );
                }
            }
            search_from = start + full_end;
        }
    }

    // Verify every Rust source file in src/ passes Joy-Zoning v10 validation (zero layer or RwLock unwrap smells)
    let rust_sources = [
        "src/lib.rs",
        "src/main.rs",
        "src/api.rs",
        "src/crypto.rs",
        "src/execution.rs",
        "src/federation.rs",
        "src/ledger.rs",
        "src/providers.rs",
        "src/storage.rs",
        "src/domain/mod.rs",
        "src/domain/interfaces/mod.rs",
        "src/domain/types/mod.rs",
        "src/domain/errors.rs",
        "src/domain/identity.rs",
        "src/domain/pool.rs",
        "src/domain/run/mod.rs",
        "src/domain/shard.rs",
        "src/domain/specifications.rs",
        "src/core/mod.rs",
        "src/core/joyride/mod.rs",
        "src/core/joyride/keys.rs",
        "src/core/joyride/summaries.rs",
        "src/core/joyride/types.rs",
        "src/core/joyride/engine.rs",
        "src/core/joyride/compression.rs",
        "src/plumbing/mod.rs",
        "src/plumbing/crypto.rs",
        "src/plumbing/joy_zoning.rs",
        "src/plumbing/sync.rs",
    ];
    for rs_path in rust_sources {
        let rs_content = std::fs::read_to_string(rs_path)
            .unwrap_or_else(|e| panic!("Expected Rust source file {rs_path} to exist: {e}"));
        let jz = validate_joy_zoning(rs_path, &rs_content);
        assert!(
            jz.success,
            "Joy-Zoning validation failed for Rust source {rs_path}: {:?}",
            jz.errors
        );
    }

    // Verify documented DDD Specifications, Value Objects, JoyRide helpers, and SharedState work as documented
    assert!(TenantId::parse("tenant_A").is_ok());
    assert!(TenantId::parse("../bad/path").is_err());

    let shared: SharedState<u32> = SharedState::new(42);
    assert_eq!(*shared.read(), 42);
    assert_eq!(shared.poison_recovery_count(), 0);

    let key_mat = create_run_hot_cache_key("tenant_A", "run_01", "manifest");
    assert!(key_mat.key.starts_with("joyride:run-hot:"));
    assert_eq!(key_mat.fingerprint.len(), 64);

    let summary = summarize_joyride_command_output(&"x".repeat(500), 100);
    assert!(summary.truncated);
    assert_eq!(summary.original_bytes, 500);
    assert_eq!(
        JoyRideBudgetConfig::default().max_total_bytes,
        32 * 1024 * 1024
    );

    let fabric = build_default_fabric("doc-test-secret");
    let shard = fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_doc",
            ProviderKind::OpenAI,
            "sk-doc",
            2,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();
    let now = Utc::now();
    let cap_spec = ShardCapabilitySpecification {
        model: "gpt-4o",
        provider_filter: Some(ProviderKind::OpenAI),
        required_capabilities: &[Capability::Reasoning],
        now,
    };
    let adm_spec = ShardAdmissionSpecification {
        now,
        pool_cooldown_until: None,
    };
    assert!(cap_spec.is_satisfied_by(&shard));
    assert!(adm_spec.is_satisfied_by(&shard));

    // Verify PM-004 / KB-02 bounded failure history invariant on PoolCoordinatorDO::report_shard_rate_limit
    let coord = fabric
        .router
        .get_or_create_coordinator("tenant_A", "pool_doc");
    for i in 0..100 {
        let s = coord
            .report_shard_rate_limit("tenant_A", "shard_doc", 60, &format!("429 #{i}"), false)
            .unwrap();
        assert!(s.failure_history.len() <= galxai::domain::MAX_SHARD_FAILURE_HISTORY);
    }
    let updated_shard = fabric
        .ledger
        .get_shard_for_tenant("tenant_A", "shard_doc")
        .unwrap();
    assert_eq!(
        updated_shard.failure_history.len(),
        galxai::domain::MAX_SHARD_FAILURE_HISTORY
    );
    assert_eq!(
        updated_shard.failure_history.last().unwrap().reason,
        "429 #99"
    );
}
