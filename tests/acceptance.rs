// [LAYER: UI]
// @sovereign-ignore SPI-203
use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{Duration, Utc};
use http_body_util::BodyExt;
use std::collections::{BTreeSet, HashMap};
use tower::ServiceExt;

use galxai::api::build_router;
use galxai::build_default_fabric;
use galxai::domain::{
    Capability, ChatMessage, FabricError, ModelEvidence, NormalizedResult, ProviderKind, RunStatus,
    RunSubmissionRequest, SelectionPolicy, ShardAvailability, UsageRecord, WorkloadPool,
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
                application_id: None,
                tenant_application_id: None,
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
    let post_run = fabric
        .ledger
        .get_run_for_tenant("tenant_A", &sub.run_id)
        .unwrap();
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
                application_id: None,
                tenant_application_id: None,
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
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();

    let run1 = fabric
        .ledger
        .get_run_for_tenant("tenant_A", &sub1.run_id)
        .unwrap();
    let run2 = fabric
        .ledger
        .get_run_for_tenant("tenant_A", &sub2.run_id)
        .unwrap();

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
                application_id: None,
                tenant_application_id: None,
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
                application_id: None,
                tenant_application_id: None,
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
                application_id: None,
                tenant_application_id: None,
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
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap_err();
    assert!(matches!(
        err_expired,
        FabricError::UnsupportedCapability { .. }
    ));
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
                application_id: None,
                tenant_application_id: None,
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
                application_id: None,
                tenant_application_id: None,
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
        application_id: None,
        tenant_application_id: None,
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
        application_id: None,
        tenant_application_id: None,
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
                application_id: None,
                tenant_application_id: None,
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

#[test]
fn test_71_commission8_predictive_comparison_is_explainable_and_deterministic() {
    use galxai::{
        ExecutionStrategy, OptimizationMechanism, SimulationEngine, SyntheticCostModel,
        WorkloadPattern,
    };

    let first = SimulationEngine::run_predictive_comparative_experiment(
        WorkloadPattern::HighlyRepetitive,
        8108,
        60,
        &SyntheticCostModel::balanced(),
    );
    let second = SimulationEngine::run_predictive_comparative_experiment(
        WorkloadPattern::HighlyRepetitive,
        8108,
        60,
        &SyntheticCostModel::balanced(),
    );

    assert_eq!(first.reports.len(), 6);
    assert_eq!(
        serde_json::to_vec(&first).unwrap(),
        serde_json::to_vec(&second).unwrap(),
        "identical seed and configuration must produce bit-identical JSON"
    );

    let adaptive = first
        .reports
        .iter()
        .find(|report| report.strategy == ExecutionStrategy::AdaptiveGalx)
        .unwrap();
    assert!(!adaptive.decision_trace.is_empty());
    assert!(adaptive.economics.decision_overhead_cost > 0.0);

    for strategy in [
        ExecutionStrategy::PredictiveEconomic,
        ExecutionStrategy::PredictiveHysteresis,
    ] {
        let report = first
            .reports
            .iter()
            .find(|r| r.strategy == strategy)
            .unwrap();
        assert!(report.workload_classification.is_some());
        assert!(!report.decision_trace.is_empty());
        assert!(report.decision_overhead.total_cpu_units() > 0);
        assert!(report.economics.decision_overhead_cost > 0.0);
        assert!(report
            .decision_trace
            .iter()
            .all(|decision| !decision.explanation.is_empty()));
        for mechanism in [
            OptimizationMechanism::JoyRide,
            OptimizationMechanism::SingleFlight,
            OptimizationMechanism::WriteBuffering,
            OptimizationMechanism::CasDeduplication,
        ] {
            assert!(report
                .decision_trace
                .iter()
                .any(|decision| decision.mechanism == mechanism));
        }
    }
}

#[test]
fn test_72_commission8_direct_execution_bypasses_write_buffering() {
    use galxai::{ExecutionStrategy, SimulationEngine, SyntheticCostModel, WorkloadPattern};

    let direct = SimulationEngine::run_experiment(
        "direct",
        ExecutionStrategy::DirectExecution,
        WorkloadPattern::HighlyRepetitive,
        8109,
        60,
        &SyntheticCostModel::balanced(),
        Default::default(),
        Default::default(),
        None,
    );
    let full = SimulationEngine::run_experiment(
        "full",
        ExecutionStrategy::FullGalx,
        WorkloadPattern::HighlyRepetitive,
        8109,
        60,
        &SyntheticCostModel::balanced(),
        Default::default(),
        Default::default(),
        None,
    );

    assert_eq!(direct.operations.operations_deferred, 0);
    assert!(full.operations.operations_deferred > 0);
    assert!(direct.operations.database_writes > 0);
}

#[test]
fn test_73_commission8_transition_experiment_reports_drift_and_adaptation() {
    use galxai::{
        ExecutionStrategy, SimulationEngine, SyntheticCostModel, TransitionKind,
        TransitionScenario, WorkloadPattern,
    };

    let scenario = TransitionScenario {
        kind: TransitionKind::RepetitiveToUniform,
        phase1_workload: WorkloadPattern::HighlyRepetitive,
        phase1_requests: 60,
        phase2_workload: WorkloadPattern::UniformRandom,
        phase2_requests: 60,
        transition_window_requests: 0,
        seed: 8110,
    };
    let report = SimulationEngine::run_transition_comparative_experiment(
        &scenario,
        &SyntheticCostModel::balanced(),
    );
    assert_eq!(report.transition, Some(TransitionKind::RepetitiveToUniform));
    assert_eq!(report.reports.len(), 6);
    let hysteresis = report
        .reports
        .iter()
        .find(|r| r.strategy == ExecutionStrategy::PredictiveHysteresis)
        .unwrap();
    assert!(hysteresis.workload_classification.is_some());
    assert!(report.transition_metrics.is_some());
}

#[test]
fn test_74_commission9_ablation_is_deterministic_and_accounts_cost_dimensions() {
    use galxai::{
        ExecutionStrategy, MechanismAttributionConfig, SimulationEngine, WorkloadPattern,
    };

    let config = MechanismAttributionConfig {
        scenario_label: "test attribution".into(),
        workload: WorkloadPattern::HighlyRepetitive,
        seed: 9009,
        request_count: 30,
        ..Default::default()
    };
    let first = SimulationEngine::run_mechanism_attribution(config.clone());
    let second = SimulationEngine::run_mechanism_attribution(config);
    assert_eq!(first.reports.len(), 15);
    assert_eq!(
        serde_json::to_vec(&first).unwrap(),
        serde_json::to_vec(&second).unwrap(),
        "same seed and full configuration must reproduce the attribution JSON"
    );
    assert!(first.contributions.iter().all(|item| item.total_cost > 0.0));
    assert_eq!(first.interactions.len(), 8);

    for report in &first.reports {
        assert_eq!(report.request_count, 30);
        assert_eq!(report.seed, 9009);
        assert!(
            (report.cost_breakdown.total() - report.economics.total_synthetic_cost).abs() < 0.001,
            "per-resource cost breakdown must sum to the report total"
        );
    }

    let broccoli = first
        .reports
        .iter()
        .find(|report| report.strategy == ExecutionStrategy::BroccoliDbOnly)
        .unwrap();
    let cas = first
        .reports
        .iter()
        .find(|report| report.strategy == ExecutionStrategy::CasOnly)
        .unwrap();
    assert_eq!(broccoli.operations.hashing_operations, 0);
    assert!(broccoli.operations.buffer_flushes > 0);
    assert!(cas.operations.hashing_operations > 0);
    assert_eq!(cas.operations.buffer_flushes, 0);
}

#[test]
fn test_75_commission9_buffered_writes_count_commits_and_memory_time() {
    use galxai::{
        ExecutionStrategy, FaultInjectionConfig, ResourceLimits, SimulationEngine,
        SyntheticCostModel, WorkloadPattern,
    };

    let limits = ResourceLimits {
        max_memory_bytes: 1024 * 1024,
        ..Default::default()
    };
    let report = SimulationEngine::run_experiment(
        "Commission 9 constrained buffering",
        ExecutionStrategy::BroccoliDbOnly,
        WorkloadPattern::HighlyRepetitive,
        9010,
        50,
        &SyntheticCostModel::balanced(),
        limits,
        FaultInjectionConfig::default(),
        None,
    );
    assert!(report.operations.coalesced_writes > 0);
    assert!(report.operations.database_writes > report.operations.buffer_flushes);
    assert_eq!(
        report.operations.database_commit_operations,
        report.operations.buffer_flushes
    );
    assert!(report.resources.memory_time_byte_ticks > 0);
    assert!(report.operations.max_durability_exposure_ticks > 0);
}

#[test]
fn test_76_commission9_provider_break_even_reconstruction_is_traceable() {
    use galxai::{ExecutionStrategy, SimulationEngine, WorkloadPattern};

    let report =
        SimulationEngine::run_provider_break_even_reconciliation(WorkloadPattern::Mixed, 9011, 20);
    assert_eq!(report.profiles.len(), 4);
    assert_eq!(report.provider_cost_multipliers[0], 0.0);
    assert!(report.provider_cost_multipliers.contains(&0.08));
    assert_eq!(report.profiles[0].request_count, 20);
    assert_eq!(report.profiles[1].request_count, 40);
    assert_eq!(report.profiles[2].request_count, 20);
    assert_eq!(report.profiles[3].request_count, 20);
    for profile in &report.profiles {
        assert_eq!(profile.points.len(), report.provider_cost_multipliers.len());
        for point in &profile.points {
            assert!(point
                .reports
                .iter()
                .all(|run| run.seed == 9011 && run.request_count == profile.request_count));
        }
    }
    assert_eq!(
        report.profiles[0]
            .break_even_by_strategy
            .iter()
            .find(|(strategy, _)| *strategy == ExecutionStrategy::FullGalx)
            .unwrap()
            .1,
        Some(0.0)
    );
}

#[test]
fn test_77_commission10_composition_matrix_is_reproducible_and_charges_decisions() {
    use galxai::{SimulationEngine, SyntheticCostModel};

    let first =
        SimulationEngine::run_composition_study_matrix(10_010, 40, &SyntheticCostModel::balanced());
    let second =
        SimulationEngine::run_composition_study_matrix(10_010, 40, &SyntheticCostModel::balanced());
    assert_eq!(first.experiments.len(), 10);
    assert!(
        serde_json::to_vec(&first).unwrap() == serde_json::to_vec(&second).unwrap(),
        "same seed and configuration must reproduce composition decisions and costs"
    );

    for experiment in &first.experiments {
        assert_eq!(experiment.request_count, 40);
        let adaptive = experiment
            .policy_runs
            .iter()
            .find(|run| run.policy == galxai::CompositionPolicy::AdaptiveComposition)
            .unwrap();
        assert_eq!(adaptive.decisions.len(), 2);
        assert!(adaptive.decision_cost > 0.0);
        assert!(
            (adaptive.decision_cost
                - adaptive
                    .decisions
                    .iter()
                    .map(|decision| decision.decision_cost)
                    .sum::<f64>())
            .abs()
                < 0.001
        );
        assert!(adaptive.decisions.iter().all(|decision| {
            decision.request_start_index < decision.request_end_index
                && decision.explanation.len() > 10
        }));
    }
}

#[test]
fn test_78_commission10_transition_reports_full_run_and_exposes_adaptation_metrics() {
    use galxai::{
        CompositionPolicy, ExecutionStrategy, SimulationEngine, SyntheticCostModel, TransitionKind,
        TransitionScenario, WorkloadPattern,
    };

    let scenario = TransitionScenario {
        kind: TransitionKind::RepetitiveToUniform,
        phase1_workload: WorkloadPattern::HighlyRepetitive,
        phase1_requests: 40,
        phase2_workload: WorkloadPattern::UniformRandom,
        phase2_requests: 40,
        transition_window_requests: 0,
        seed: 10_011,
    };
    let report = SimulationEngine::run_composition_transition_experiment(
        &scenario,
        &SyntheticCostModel::balanced(),
        20,
    );
    assert_eq!(report.request_count, 80);
    assert_eq!(report.transition, Some(TransitionKind::RepetitiveToUniform));
    assert!(report.fixed_reports.iter().any(|run| {
        run.strategy == ExecutionStrategy::JoyRideCas && run.request_count == report.request_count
    }));
    let adaptive = report
        .policy_runs
        .iter()
        .find(|run| run.policy == CompositionPolicy::AdaptiveComposition)
        .unwrap();
    let metrics = adaptive.transition_metrics.as_ref().unwrap();
    assert!(adaptive.decision_cost > 0.0);
    assert!(metrics.detection_delay_requests <= report.request_count);
    assert!(metrics.adaptation_delay_requests <= report.request_count);
    assert_eq!(adaptive.segment_reports.len(), 4);

    let cold_to_hot = TransitionScenario {
        kind: TransitionKind::ColdToHotKeys,
        phase1_workload: WorkloadPattern::UniformRandom,
        phase1_requests: 40,
        phase2_workload: WorkloadPattern::ConcurrentHotKeys,
        phase2_requests: 40,
        transition_window_requests: 0,
        seed: 10_013,
    };
    let (requests, _, transition_index) =
        galxai::TransitionWorkloadGenerator::generate(&cold_to_hot);
    assert!(requests[..transition_index]
        .windows(2)
        .all(|pair| pair[1].arrival_tick.saturating_sub(pair[0].arrival_tick) >= 70));
    let hot_phase = &requests[transition_index..];
    assert!(hot_phase[..12].iter().all(|request| {
        request.arrival_tick == hot_phase[0].arrival_tick
            && request.execution_identity == hot_phase[0].execution_identity
    }));
}

#[test]
fn test_79_commission10_tenant_scoping_uses_partitioned_budgets_and_records_fallbacks() {
    use galxai::{
        CompositionPolicy, ExecutionStrategy, SimulationEngine, SyntheticCostModel, WorkloadPattern,
    };

    let report =
        SimulationEngine::run_tenant_composition_study(10_012, 80, &SyntheticCostModel::balanced());
    let repeated =
        SimulationEngine::run_tenant_composition_study(10_012, 80, &SyntheticCostModel::balanced());
    assert!(serde_json::to_vec(&report).unwrap() == serde_json::to_vec(&repeated).unwrap());
    assert_eq!(report.tenant_count, 2);
    assert!(report.resource_budget_per_tenant > 0);
    assert_eq!(report.per_tenant_runs.len(), 2);
    assert_eq!(
        report.shared_mechanism_run.policy,
        CompositionPolicy::SharedTenantAdmission
    );
    assert!(report
        .shared_mechanism_run
        .segment_reports
        .iter()
        .all(|segment| segment.strategy == ExecutionStrategy::TenantScopedComposition));
    assert_eq!(report.shared_mechanism_admissions.len(), 2);
    assert!(report.shared_mechanism_admissions.iter().any(|admission| {
        admission.workload_profile == WorkloadPattern::HighChurn
            && admission.selected_strategy == ExecutionStrategy::DirectExecution
    }));
    assert!(report.shared_mechanism_admissions.iter().any(|admission| {
        admission.workload_profile == WorkloadPattern::HighlyRepetitive
            && admission.selected_strategy == ExecutionStrategy::JoyRideSingleFlightBroccoliDb
    }));
    assert!(report.per_tenant_runs.iter().all(|(_, run)| {
        run.policy == CompositionPolicy::TenantScopedComposition
            && !run.decisions.is_empty()
            && run.decisions.iter().all(|decision| {
                !decision.explanation.is_empty() && decision.selected_mechanisms.len() <= 4
            })
    }));
    assert!(report.cross_tenant_isolation_note.contains("not simulated"));
}

#[test]
fn test_80_commission10_broccolidb_and_cas_correctness_suite_passes() {
    use galxai::SimulationEngine;

    let report = SimulationEngine::run_mechanism_correctness_suite();
    assert!(report.synthetic_only);
    assert!(report.all_checks_passed);
    assert!(report.broccoli_db.read_through_pending_write);
    assert!(report.broccoli_db.write_coalescing_preserves_latest);
    assert!(report.broccoli_db.flush_ordering_preserves_sequence);
    assert!(report.broccoli_db.crash_replay_restores_latest);
    assert!(report.broccoli_db.duplicate_flush_prevented);
    assert!(report.broccoli_db.failed_flush_is_atomic);
    assert!(report.cas.retrieval_round_trip);
    assert!(report.cas.integrity_mismatch_detected);
    assert!(report.cas.tenant_isolation_preserved);
    assert!(report.cas.orphan_retrievable_before_gc);
    assert!(report.cas.gc_removed_orphan);
    assert!(report.cas.failed_gc_is_atomic);
    assert_eq!(report.cas.reference_interleaving_count, 5);
    assert!(report
        .limitations
        .iter()
        .any(|note| note.contains("not a production persistence integration")));
}

#[test]
fn test_81_commission11_causal_trace_matches_request_and_provider_avoidance_accounting() {
    use galxai::{
        ExecutionStrategy, FaultInjectionConfig, ResourceLimits, SimulationEngine,
        SyntheticCostModel, WorkloadPattern,
    };

    let report = SimulationEngine::run_experiment(
        "commission11_trace_regression",
        ExecutionStrategy::FullGalx,
        WorkloadPattern::HighlyRepetitive,
        11_001,
        80,
        &SyntheticCostModel::balanced(),
        ResourceLimits::default(),
        FaultInjectionConfig::default(),
        None,
    );
    let accepted = report
        .causal_trace
        .iter()
        .filter(|event| event.operation == galxai::CausalOperation::RequestAccepted)
        .count();
    let avoided = report
        .causal_trace
        .iter()
        .filter(|event| event.operation == galxai::CausalOperation::ProviderAvoided)
        .count() as u64;
    assert_eq!(accepted, report.request_count);
    assert_eq!(avoided, report.operations.gross_operations_avoided);
    assert!(report
        .causal_trace
        .iter()
        .any(|event| event.operation == galxai::CausalOperation::CacheHit));
    assert!(report
        .causal_trace
        .iter()
        .any(|event| event.operation == galxai::CausalOperation::WriteFlush));
    assert!(report
        .causal_trace
        .iter()
        .filter(|event| event.operation == galxai::CausalOperation::ProviderAvoided)
        .all(|event| !event.explanation.is_empty()));
}

#[test]
fn test_82_commission11_billing_models_distinguish_logical_savings_from_bill_reductions() {
    use galxai::{
        bill_report, BillingModel, ExecutionStrategy, FaultInjectionConfig, ResourceLimits,
        SimulationEngine, SyntheticCostModel, SyntheticInfrastructureProfile, WorkloadPattern,
    };

    let direct = SimulationEngine::run_experiment(
        "commission11_direct",
        ExecutionStrategy::DirectExecution,
        WorkloadPattern::HighlyRepetitive,
        11_002,
        80,
        &SyntheticCostModel::balanced(),
        ResourceLimits::default(),
        FaultInjectionConfig::default(),
        None,
    );
    let galx = SimulationEngine::run_experiment(
        "commission11_full",
        ExecutionStrategy::FullGalx,
        WorkloadPattern::HighlyRepetitive,
        11_002,
        80,
        &SyntheticCostModel::balanced(),
        ResourceLimits::default(),
        FaultInjectionConfig::default(),
        None,
    );
    assert!(galx.operations.provider_invocations < direct.operations.provider_invocations);

    let request_profile = SyntheticInfrastructureProfile {
        billing_model: BillingModel::RequestBased,
        ..Default::default()
    };
    let request_direct = bill_report(&direct, &request_profile);
    let request_galx = bill_report(&galx, &request_profile);
    assert!(request_galx.provider_cost < request_direct.provider_cost);

    let provisioned_profile = SyntheticInfrastructureProfile {
        billing_model: BillingModel::Provisioned,
        allow_provisioned_downsize: false,
        ..Default::default()
    };
    let provisioned_direct = bill_report(&direct, &provisioned_profile);
    let provisioned_galx = bill_report(&galx, &provisioned_profile);
    assert_eq!(
        provisioned_galx.database_capacity_cost,
        provisioned_direct.database_capacity_cost
    );
    assert!(request_profile.validate().is_ok());
}

#[test]
fn test_83_commission11_population_and_hypothetical_spend_bounds_are_explicit() {
    use galxai::{
        materialize_population, BillingModel, SimulationEngine, SyntheticWorkloadPopulation,
    };

    let population = SyntheticWorkloadPopulation {
        name: "reproducible_phase_mix".into(),
        key_reuse: 0.75,
        transition_fraction: 0.25,
        payload_multiplier: 2.0,
        ..Default::default()
    };
    assert_eq!(
        materialize_population(&population, 40, 11_003),
        materialize_population(&population, 40, 11_003)
    );

    let report = SimulationEngine::run_commission11_study(11_004, 100);
    assert_eq!(report.benchmarks.len(), 7);
    assert!(report
        .benchmarks
        .iter()
        .all(|benchmark| benchmark.static_best_strategy != "adaptive"));
    assert!(!report.benchmarks[1].overlap_attribution.is_empty());
    assert!(report.benchmarks[1]
        .overlap_attribution
        .iter()
        .all(|event| {
            event.operation == galxai::CausalOperation::MechanismOverlap
                && event.treatment == galxai::OperationTreatment::Overlap
                && event.quantity == 1
        }));
    assert_eq!(report.sensitivity.len(), 6 * 3 * 3 * 3 * 2 * 3);
    let envelope = report.economic_envelope;
    assert_eq!(envelope.total_hypothetical_spend, 100_000.0);
    assert_eq!(envelope.database_spend, 50_000.0);
    assert_eq!(envelope.other_spend, 50_000.0);
    assert_eq!(envelope.maximum_galx_addressable_database_spend, 22_500.0);
    assert_eq!(envelope.unresolved_database_waste_low, 4_000.0);
    assert_eq!(envelope.unresolved_database_waste_high, 7_500.0);
    assert!(envelope.gross_database_savings <= 22_500.0);
    assert!(report
        .sensitivity
        .iter()
        .any(|point| point.billing_model == BillingModel::RequestBased));
    assert!(report
        .sensitivity
        .iter()
        .any(|point| point.billing_model == BillingModel::Provisioned));
    assert!(report
        .sensitivity
        .iter()
        .any(|point| point.database_spend_share == 0.25));
    assert!(report
        .sensitivity
        .iter()
        .any(|point| point.allow_provisioned_downsize));
    assert!(report
        .sensitivity
        .iter()
        .any(|point| !point.allow_provisioned_downsize));
    assert!(report
        .caveats
        .iter()
        .any(|caveat| caveat.contains("not a forecast")));
}

#[test]
fn test_84_commission12_provider_queue_is_bounded_deterministic_and_retries_are_charged() {
    use galxai::{simulate_provider_execution, CandidateProviderRequest, ProviderExecutionProfile};

    let mut profile = ProviderExecutionProfile {
        max_concurrency: 2,
        max_requests_per_minute: 600,
        median_service_latency_ms: 400,
        latency_jitter_ms: 0,
        provider_timeout_ms: 1_000,
        client_queue_timeout_ms: 3_000,
        tokens_per_second: 1_000,
        throttle_probability: 0.0,
        partial_failure_probability: 0.0,
        max_retries: 1,
        retry_backoff_ms: 50,
    };
    let requests: Vec<_> = (0..8)
        .map(|index| CandidateProviderRequest {
            request_id: format!("req_{index}"),
            tenant_pseudonym: format!("tenant_{}", index % 2),
            arrival_ms: 0,
            input_tokens: 10,
            output_tokens: 20,
        })
        .collect();
    let (bounded, trace) = simulate_provider_execution(&requests, &profile, 2.0, 10.0, 12_004);
    let (repeat, repeat_trace) =
        simulate_provider_execution(&requests, &profile, 2.0, 10.0, 12_004);
    assert_eq!(bounded, repeat);
    assert_eq!(trace, repeat_trace);
    assert_eq!(bounded.attempts_started, 8);
    assert_eq!(bounded.successful_requests, 8);
    assert!(bounded.peak_in_flight <= profile.max_concurrency);
    assert!(bounded.queue_wait_total_ms > 0);
    assert_eq!(bounded.requests_by_tenant_pseudonym.len(), 2);
    assert!(bounded.latency_p99_ms >= bounded.latency_p50_ms);

    profile.throttle_probability = 1.0;
    profile.max_requests_per_minute = 6_000;
    let (retried, _) = simulate_provider_execution(&requests[..2], &profile, 2.0, 10.0, 12_005);
    assert_eq!(retried.attempts_started, 4);
    assert_eq!(retried.retries, 2);
    assert_eq!(retried.throttles, 4);
    assert_eq!(retried.failed_requests, 2);
    assert!(retried.retry_cost_usd > 0.0);
    assert!(retried.provider_cost_usd >= retried.retry_cost_usd);
}

#[test]
fn test_85_commission12_selects_the_small_candidate_and_preserves_direct_bypass() {
    use galxai::{run_commission12_study, Commission12Profile};

    let profile = Commission12Profile::default();
    assert!(profile.validate().is_ok());
    let report = run_commission12_study(12_006, 24);
    assert!(report.synthetic_only);
    assert_eq!(report.scenarios.len(), 9);
    assert!(!report.provider_execution_trace.is_empty());
    assert!(report.thresholds.established_before_results);
    assert!(report
        .scenarios
        .iter()
        .all(|scenario| scenario.runs.len() == 6));
    assert!(report
        .scenarios
        .iter()
        .all(|scenario| !scenario.selected_configuration.starts_with("E_")));
    for workload in ["cold_unique", "high_churn"] {
        let scenario = report
            .scenarios
            .iter()
            .find(|scenario| scenario.name == workload)
            .unwrap();
        assert!(scenario.direct_remains_best);
        let selective = scenario
            .runs
            .iter()
            .find(|run| run.configuration.starts_with("F_"))
            .unwrap();
        assert_eq!(selective.direct_bypass_requests, 24);
    }
    assert_eq!(report.hypothetical_spend_envelope.total_usd, 100_000.0);
    assert_eq!(
        report
            .hypothetical_spend_envelope
            .maximum_hypothesized_database_coverage_usd,
        22_500.0
    );
    assert_eq!(
        report.hypothetical_spend_envelope.unresolved_waste_low_usd,
        4_000.0
    );
    assert_eq!(
        report.hypothetical_spend_envelope.unresolved_waste_high_usd,
        7_500.0
    );
    assert_eq!(
        report
            .hypothetical_spend_envelope
            .realized_savings_claimed_usd,
        0.0
    );
    let json = serde_json::to_string(&report.representative_replay_schema).unwrap();
    assert!(!json.contains("prompt"));
    assert!(!json.contains("Synthetic task"));
}

#[test]
fn test_86_commission12_normalized_replay_fails_closed_on_unknown_freshness() {
    use galxai::{run_commission12_study_with_replay, Commission12Profile, NormalizedReplayRecord};

    let first = NormalizedReplayRecord {
        request_id: "replay_a".into(),
        tenant_pseudonym: "tenant_hash_1".into(),
        identity_digest: "identity_hash_1".into(),
        arrival_ms: 10,
        input_tokens: 100,
        output_tokens: 20,
        payload_bytes: 400,
        cache_safe: true,
        side_effecting: false,
        freshness_class: "unknown".into(),
        workload_label: "consented_example".into(),
    };
    let records = vec![
        first.clone(),
        NormalizedReplayRecord {
            request_id: "replay_b".into(),
            arrival_ms: 11,
            ..first
        },
    ];
    let report = run_commission12_study_with_replay(
        12_007,
        10,
        Commission12Profile::default(),
        records.clone(),
    )
    .unwrap();
    let replay = report
        .scenarios
        .iter()
        .find(|scenario| scenario.name == "normalized_replay")
        .unwrap();
    let joyride = replay
        .runs
        .iter()
        .find(|run| run.configuration.starts_with("B_"))
        .unwrap();
    assert_eq!(joyride.cache_safe_reuse_count, 0);
    assert_eq!(joyride.unsafe_reuse_rejections, 2);

    let duplicate_id = vec![records[0].clone(), records[0].clone()];
    assert!(run_commission12_study_with_replay(
        12_008,
        10,
        Commission12Profile::default(),
        duplicate_id
    )
    .is_err());
}

#[test]
fn test_87_commission13_conserves_capacity_and_separates_realized_value() {
    use galxai::{default_capacity_study_config, run_commission13_study_with_config};

    let mut config = default_capacity_study_config();
    config.profiles.truncate(1);
    config.increasing_demand_rps = vec![1.0, 4.0];
    let report = run_commission13_study_with_config(13_001, 12, config).unwrap();

    assert!(report.synthetic_only);
    assert_eq!(report.economic_envelope.realized_savings_usd, 0.0);
    assert!(report.economic_envelope.capacity_value_is_separate);
    assert_eq!(report.constant_demand.len(), 6);
    assert_eq!(report.saturation_curves.len(), 60);
    assert!(report
        .constant_demand
        .iter()
        .all(|comparison| comparison.runs.len() == 6));
    assert!(report
        .constant_demand
        .iter()
        .flat_map(|comparison| &comparison.runs)
        .all(|run| {
            run.resources.iter().all(|resource| {
                let accounted = resource.useful_work_consumption
                    + resource.redundant_work_consumption
                    + resource.galx_overhead_consumption
                    + resource.unused_headroom;
                (resource.provisioned_capacity - accounted).abs() < 1e-6
                    && resource.unused_headroom >= 0.0
                    && resource.accounting_identity_error < 1e-6
            })
        }));
    assert!(report
        .saturation_curves
        .iter()
        .all(|point| point.offered_target_rps > 0.0));
    assert!(!report.provider_execution_trace.is_empty());
}

#[path = "common/acceptance_harness.rs"]
pub mod acceptance_harness;
#[path = "acceptance_mods/acceptance_p10.rs"]
mod acceptance_p10;
#[path = "acceptance_mods/acceptance_p11.rs"]
mod acceptance_p11;
#[path = "acceptance_mods/acceptance_p12.rs"]
mod acceptance_p12;

#[path = "acceptance_mods/acceptance_p2.rs"]
mod acceptance_p2;
#[path = "acceptance_mods/acceptance_p3.rs"]
mod acceptance_p3;
#[path = "acceptance_mods/acceptance_p4.rs"]
mod acceptance_p4;
#[path = "acceptance_mods/acceptance_p5.rs"]
mod acceptance_p5;
#[path = "acceptance_mods/acceptance_p6.rs"]
mod acceptance_p6;
#[path = "acceptance_mods/acceptance_p7.rs"]
mod acceptance_p7;
#[path = "acceptance_mods/acceptance_p8.rs"]
mod acceptance_p8;
#[path = "acceptance_mods/acceptance_p9.rs"]
mod acceptance_p9;
