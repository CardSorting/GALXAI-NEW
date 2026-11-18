// [LAYER: UI]
#[path = "ui/simulation_cli.rs"]
mod simulation_cli;

use chrono::Utc;
use futures_util::FutureExt;
use std::collections::{BTreeSet, HashMap};
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::watch;

use galxai::{
    api::build_router,
    build_default_fabric, build_production_fabric_with_cloudflare,
    build_production_fabric_with_redis,
    domain::{
        Capability, ChatMessage, ModelEvidence, ProviderKind, RunSubmissionRequest,
        SelectionPolicy, WorkloadPool,
    },
    execution::HeavensFabric,
    providers::{ProviderAdapterRegistry, ProviderRequest},
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && (args[1] == "simulate" || args[1] == "sim") {
        return simulation_cli::run_simulation_cli(&args[2..]);
    }
    if args.len() > 1 && args[1] == "serve" {
        return run_production_server(&args[2..]).await;
    }
    if args.len() > 1 && args[1] == "smoke" {
        return run_smoke_cli(&args[2..]).await;
    }

    run_default_demo().await
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ServeRole {
    All,
    Gateway,
    Worker,
}

impl ServeRole {
    fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "all" => Ok(Self::All),
            "gateway" => Ok(Self::Gateway),
            "worker" => Ok(Self::Worker),
            other => Err(format!(
                "invalid role '{other}': expected all|gateway|worker"
            )),
        }
    }

    fn runs_gateway(self) -> bool {
        matches!(self, Self::All | Self::Gateway)
    }

    fn runs_worker(self) -> bool {
        matches!(self, Self::All | Self::Worker)
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Gateway => "gateway",
            Self::Worker => "worker",
        }
    }
}

struct ServeConfig {
    bind: String,
    data_dir: Option<PathBuf>,
    use_mock: bool,
    local: bool,
    allow_loopback_http: bool,
    master_secret: String,
    workers: usize,
    role: ServeRole,
    redis_url: Option<String>,
    use_cloudflare: bool,
    bootstrap_tenants: Vec<(String, String)>,
}

