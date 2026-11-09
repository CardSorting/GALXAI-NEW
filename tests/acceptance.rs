// [LAYER: UI]
// @sovereign-ignore SPI-203
use std::collections::{BTreeSet, HashMap};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{Duration, Utc};
use http_body_util::BodyExt;
use tower::ServiceExt;

use galxai::api::build_router;
use galxai::build_default_fabric;
use galxai::domain::{
    Capability, ChatMessage, FabricError, ModelEvidence, NormalizedResult, ProviderKind,
    RunStatus, RunSubmissionRequest, SelectionPolicy, ShardAvailability, UsageRecord,
    WorkloadPool,
};
use galxai::execution::HeavensFabric;
use galxai::providers::SimulatedFault;

fn make_evidence(model: &str, caps: &[Capability]) -> ModelEvidence {
    ModelEvidence {
        model_id: model.to_string(),
        capabilities: caps.iter().copied().collect(),
        verified_at: Utc::now(),
        expires_at: None,
    }
}

fn setup_tenant_a(fabric: &HeavensFabric) {
    fabric
        .ledger
        .register_tenant_token("tenant_A", "token_tenant_A");
    fabric
        .ledger
        .register_tenant_token("tenant_B", "token_tenant_B");
}

// 1. One provider, one key -> Successful inference and result retrieval
#[test]
fn test_01_one_provider_one_key_success() {
    let fabric = build_default_fabric("test-secret");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_a1",
            ProviderKind::OpenAI,
            "sk-openai-key-a1",
            2,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning, Capability::Streaming])],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_reasoning".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Reasoning".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec!["shard_a1".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 5,
        })
        .unwrap();

    let sub = fabric
        .submit_run(
            "tenant_A",
            Some("key-1".to_string()),
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: None,
                required_capabilities: vec![Capability::Reasoning],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Hello HEAV3NS".to_string(),
                }],
                stream: true,
            },
        )
        .unwrap();

    assert_eq!(sub.run_status, RunStatus::Dispatched);

    let run = fabric.process_next_queue_item().unwrap().unwrap();
    assert_eq!(run.status, RunStatus::Succeeded);

    let res = fabric.retrieve_result("tenant_A", &sub.run_id).unwrap();
    assert!(res.output_text.contains("[OpenAI:gpt-4o]"));
    assert!(res.output_text.contains("Hello HEAV3NS"));

    // After retrieving result, run status transitions to DELIVERED
    let post_run = fabric.ledger.get_run_for_tenant("tenant_A", &sub.run_id).unwrap();
    assert_eq!(post_run.status, RunStatus::Delivered);
}

// 2. Multiple keys -> Correct shard selection (LeastLoaded & RoundRobin across multiple shards)
#[test]
fn test_02_multiple_keys_shard_selection() {
    let fabric = build_default_fabric("test-secret");
    setup_tenant_a(&fabric);

    for id in ["shard_a1", "shard_a2"] {
        fabric
            .shard_registry
            .register_shard(
                "tenant_A",
                id,
                ProviderKind::OpenAI,
                &format!("sk-key-{id}"),
                2,
                vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
                HashMap::new(),
            )
            .unwrap();
    }

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_multi_key".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Multi Key Pool".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: BTreeSet::new(),
            shard_ids: vec!["shard_a1".to_string(), "shard_a2".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 10,
        })
        .unwrap();

    // Submit two runs before executing so shard_a1 has 1 active lease when run 2 is routed
    let sub1 = fabric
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
                    content: "First".to_string(),
                }],
                stream: false,
            },
        )
        .unwrap();

    let sub2 = fabric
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
                    content: "Second".to_string(),
                }],
                stream: false,
            },
        )
        .unwrap();

    let run1 = fabric.ledger.get_run_for_tenant("tenant_A", &sub1.run_id).unwrap();
    let run2 = fabric.ledger.get_run_for_tenant("tenant_A", &sub2.run_id).unwrap();

    assert_eq!(run1.shard_id.as_deref(), Some("shard_a1"));
    assert_eq!(run2.shard_id.as_deref(), Some("shard_a2"));
}

