// [LAYER: UI]
#[path = "ui/simulation_cli.rs"]
mod simulation_cli;

use chrono::Utc;
use std::collections::{BTreeSet, HashMap};

use galxai::build_default_fabric;
use galxai::domain::{
    Capability, ChatMessage, ModelEvidence, ProviderKind, RunSubmissionRequest, SelectionPolicy,
    WorkloadPool,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && (args[1] == "simulate" || args[1] == "sim") {
        return simulation_cli::run_simulation_cli(&args[2..]);
    }

    run_default_demo().await
}

async fn run_default_demo() -> Result<(), Box<dyn std::error::Error>> {
    let fabric = build_default_fabric("heav3ns-platform-encryption-root-secret-v1");

    // 1. Register tenant & shards with fresh capability evidence
    let tenant_a = "tenant_A";
    fabric
        .ledger
        .register_tenant_token(tenant_a, "tok_tenant_a_secret");

    fabric.shard_registry.register_shard(
        tenant_a,
        "shard_a1_openai",
        ProviderKind::OpenAI,
        "sk-openai-tenant-a-key-1",
        4,
        vec![ModelEvidence {
            model_id: "gpt-4o".to_string(),
            capabilities: [
                Capability::Reasoning,
                Capability::LowLatency,
                Capability::ToolsAndCode,
                Capability::Streaming,
            ]
            .into_iter()
            .collect(),
            verified_at: Utc::now(),
            expires_at: None,
        }],
        HashMap::new(),
    )?;

    fabric.shard_registry.register_shard(
        tenant_a,
        "shard_a2_anthropic",
        ProviderKind::Anthropic,
        "sk-ant-tenant-a-key-2",
        4,
        vec![ModelEvidence {
            model_id: "claude-3-7-sonnet".to_string(),
            capabilities: [
                Capability::Reasoning,
                Capability::ToolsAndCode,
                Capability::Streaming,
            ]
            .into_iter()
            .collect(),
            verified_at: Utc::now(),
            expires_at: None,
        }],
        HashMap::new(),
    )?;

    // 2. Register workload-specific pools referencing the same tenant's shards
    fabric.router.register_pool(WorkloadPool {
        pool_id: "pool_reasoning".to_string(),
        tenant_id: tenant_a.to_string(),
        name: "Reasoning Pool".to_string(),
        required_capabilities: [Capability::Reasoning].into_iter().collect(),
        supported_models: ["gpt-4o".to_string(), "claude-3-7-sonnet".to_string()]
            .into_iter()
            .collect(),
        shard_ids: vec![
            "shard_a1_openai".to_string(),
            "shard_a2_anthropic".to_string(),
        ],
        policy: SelectionPolicy::LeastLoaded,
        max_pool_concurrency: 8,
    })?;

    fabric.router.register_pool(WorkloadPool {
        pool_id: "pool_fast".to_string(),
        tenant_id: tenant_a.to_string(),
        name: "Fast Inference Pool".to_string(),
        required_capabilities: [Capability::LowLatency].into_iter().collect(),
        supported_models: BTreeSet::new(),
        shard_ids: vec!["shard_a1_openai".to_string()],
        policy: SelectionPolicy::LeastLoaded,
        max_pool_concurrency: 8,
    })?;

    // 3. Submit an execution run
    let submission = fabric.submit_run(
        tenant_a,
        Some("idem_demo_001".to_string()),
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

    println!(
        "Submitted Run: {} (status={:?}, events_url={})",
        submission.run_id, submission.run_status, submission.events_url
    );

    // 4. Execute queued run via Runner Worker
    let settled = fabric
        .process_next_queue_item()?
        .expect("queued run should be processed");
    println!(
        "Runner completed Run: {} -> status={:?}",
        settled.run_id, settled.status
    );

    // 5. Replay SSE events & retrieve durable result from R2
    let events = fabric.replay_events(tenant_a, &submission.run_id, None)?;
    println!("Persisted R2 Event Segments ({}):", events.len());
    for ev in &events {
        println!("  id={} event={} data={}", ev.id, ev.event, ev.data);
    }

    let result = fabric.retrieve_result(tenant_a, &submission.run_id)?;
    let manifest = fabric.r2.load_manifest(tenant_a, &submission.run_id)?;
    println!("Final Result Output: {}", result.output_text);
    println!(
        "R2 Manifest Checksum: {} | Total Tokens: {}",
        manifest.result_checksum_sha256, manifest.usage.total_tokens
    );

    Ok(())
}