fn parse_serve_config(args: &[String]) -> Result<ServeConfig, String> {
    let mut bind = std::env::var("GALXAI_BIND").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let mut data_dir = std::env::var("GALXAI_DATA_DIR")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from);
    let mut use_mock = std::env::var("GALXAI_RUNTIME")
        .map(|v| v.eq_ignore_ascii_case("mock"))
        .unwrap_or(false);
    let mut local = std::env::var("GALXAI_LOCAL")
        .map(|v| matches!(v.trim(), "1" | "true" | "TRUE" | "yes"))
        .unwrap_or(false);
    let mut allow_loopback_http = std::env::var("GALXAI_ALLOW_LOOPBACK_HTTP")
        .map(|v| matches!(v.trim(), "1" | "true" | "TRUE" | "yes"))
        .unwrap_or(false);
    let mut master_secret = std::env::var("GALXAI_MASTER_SECRET").ok();
    let mut workers = std::env::var("GALXAI_WORKERS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(4);
    let mut role = match std::env::var("GALXAI_ROLE") {
        Ok(r) if !r.trim().is_empty() => ServeRole::parse(&r)?,
        _ => ServeRole::All,
    };
    let mut redis_url = std::env::var("GALXAI_REDIS_URL")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let mut use_cloudflare = std::env::var("GALXAI_CLOUDFLARE")
        .map(|v| matches!(v.trim(), "1" | "true" | "TRUE" | "yes"))
        .unwrap_or(false);
    let mut bootstrap_tenants = Vec::new();
    if let Ok(env_tenants) = std::env::var("GALXAI_BOOTSTRAP_TENANT") {
        for pair in env_tenants
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if let Some((tid, tok)) = pair.split_once(':') {
                bootstrap_tenants.push((tid.trim().to_string(), tok.trim().to_string()));
            }
        }
    }

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--bind" => {
                i += 1;
                bind = args
                    .get(i)
                    .ok_or_else(|| "--bind requires an address".to_string())?
                    .clone();
            }
            "--data-dir" => {
                i += 1;
                data_dir = Some(PathBuf::from(
                    args.get(i)
                        .ok_or_else(|| "--data-dir requires a path".to_string())?,
                ));
            }
            "--runtime" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "--runtime requires 'heav3ns' or 'mock'".to_string())?;
                use_mock = val.eq_ignore_ascii_case("mock");
            }
            "--allow-loopback-http" => {
                allow_loopback_http = true;
            }
            "--master-secret" => {
                i += 1;
                master_secret = Some(
                    args.get(i)
                        .ok_or_else(|| "--master-secret requires a value".to_string())?
                        .clone(),
                );
            }
            "--workers" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| "--workers requires a number".to_string())?;
                workers = raw
                    .parse::<usize>()
                    .map_err(|_| format!("invalid --workers value: {raw}"))?;
            }
            "--role" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| "--role requires all|gateway|worker".to_string())?;
                role = ServeRole::parse(raw)?;
            }
            "--redis-url" => {
                i += 1;
                redis_url = Some(
                    args.get(i)
                        .ok_or_else(|| "--redis-url requires a URL".to_string())?
                        .clone(),
                );
            }
            "--cloudflare" => {
                use_cloudflare = true;
            }
            "--local" => {
                local = true;
            }
            "--bootstrap-tenant" => {
                i += 1;
                let pair = args
                    .get(i)
                    .ok_or_else(|| "--bootstrap-tenant requires TENANT_ID:TOKEN".to_string())?;
                let (tid, tok) = pair
                    .split_once(':')
                    .ok_or_else(|| "expected TENANT_ID:TOKEN format".to_string())?;
                bootstrap_tenants.push((tid.trim().to_string(), tok.trim().to_string()));
            }
            other => return Err(format!("unknown serve flag: {other}")),
        }
        i += 1;
    }

    if local && use_cloudflare {
        return Err("--local and --cloudflare are mutually exclusive".to_string());
    }
    if use_cloudflare && redis_url.is_some() {
        return Err(
            "production --cloudflare mode uses Cloudflare-native Durable Objects, R2 conditional CAS, D1, and Queues instead of Redis; remove --redis-url / GALXAI_REDIS_URL"
                .to_string(),
        );
    }

    if local {
        allow_loopback_http = true;
        if data_dir.is_none() && !use_mock {
            data_dir = Some(PathBuf::from(".galxai-local/data"));
        }
        if bootstrap_tenants.is_empty() {
            bootstrap_tenants.push(("tenant_A".to_string(), "tok_tenant_a_secret".to_string()));
        }
    }

    let resolved_secret = match master_secret.filter(|s| !s.trim().is_empty()) {
        Some(s) => s,
        None if use_mock => {
            eprintln!(
                "WARN: GALXAI_MASTER_SECRET not set; generating ephemeral master secret for mock runtime."
            );
            format!("ephemeral-{}", uuid::Uuid::new_v4().simple())
        }
        None if local => {
            eprintln!(
                "WARN: GALXAI_MASTER_SECRET not set; using deterministic local testing master secret (--local). Do not use in production."
            );
            "galxai-local-dev-master-secret-00000000000000000000000000000000".to_string()
        }
        None => {
            return Err(
                "GALXAI_MASTER_SECRET (or --master-secret) is required in production mode; pass --local or --runtime mock for local testing".to_string(),
            );
        }
    };

    Ok(ServeConfig {
        bind,
        data_dir,
        use_mock,
        local,
        allow_loopback_http,
        master_secret: resolved_secret,
        workers: workers.clamp(1, 64),
        role,
        redis_url,
        use_cloudflare,
        bootstrap_tenants,
    })
}