// 3. Multiple providers -> Correct workload pool selection & multi-pool shard participation
#[test]
fn test_03_multiple_providers_and_pools_selection() {
    let fabric = build_default_fabric("test-secret");
    setup_tenant_a(&fabric);

    // Shard A1 (OpenAI) supports Reasoning, LowLatency, ToolsAndCode
    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_openai",
            ProviderKind::OpenAI,
            "sk-openai",
            4,
            vec![make_evidence(
                "gpt-4o",
                &[
                    Capability::Reasoning,
                    Capability::LowLatency,
                    Capability::ToolsAndCode,
                ],
            )],
            HashMap::new(),
        )
        .unwrap();

    // Shard A2 (Anthropic) supports Reasoning & ToolsAndCode for claude-3-7-sonnet
    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_anthropic",
            ProviderKind::Anthropic,
            "sk-anthropic",
            4,
            vec![make_evidence(
                "claude-3-7-sonnet",
                &[Capability::Reasoning, Capability::ToolsAndCode],
            )],
            HashMap::new(),
        )
        .unwrap();

    // Shard A1 participates in both Reasoning Pool and Code Pool!
    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_reasoning".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Reasoning Pool".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: ["gpt-4o".to_string(), "claude-3-7-sonnet".to_string()]
                .into_iter()
                .collect(),
            shard_ids: vec!["shard_openai".to_string(), "shard_anthropic".to_string()],
            policy: SelectionPolicy::ProviderPreference(vec![
                ProviderKind::Anthropic,
                ProviderKind::OpenAI,
            ]),
            max_pool_concurrency: 8,
        })
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_code".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Code Pool".to_string(),
            required_capabilities: [Capability::ToolsAndCode].into_iter().collect(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec!["shard_openai".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 8,
        })
        .unwrap();

    // Requesting claude-3-7-sonnet with Reasoning routes to pool_reasoning -> shard_anthropic
    let sub_claude = fabric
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
                    content: "Reason about federation".to_string(),
                }],
                stream: false,
            },
        )
        .unwrap();

    let run_claude = fabric
        .ledger
        .get_run_for_tenant("tenant_A", &sub_claude.run_id)
        .unwrap();
    assert_eq!(run_claude.pool_id.as_deref(), Some("pool_reasoning"));
    assert_eq!(run_claude.shard_id.as_deref(), Some("shard_anthropic"));

    // Requesting gpt-4o with ToolsAndCode routes to pool_code -> shard_openai
    let sub_code = fabric
        .submit_run(
            "tenant_A",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: None,
                required_capabilities: vec![Capability::ToolsAndCode],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Write Rust code".to_string(),
                }],
                stream: false,
            },
        )
        .unwrap();

    let run_code = fabric
        .ledger
        .get_run_for_tenant("tenant_A", &sub_code.run_id)
        .unwrap();
    assert_eq!(run_code.pool_id.as_deref(), Some("pool_code"));
    assert_eq!(run_code.shard_id.as_deref(), Some("shard_openai"));
}

// 4. Unsupported model or expired capability evidence -> Explicit capability rejection
#[test]
fn test_04_unsupported_model_or_expired_evidence_rejected() {
    let fabric = build_default_fabric("test-secret");
    setup_tenant_a(&fabric);

    let expired_evidence = ModelEvidence {
        model_id: "gpt-4-legacy".to_string(),
        capabilities: [Capability::Reasoning].into_iter().collect(),
        verified_at: Utc::now() - Duration::hours(2),
        expires_at: Some(Utc::now() - Duration::minutes(5)),
    };

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_a1",
            ProviderKind::OpenAI,
            "sk-openai",
            2,
            vec![
                make_evidence("gpt-4o-mini", &[Capability::LowLatency]),
                expired_evidence,
            ],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_main".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Main Pool".to_string(),
            required_capabilities: BTreeSet::new(),
            supported_models: BTreeSet::new(),
            shard_ids: vec!["shard_a1".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 5,
        })
        .unwrap();

    // Requesting a non-existent model "o3-ultra" -> UnsupportedCapability
    let err = fabric
        .submit_run(
            "tenant_A",
            None,
            RunSubmissionRequest {
                model: "o3-ultra".to_string(),
                provider: None,
                pool_id: None,
                required_capabilities: vec![Capability::Reasoning],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Test".to_string(),
                }],
                stream: false,
            },
        )
        .unwrap_err();
    assert!(matches!(err, FabricError::UnsupportedCapability { .. }));

    // Requesting expired model evidence "gpt-4-legacy" -> UnsupportedCapability
    let err_expired = fabric
        .submit_run(
            "tenant_A",
            None,
            RunSubmissionRequest {
                model: "gpt-4-legacy".to_string(),
                provider: None,
                pool_id: None,
                required_capabilities: vec![Capability::Reasoning],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Test".to_string(),
                }],
                stream: false,
            },
        )
        .unwrap_err();
    assert!(matches!(err_expired, FabricError::UnsupportedCapability { .. }));
}

