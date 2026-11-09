<!-- [LAYER: CORE] -->

# Getting Started & Developer Guide

## 1. Prerequisites & Build

`galxai` is written in Rust (2021 edition) using `tokio`, `axum`, `serde`, `aes-gcm`, `sha2`, `chrono`, and `uuid`.

```bash
# Check compilation across all targets
cargo check --all-targets

# Run the CLI demonstration
cargo run

# Run all acceptance, unit, and documentation tests
cargo test
```

---

## 2. Programmatic Usage in Rust

The quickest way to instantiate the complete fabric in-process is [`galxai::build_default_fabric`](file:///Users/bozoegg/Desktop/GALXAI/src/lib.rs#L20-L39):

```rust
use std::collections::{BTreeSet, HashMap};
use chrono::Utc;
use galxai::build_default_fabric;
use galxai::domain::{
    Capability, ChatMessage, ModelEvidence, ProviderKind, RunSubmissionRequest, SelectionPolicy,
    WorkloadPool,
};

fn example() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Initialize fabric with platform master encryption secret
    let fabric = build_default_fabric("heav3ns-platform-encryption-root-secret-v1");

    // 2. Register a tenant bearer token
    let tenant_id = "tenant_A";
    fabric.ledger.register_tenant_token(tenant_id, "tok_tenant_a_secret");

    // 3. Register an encrypted provider shard with fresh capability evidence
    fabric.shard_registry.register_shard(
        tenant_id,
        "shard_a1_openai",
        ProviderKind::OpenAI,
        "sk-openai-tenant-a-key-1",
        4, // max_concurrency
        vec![ModelEvidence {
            model_id: "gpt-4o".to_string(),
            capabilities: [
                Capability::Reasoning,
                Capability::LowLatency,
                Capability::Streaming,
            ]
            .into_iter()
            .collect(),
            verified_at: Utc::now(),
            expires_at: None,
        }],
        HashMap::new(),
    )?;

    // 4. Register a workload pool referencing the shard
    fabric.router.register_pool(WorkloadPool {
        pool_id: "pool_reasoning".to_string(),
        tenant_id: tenant_id.to_string(),
        name: "Reasoning Pool".to_string(),
        required_capabilities: [Capability::Reasoning].into_iter().collect(),
        supported_models: ["gpt-4o".to_string()].into_iter().collect(),
        shard_ids: vec!["shard_a1_openai".to_string()],
        policy: SelectionPolicy::LeastLoaded,
        max_pool_concurrency: 8,
    })?;

    // 5. Submit an idempotent execution run
    let submission = fabric.submit_run(
        tenant_id,
        Some("idem_001".to_string()),
        RunSubmissionRequest {
            model: "gpt-4o".to_string(),
            provider: Some(ProviderKind::OpenAI),
            pool_id: None,
            required_capabilities: vec![Capability::Reasoning],
            input: vec![ChatMessage {
                role: "user".to_string(),
                content: "Explain distributed execution.".to_string(),
            }],
            stream: true,
        },
    )?;

    // 6. Process the queued run via the Runner Worker
    let settled = fabric.process_next_queue_item()?.unwrap();
    assert_eq!(settled.run_id, submission.run_id);

    // 7. Replay SSE events (e.g. after Last-Event-ID = 1) & fetch final result
    let missed_events = fabric.replay_events(tenant_id, &submission.run_id, Some(1))?;
    assert!(!missed_events.is_empty());

    let result = fabric.retrieve_result(tenant_id, &submission.run_id)?;
    println!("Output: {}", result.output_text);
    Ok(())
}
```

---

## 3. Mounting the Axum HTTP Gateway

[`galxai::api::build_router`](file:///Users/bozoegg/Desktop/GALXAI/src/api.rs#L16-L33) constructs an `axum::Router` wired with `HeavensFabric` state:

```rust
use galxai::api::build_router;
use galxai::build_default_fabric;

let fabric = build_default_fabric("platform-root-secret");
let app = build_router(fabric);
```

In tests (see [`test_13_14_result_persistence_usage_attribution_and_http_gateway`](file:///Users/bozoegg/Desktop/GALXAI/tests/acceptance.rs#L926-L1104) and [`test_17_management_http_api_shards_pools_and_run_history`](file:///Users/bozoegg/Desktop/GALXAI/tests/acceptance.rs#L1473-L1691)), you can drive the router directly using `tower::ServiceExt::oneshot` without binding a TCP socket.

---

## 4. Fault Injection & Testing Harness

[`ProviderAdapterRegistry`](file:///Users/bozoegg/Desktop/GALXAI/src/providers.rs#L43-L102) includes built-in fault injection keyed by the decrypted API key so tests can deterministically trigger rate limits, upstream timeouts, or upstream 5xx failures:

```rust
use galxai::providers::SimulatedFault;

// Simulate HTTP 429 rate limiting on a specific shard key
fabric.providers.set_fault_for_api_key(
    "sk-rate-limited-key",
    SimulatedFault::RateLimit {
        message: "429 Too Many Requests".to_string(),
    },
);

// Simulate upstream timeout after request transmission (triggers RunStatus::Unknown)
fabric.providers.set_fault_for_api_key(
    "sk-timeout-key",
    SimulatedFault::Timeout {
        message: "upstream gateway timeout after request transmission".to_string(),
    },
);

// Clear injected fault
fabric.providers.clear_fault_for_api_key("sk-rate-limited-key");
```