fn load_cloudflare_backend_from_env() -> Result<galxai::CloudflareBackendConfig, String> {
    let env_opt = |k: &str| {
        std::env::var(k)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let account_id = env_opt("CLOUDFLARE_ACCOUNT_ID")
        .ok_or_else(|| "--cloudflare requires CLOUDFLARE_ACCOUNT_ID".to_string())?;
    let api_token = env_opt("CLOUDFLARE_API_TOKEN")
        .ok_or_else(|| "--cloudflare requires CLOUDFLARE_API_TOKEN".to_string())?;
    Ok(galxai::CloudflareBackendConfig {
        account_id,
        api_token,
        d1_database_id: env_opt("CLOUDFLARE_D1_DATABASE_ID"),
        d1_base_url: env_opt("CLOUDFLARE_D1_BASE_URL"),
        queue_id: env_opt("CLOUDFLARE_QUEUE_ID"),
        queue_base_url: env_opt("CLOUDFLARE_QUEUE_BASE_URL"),
        r2_bucket: env_opt("CLOUDFLARE_R2_BUCKET"),
        r2_endpoint: env_opt("CLOUDFLARE_R2_ENDPOINT"),
        r2_access_key_id: env_opt("CLOUDFLARE_R2_ACCESS_KEY_ID"),
        r2_secret_access_key: env_opt("CLOUDFLARE_R2_SECRET_ACCESS_KEY"),
        stream_hub_url: env_opt("GALXAI_CF_STREAM_HUB_URL"),
        coordination_url: env_opt("GALXAI_CF_COORDINATION_URL"),
        internal_secret: env_opt("GALXAI_INTERNAL_SECRET"),
        email_worker_url: env_opt("GALXAI_CF_EMAIL_WORKER_URL"),
        email_base_url: env_opt("CLOUDFLARE_EMAIL_BASE_URL"),
        email_from: env_opt("GALXAI_EMAIL_FROM"),
        email_from_name: env_opt("GALXAI_EMAIL_FROM_NAME"),
    })
}

async fn run_production_server(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let cfg = parse_serve_config(args).map_err(|e| format!("configuration error: {e}"))?;
    if cfg.local {
        std::env::set_var("GALXAI_LOCAL", "1");
    }
    if !cfg.local && std::env::var("GALXAI_REQUIRE_WEBHOOK_SIGNATURE").is_err() {
        std::env::set_var("GALXAI_REQUIRE_WEBHOOK_SIGNATURE", "1");
    }
    let fabric: HeavensFabric = if cfg.use_mock {
        build_default_fabric(&cfg.master_secret)
    } else if cfg.use_cloudflare {
        let cf_cfg = load_cloudflare_backend_from_env()
            .map_err(|e| format!("cloudflare configuration error: {e}"))?;
        if cf_cfg.coordination_url.is_some()
            && cf_cfg
                .internal_secret
                .as_deref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
        {
            return Err(
                "GALXAI_INTERNAL_SECRET is required when GALXAI_CF_COORDINATION_URL is set".into(),
            );
        }
        build_production_fabric_with_cloudflare(
            &cfg.master_secret,
            cfg.data_dir.as_deref(),
            cfg.allow_loopback_http,
            &cf_cfg,
        )?
    } else {
        build_production_fabric_with_redis(
            &cfg.master_secret,
            cfg.data_dir.as_deref(),
            cfg.allow_loopback_http,
            cfg.redis_url.as_deref(),
        )?
    };

    for (tenant_id, token) in &cfg.bootstrap_tenants {
        fabric.ledger.register_tenant_token(tenant_id, token);
    }

    if fabric.ledger.has_cloudflare() {
        match fabric.ledger.hydrate_startup_from_cloudflare().await {
            Ok(n) => {
                println!("Hydrated {n} control-plane records from Cloudflare D1.");
                if n > 0 {
                    let _ = fabric.recover_on_startup();
                }
            }
            Err(e) => eprintln!("WARN: Cloudflare D1 startup hydration failed: {e}"),
        }
        let has_internal_secret = std::env::var("GALXAI_INTERNAL_SECRET")
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if !has_internal_secret {
            return Err(
                "GALXAI_INTERNAL_SECRET is required when running with --cloudflare so /internal/execute is authenticated".into(),
            );
        }
    }

    let _redis_sub_handle = if cfg.role.runs_gateway() {
        fabric.stream_hub.spawn_redis_subscriber()
    } else {
        None
    };
    let _ = fabric.cms_bridge.start_coherence_subscriber();
    let _ = fabric.cms_ops.start_coherence_subscriber();

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let mut worker_handles = Vec::new();
    if cfg.role.runs_worker() {
        let poll_distributed_queue = !cfg.use_cloudflare
            || std::env::var("GALXAI_CF_HTTP_QUEUE_POLL").ok().as_deref() == Some("1");
        for worker_idx in 0..cfg.workers {
            let f = fabric.clone();
            let mut rx = shutdown_rx.clone();
            worker_handles.push(tokio::spawn(async move {
                loop {
                    let pull_distributed = f.queue.is_distributed() && poll_distributed_queue;
                    if !f.queue.is_distributed() || pull_distributed {
                        match AssertUnwindSafe(f.process_next_queue_item_async())
                            .catch_unwind()
                            .await
                        {
                            Ok(Ok(Some(_))) => continue,
                            Ok(Ok(None)) => {}
                            Ok(Err(e)) => {
                                eprintln!("worker-{worker_idx} run execution error: {e}");
                            }
                            Err(_) => {
                                eprintln!("worker-{worker_idx} panicked during run execution; recovering loop");
                            }
                        }
                    }
                    if *rx.borrow() {
                        break;
                    }
                    tokio::select! {
                        _ = f.queue.notified() => {}
                        _ = tokio::time::sleep(Duration::from_millis(75)), if pull_distributed => {}
                        _ = rx.changed() => {
                            if *rx.borrow() {
                                break;
                            }
                        }
                    }
                }
            }));
        }
    }

    let outbox_handle = if cfg.role.runs_gateway() {
        let outbox_fabric = fabric.clone();
        let mut outbox_rx = shutdown_rx.clone();
        Some(tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(2));
            loop {
                tokio::select! {
                    _ = interval.tick() => {
                        let _ = outbox_fabric.flush_pending_outbox();
                    }
                    _ = outbox_rx.changed() => {
                        if *outbox_rx.borrow() {
                            break;
                        }
                    }
                }
            }
        }))
    } else {
        None
    };

    if cfg.role.runs_gateway() {
        let listener = tokio::net::TcpListener::bind(&cfg.bind).await?;
        println!(
            "GALXAI {} server listening on http://{} (role={}, runtime={}, workers={}, persistent={}, redis={})",
            if cfg.local { "local" } else { "production" },
            cfg.bind,
            cfg.role.as_str(),
            if cfg.use_mock {
                "mock"
            } else {
                "heav3ns-micro"
            },
            cfg.workers,
            cfg.data_dir.is_some(),
            cfg.redis_url.is_some()
        );

        let app = build_router(fabric.clone());
        axum::serve(listener, app)
            .with_graceful_shutdown(wait_for_shutdown_signal())
            .await?;
    } else {
        println!(
            "GALXAI worker pool running (role=worker, runtime={}, workers={}, persistent={}, redis={})",
            if cfg.use_mock {
                "mock"
            } else {
                "heav3ns-micro"
            },
            cfg.workers,
            cfg.data_dir.is_some(),
            cfg.redis_url.is_some()
        );
        wait_for_shutdown_signal().await;
    }

    let _ = shutdown_tx.send(true);
    fabric.single_flight.shutdown();
    let _ = tokio::time::timeout(Duration::from_secs(10), async {
        for h in worker_handles {
            let _ = h.await;
        }
        if let Some(h) = outbox_handle {
            let _ = h.await;
        }
    })
    .await;
    let _ = fabric.flush_pending_outbox();
    fabric.ledger.compact();

    Ok(())
}