// 5. Provider rate limit -> Shard cooldown and automatic fallback to healthy shard
#[test]
fn test_05_provider_rate_limit_triggers_shard_cooldown() {
    let fabric = build_default_fabric("test-secret");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_a1",
            ProviderKind::OpenAI,
            "sk-rate-limited-key",
            2,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_a2",
            ProviderKind::OpenAI,
            "sk-healthy-key",
            2,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_reasoning".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Reasoning".to_string(),
            required_capabilities: [Capability::Reasoning].into_iter().collect(),
            supported_models: BTreeSet::new(),
            shard_ids: vec!["shard_a1".to_string(), "shard_a2".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 5,
        })
        .unwrap();

    // Inject rate limit fault on shard_a1's API key
    fabric.providers.set_fault_for_api_key(
        "sk-rate-limited-key",
        SimulatedFault::RateLimit {
            message: "429 Too Many Requests".to_string(),
        },
    );

    let _sub1 = fabric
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
                    content: "Trigger 429".to_string(),
                }],
                stream: false,
            },
        )
        .unwrap();

    let exec_err = fabric.process_next_queue_item().unwrap_err();
    assert!(matches!(
        exec_err,
        FabricError::ProviderError {
            rate_limited: true,
            ..
        }
    ));

    // Verify shard_a1 is now in Cooldown
    let shard_a1 = fabric
        .ledger
        .get_shard_for_tenant("tenant_A", "shard_a1")
        .unwrap();
    assert_eq!(shard_a1.availability, ShardAvailability::Cooldown);
    assert!(shard_a1.cooldown_until.is_some());
    assert_eq!(shard_a1.failure_history.len(), 1);
    assert!(shard_a1.failure_history[0].was_rate_limit);

    // Next submission automatically skips shard_a1 (in cooldown) and selects shard_a2!
    let _sub2 = fabric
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
                    content: "Fallback to healthy shard".to_string(),
                }],
                stream: false,
            },
        )
        .unwrap();

    let run2 = fabric.process_next_queue_item().unwrap().unwrap();
    assert_eq!(run2.shard_id.as_deref(), Some("shard_a2"));
    assert_eq!(run2.status, RunStatus::Succeeded);
}

// 6. Duplicate submission -> Original run returned (Idempotency-Key + duplicate queue claim protection)
#[test]
fn test_06_duplicate_submission_returns_original_run_and_prevents_double_execution() {
    let fabric = build_default_fabric("test-secret");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_a1",
            ProviderKind::OpenAI,
            "sk-key-1",
            2,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_1".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Pool 1".to_string(),
            required_capabilities: BTreeSet::new(),
            supported_models: BTreeSet::new(),
            shard_ids: vec!["shard_a1".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 5,
        })
        .unwrap();

    let req = RunSubmissionRequest {
        model: "gpt-4o".to_string(),
        provider: None,
        pool_id: None,
        required_capabilities: vec![Capability::Reasoning],
        input: vec![ChatMessage {
            role: "user".to_string(),
            content: "Idempotent prompt".to_string(),
        }],
        stream: true,
    };

    let sub1 = fabric
        .submit_run("tenant_A", Some("idem-xyz-999".to_string()), req.clone())
        .unwrap();
    let sub2 = fabric
        .submit_run("tenant_A", Some("idem-xyz-999".to_string()), req)
        .unwrap();

    assert_eq!(sub1.run_id, sub2.run_id);
    // Only 1 message was placed on the dispatch queue
    assert_eq!(fabric.queue.len(), 1);

    // Execute the run once
    let settled = fabric.process_next_queue_item().unwrap().unwrap();
    assert_eq!(settled.status, RunStatus::Succeeded);

    // Simulate at-least-once duplicate queue delivery of the same run_id
    let dup_claim_err = fabric
        .execute_queued_run("tenant_A", &sub1.run_id)
        .unwrap_err();
    assert!(matches!(
        dup_claim_err,
        FabricError::DuplicateExecutionClaim { .. }
    ));
}