async fn run_smoke_cli(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let mut provider_str = "openai".to_string();
    let mut endpoint: Option<String> = None;
    let mut model: Option<String> = None;
    let mut allow_loopback = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--provider" => {
                i += 1;
                provider_str = args
                    .get(i)
                    .ok_or("--provider requires openai|anthropic|gemini")?
                    .clone();
            }
            "--endpoint" => {
                i += 1;
                endpoint = Some(args.get(i).ok_or("--endpoint requires a URL")?.clone());
            }
            "--model" => {
                i += 1;
                model = Some(args.get(i).ok_or("--model requires a model name")?.clone());
            }
            "--allow-loopback-http" => {
                allow_loopback = true;
            }
            other => return Err(format!("unknown smoke flag: {other}").into()),
        }
        i += 1;
    }

    let (provider_kind, env_var, default_model) = match provider_str.to_ascii_lowercase().as_str() {
        "openai" => (ProviderKind::OpenAI, "OPENAI_API_KEY", "gpt-4o-mini"),
        "anthropic" => (
            ProviderKind::Anthropic,
            "ANTHROPIC_API_KEY",
            "claude-3-5-haiku-latest",
        ),
        "google" | "gemini" => (ProviderKind::Google, "GEMINI_API_KEY", "gemini-2.0-flash"),
        other => return Err(format!("unsupported smoke provider '{other}'").into()),
    };

    let api_key = std::env::var(env_var)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("{env_var} is not set in the environment"))?;

    let registry = ProviderAdapterRegistry::with_heav3ns_runtime(allow_loopback);
    let mut provider_config = HashMap::new();
    if let Some(ep) = endpoint {
        provider_config.insert("endpoint".to_string(), ep);
    }
    let req = ProviderRequest {
        provider: provider_kind,
        model: model.unwrap_or_else(|| default_model.to_string()),
        api_key,
        input: vec![ChatMessage {
            role: "user".to_string(),
            content: "Reply with the single word: PONG".to_string(),
        }],
        stream: true,
    };

    let outcome = registry.execute_async(&req, &provider_config, None).await?;
    println!(
        "SMOKE OK (provider={:?}, model={}, tokens={}): {}",
        provider_kind,
        req.model,
        outcome.usage.total_tokens,
        outcome.full_text.trim()
    );
    Ok(())
}

async fn wait_for_shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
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
            application_id: None,
            tenant_application_id: None,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_serve_config_local_sets_defaults() {
        let args = vec!["--local".to_string()];
        let cfg = parse_serve_config(&args).expect("--local should succeed without env secrets");
        assert!(cfg.local);
        assert!(!cfg.use_cloudflare);
        assert!(cfg.allow_loopback_http);
        assert_eq!(cfg.data_dir, Some(PathBuf::from(".galxai-local/data")));
        assert_eq!(
            cfg.bootstrap_tenants,
            vec![("tenant_A".to_string(), "tok_tenant_a_secret".to_string())]
        );
        assert!(!cfg.master_secret.is_empty());
    }

    #[test]
    fn parse_serve_config_rejects_local_and_cloudflare_together() {
        let args = vec!["--local".to_string(), "--cloudflare".to_string()];
        let err = parse_serve_config(&args)
            .err()
            .expect("--local and --cloudflare must be mutually exclusive");
        assert!(err.contains("mutually exclusive"));
    }

    #[test]
    fn parse_serve_config_rejects_cloudflare_and_redis_together() {
        let args = vec![
            "--cloudflare".to_string(),
            "--redis-url".to_string(),
            "redis://127.0.0.1:6379".to_string(),
            "--master-secret".to_string(),
            "test-secret-0123456789".to_string(),
        ];
        let err = parse_serve_config(&args)
            .err()
            .expect("--cloudflare must reject --redis-url in production");
        assert!(err.contains("Cloudflare-native"));
    }
}