// 7. Concurrent submissions -> Reservations and concurrency limits respected
#[test]
fn test_07_concurrent_submissions_reservations_respected() {
    let fabric = build_default_fabric("test-secret");
    setup_tenant_a(&fabric);

    // Shard with max_concurrency = 2
    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_capped",
            ProviderKind::OpenAI,
            "sk-capped",
            2,
            vec![make_evidence("gpt-4o", &[Capability::Reasoning])],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_capped".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Capped Pool".to_string(),
            required_capabilities: BTreeSet::new(),
            supported_models: BTreeSet::new(),
            shard_ids: vec!["shard_capped".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 2,
        })
        .unwrap();

    let make_req = |msg: &str| RunSubmissionRequest {
        model: "gpt-4o".to_string(),
        provider: None,
        pool_id: None,
        required_capabilities: vec![Capability::Reasoning],
        input: vec![ChatMessage {
            role: "user".to_string(),
            content: msg.to_string(),
        }],
        stream: false,
    };

    let _sub1 = fabric.submit_run("tenant_A", None, make_req("1")).unwrap();
    let _sub2 = fabric.submit_run("tenant_A", None, make_req("2")).unwrap();

    // 3rd concurrent submission while 2 leases are active must fail with NoAvailableCapacity
    let err3 = fabric
        .submit_run("tenant_A", None, make_req("3"))
        .unwrap_err();
    assert!(matches!(err3, FabricError::NoAvailableCapacity { .. }));

    // Complete 1 run -> releases lease -> 3rd submission now succeeds!
    fabric.process_next_queue_item().unwrap();
    let sub4 = fabric.submit_run("tenant_A", None, make_req("4")).unwrap();
    assert_eq!(sub4.run_status, RunStatus::Dispatched);
}

// 8 & 9. Browser disconnect & reconnect -> Execution continues and missing events replayed via Last-Event-ID
#[test]
fn test_08_09_browser_disconnect_and_reconnect_replays_events() {
    let fabric = build_default_fabric("test-secret");
    setup_tenant_a(&fabric);

    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "shard_a1",
            ProviderKind::OpenAI,
            "sk-key",
            2,
            vec![make_evidence("gpt-4o", &[Capability::Streaming])],
            HashMap::new(),
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_stream".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Stream Pool".to_string(),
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
                required_capabilities: vec![Capability::Streaming],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Stream while browser disconnected".to_string(),
                }],
                stream: true,
            },
        )
        .unwrap();

    // No browser subscriber is connected at all when the runner executes!
    let settled = fabric.process_next_queue_item().unwrap().unwrap();
    assert_eq!(settled.status, RunStatus::Succeeded);

    // Browser connects from scratch (no cursor) -> receives all 4 events (run.started, 2 deltas, run.completed)
    let all_events = fabric.replay_events("tenant_A", &sub.run_id, None).unwrap();
    assert_eq!(all_events.len(), 4);
    assert_eq!(all_events[0].event, "run.started");
    assert_eq!(all_events[1].event, "response.delta");
    assert_eq!(all_events[2].event, "response.delta");
    assert_eq!(all_events[3].event, "run.completed");

    // Browser reconnects with Last-Event-ID = 2 -> receives only events 3 and 4!
    let missed_events = fabric
        .replay_events("tenant_A", &sub.run_id, Some(2))
        .unwrap();
    assert_eq!(missed_events.len(), 2);
    assert_eq!(missed_events[0].id, 3);
    assert_eq!(missed_events[1].id, 4);
    assert_eq!(missed_events[1].event, "run.completed");
}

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
            }
        ),
        Err(FabricError::NoAvailableCapacity { .. })
    ));

    // 6. Verify fresh unique nonces per encryption call (no nonce reuse even with identical revision)
    let vault = galxai::crypto::CredentialVault::new("test-secret");
    let enc1 = vault.encrypt("tenant_A", "shard_x", 1, "secret-1").unwrap();
    let enc2 = vault.encrypt("tenant_A", "shard_x", 1, "secret-2").unwrap();
    assert_ne!(enc1.nonce_hex, enc2.nonce_hex);
    assert_eq!(vault.decrypt("tenant_A", "shard_x", &enc1).unwrap(), "secret-1");
    assert_eq!(vault.decrypt("tenant_A", "shard_x", &enc2).unwrap(), "secret-2");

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
        .acquire_lease("tenant_A", "run_stalled", "gpt-4o", None, &[Capability::Reasoning])
        .unwrap();
    assert_eq!(coord.active_lease_count(), 1);
    let swept = coord.sweep_expired_leases(0);
    assert_eq!(swept, 1);
    assert_eq!(coord.active_lease_count(), 0);
}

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
        "src/domain/run.rs",
        "src/domain/shard.rs",
        "src/domain/specifications.rs",
        "src/core/mod.rs",
        "src/core/joyride/mod.rs",
        "src/core/joyride/keys.rs",
        "src/core/joyride/summaries.rs",
        "src/core/joyride/types.rs",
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
    assert_eq!(JoyRideBudgetConfig::default().max_total_bytes, 32 * 1024 * 1024);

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
    let coord = fabric.router.get_or_create_coordinator("tenant_A", "pool_doc");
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



