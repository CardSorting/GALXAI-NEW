// [LAYER: UI]
use axum::{body::Body, http::Request};
use chrono::Utc;
use http_body_util::BodyExt;
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tower::ServiceExt;

use galxai::api::build_router;
use galxai::build_production_fabric;
use galxai::domain::{
    Capability, ChatMessage, ModelEvidence, ProviderKind, RunStatus, RunSubmissionRequest,
    SelectionPolicy, WorkloadPool,
};
use galxai::providers::validate_provider_endpoint;

async fn spawn_mock_sse_server_chunked(
    chunks: Vec<String>,
    request_counter: Arc<AtomicUsize>,
    delay_ms: u64,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let counter = Arc::clone(&request_counter);
            let parts = chunks.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let _ = socket.read(&mut buf).await;
                counter.fetch_add(1, Ordering::SeqCst);
                if delay_ms > 0 {
                    tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
                }
                for (idx, part) in parts.iter().enumerate() {
                    if idx > 0 {
                        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                    }
                    let _ = socket.write_all(part.as_bytes()).await;
                    let _ = socket.flush().await;
                }
                let _ = socket.shutdown().await;
            });
        }
    });
    format!("http://{addr}/v1")
}

async fn spawn_mock_sse_server(
    response_http: String,
    request_counter: Arc<AtomicUsize>,
    delay_ms: u64,
) -> String {
    spawn_mock_sse_server_chunked(vec![response_http], request_counter, delay_ms).await
}

fn setup_tenant_pool(
    fabric: &galxai::execution::HeavensFabric,
    tenant_id: &str,
    token: &str,
    endpoint: &str,
    extra_cfg: HashMap<String, String>,
) {
    fabric.ledger.register_tenant_token(tenant_id, token);
    let mut cfg = extra_cfg;
    cfg.insert("endpoint".to_string(), endpoint.to_string());
    fabric
        .shard_registry
        .register_shard(
            tenant_id,
            "shard_live_1",
            ProviderKind::OpenAI,
            "sk-live-secret-tenant-key-9999",
            4,
            vec![ModelEvidence {
                model_id: "gpt-4o".to_string(),
                capabilities: [Capability::Reasoning, Capability::Streaming]
                    .into_iter()
                    .collect(),
                verified_at: Utc::now(),
                expires_at: None,
            }],
            cfg,
        )
        .unwrap();

    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_default".to_string(),
            tenant_id: tenant_id.to_string(),
            name: "Default Pool".to_string(),
            required_capabilities: BTreeSet::new(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec!["shard_live_1".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 4,
        })
        .unwrap();
}

#[tokio::test]
async fn test_heav3ns_micro_live_sse_streaming_and_joyride_reuse() {
    let chunk1 = "data: {\"choices\":[{\"delta\":{\"content\":\"Hello \"}}]}\n\n";
    let chunk2 = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"Zenith!\"}}]}\n\n",
        "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":12,\"completion_tokens\":5,\"total_tokens\":17}}\n\n",
        "data: [DONE]\n\n"
    );
    let total_len = chunk1.len() + chunk2.len();
    let headers = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {total_len}\r\nConnection: close\r\n\r\n"
    );
    let hits = Arc::new(AtomicUsize::new(0));
    let endpoint = spawn_mock_sse_server_chunked(
        vec![format!("{headers}{chunk1}"), chunk2.to_string()],
        Arc::clone(&hits),
        0,
    )
    .await;

    let fabric = build_production_fabric("test-master-secret-v1", None, true).unwrap();
    setup_tenant_pool(
        &fabric,
        "tenant_live",
        "tok_live",
        &endpoint,
        HashMap::new(),
    );

    let req = RunSubmissionRequest {
        model: "gpt-4o".to_string(),
        provider: Some(ProviderKind::OpenAI),
        pool_id: None,
        required_capabilities: vec![Capability::Reasoning],
        input: vec![ChatMessage {
            role: "user".to_string(),
            content: "Say hello".to_string(),
        }],
        stream: true,
        application_id: None,
        tenant_application_id: None,
    };

    let sub1 = fabric.submit_run("tenant_live", None, req.clone()).unwrap();
    let settled1 = fabric
        .process_next_queue_item_async()
        .await
        .unwrap()
        .expect("run 1 should execute");
    assert_eq!(settled1.status, RunStatus::Succeeded);
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    let result1 = fabric.retrieve_result("tenant_live", &sub1.run_id).unwrap();
    assert_eq!(result1.output_text, "Hello Zenith!");
    assert_eq!(result1.usage.prompt_tokens, 12);
    assert_eq!(result1.usage.completion_tokens, 5);

    let events1 = fabric
        .replay_events("tenant_live", &sub1.run_id, None)
        .unwrap();
    let delta_texts: Vec<String> = events1
        .iter()
        .filter(|e| e.event == "response.delta")
        .filter_map(|e| {
            e.data
                .get("text")
                .and_then(|v| v.as_str())
                .map(String::from)
        })
        .collect();
    assert_eq!(delta_texts, vec!["Hello ", "Zenith!"]);

    // Second identical submission must hit JoyRide cache with 0 additional HTTP hits
    let sub2 = fabric.submit_run("tenant_live", None, req).unwrap();
    assert_eq!(sub2.run_status, RunStatus::Succeeded);
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    assert_eq!(fabric.efficiency_metrics().operations_avoided, 1);
}

#[tokio::test]
async fn test_heav3ns_micro_rate_limit_cooldown_and_secret_redaction() {
    let err_json =
        r#"{"error":{"message":"Rate limit hit for key sk-live-secret-tenant-key-9999"}}"#;
    let http_resp = format!(
        "HTTP/1.1 429 Too Many Requests\r\nContent-Type: application/json\r\nRetry-After: 30\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        err_json.len(),
        err_json
    );
    let hits = Arc::new(AtomicUsize::new(0));
    let endpoint = spawn_mock_sse_server(http_resp, Arc::clone(&hits), 0).await;

    let fabric = build_production_fabric("test-master-secret-v1", None, true).unwrap();
    setup_tenant_pool(&fabric, "tenant_rl", "tok_rl", &endpoint, HashMap::new());

    let sub = fabric
        .submit_run(
            "tenant_rl",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: None,
                required_capabilities: vec![],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Trigger rate limit".to_string(),
                }],
                stream: true,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();

    let err = fabric
        .process_next_queue_item_async()
        .await
        .expect_err("429 should fail run");
    assert!(err.to_string().contains("429"));

    let run = fabric
        .ledger
        .get_run_for_tenant("tenant_rl", &sub.run_id)
        .unwrap();
    assert_eq!(run.status, RunStatus::Failed);
    let err_msg = run.error_message.unwrap_or_default();
    assert!(
        !err_msg.contains("sk-live-secret-tenant-key-9999"),
        "secret key leaked into run error_message: {err_msg}"
    );

    let shard = fabric
        .ledger
        .get_shard_for_tenant("tenant_rl", "shard_live_1")
        .unwrap();
    assert_eq!(
        shard.availability,
        galxai::domain::ShardAvailability::Cooldown
    );
}

#[tokio::test]
async fn test_heav3ns_micro_timeout_marks_unknown_without_blind_retry() {
    let hits = Arc::new(AtomicUsize::new(0));
    let endpoint = spawn_mock_sse_server(
        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}".to_string(),
        Arc::clone(&hits),
        1_800,
    )
    .await;

    let fabric = build_production_fabric("test-master-secret-v1", None, true).unwrap();
    let mut cfg = HashMap::new();
    cfg.insert("timeout_ms".to_string(), "1000".to_string());
    setup_tenant_pool(&fabric, "tenant_to", "tok_to", &endpoint, cfg);

    let sub = fabric
        .submit_run(
            "tenant_to",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: None,
                required_capabilities: vec![],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Slow request".to_string(),
                }],
                stream: true,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();

    let err = fabric
        .process_next_queue_item_async()
        .await
        .expect_err("timeout should return error");
    assert!(err.to_string().contains("timed out"));

    let run = fabric
        .ledger
        .get_run_for_tenant("tenant_to", &sub.run_id)
        .unwrap();
    assert_eq!(run.status, RunStatus::Unknown);
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[test]
fn test_ssrf_and_cleartext_endpoint_validation() {
    assert!(validate_provider_endpoint("https://api.openai.com/v1", false).is_ok());
    assert!(validate_provider_endpoint("http://api.openai.com/v1", false).is_err());
    assert!(validate_provider_endpoint("https://169.254.169.254/latest/meta-data", true).is_err());
    assert!(validate_provider_endpoint("https://10.0.0.5/v1", true).is_err());
    assert!(validate_provider_endpoint("https://metadata.google.internal/v1", true).is_err());
    assert!(validate_provider_endpoint("http://127.0.0.1:11434/v1", false).is_err());
    assert!(validate_provider_endpoint("http://127.0.0.1:11434/v1", true).is_ok());
}

#[tokio::test]
async fn test_durable_persistence_and_crash_recovery_across_restart() {
    let temp_dir =
        std::env::temp_dir().join(format!("galxai-persist-test-{}", uuid::Uuid::new_v4()));
    let json_body = r#"{"choices":[{"message":{"content":"Recovered!"}}],"usage":{"prompt_tokens":4,"completion_tokens":2,"total_tokens":6}}"#;
    let http_resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        json_body.len(),
        json_body
    );
    let hits = Arc::new(AtomicUsize::new(0));
    let endpoint = spawn_mock_sse_server(http_resp, Arc::clone(&hits), 0).await;

    let run_id = {
        let fabric1 = build_production_fabric("persist-secret-v1", Some(&temp_dir), true).unwrap();
        setup_tenant_pool(&fabric1, "tenant_p", "tok_p", &endpoint, HashMap::new());
        let sub = fabric1
            .submit_run(
                "tenant_p",
                Some("idem_restart_1".to_string()),
                RunSubmissionRequest {
                    model: "gpt-4o".to_string(),
                    provider: Some(ProviderKind::OpenAI),
                    pool_id: None,
                    required_capabilities: vec![],
                    input: vec![ChatMessage {
                        role: "user".to_string(),
                        content: "Persist me".to_string(),
                    }],
                    stream: true,
                    application_id: None,
                    tenant_application_id: None,
                },
            )
            .unwrap();
        sub.run_id
    };

    // Reopen from disk — unclaimed Dispatched run must be auto-requeued by recover_on_startup
    let fabric2 = build_production_fabric("persist-secret-v1", Some(&temp_dir), true).unwrap();
    assert_eq!(fabric2.queue.len(), 1);

    let settled = fabric2
        .process_next_queue_item_async()
        .await
        .unwrap()
        .expect("requeued run should complete after restart");
    assert_eq!(settled.run_id, run_id);
    assert_eq!(settled.status, RunStatus::Succeeded);

    let res = fabric2.retrieve_result("tenant_p", &run_id).unwrap();
    assert_eq!(res.output_text, "Recovered!");

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_healthz_readyz_and_sse_gateway_endpoints() {
    let fabric = build_production_fabric("gateway-secret-v1", None, true).unwrap();
    let app = build_router(fabric);

    let health_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/healthz")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(health_resp.status(), 200);
    let health_bytes = health_resp.into_body().collect().await.unwrap().to_bytes();
    let health_json: serde_json::Value = serde_json::from_slice(&health_bytes).unwrap();
    assert_eq!(health_json["runtime"], "heav3ns-micro");

    let ready_resp = app
        .oneshot(
            Request::builder()
                .uri("/readyz")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ready_resp.status(), 200);
}

#[test]
fn test_d1_wal_compaction_and_partial_tail_crash_resilience() {
    use galxai::ledger::D1Ledger;
    use std::io::Write;

    let temp_dir = std::env::temp_dir().join(format!("galxai-wal-test-{}", uuid::Uuid::new_v4()));
    {
        let ledger = D1Ledger::open(&temp_dir).unwrap();
        for i in 0..263 {
            ledger.register_tenant_token(&format!("tenant_{i}"), &format!("tok_{i}"));
        }
    }

    // Simulate a torn/partial WAL write from a crash mid-line
    let wal_path = temp_dir.join("d1_wal.jsonl");
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(&wal_path)
        .unwrap();
    writeln!(f, "{{\"RegisterTenantToken\":{{\"tenant_id\":\"torn\"").unwrap();

    let reopened = D1Ledger::open(&temp_dir).unwrap();
    for i in 0..263 {
        assert_eq!(
            reopened.authenticate_token(&format!("tok_{i}")).unwrap(),
            format!("tenant_{i}")
        );
    }

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_r2_shared_directory_read_through_across_instances() {
    use galxai::domain::RunEvent;
    use galxai::storage::R2ObjectStore;

    let temp_dir = std::env::temp_dir().join(format!("galxai-r2-test-{}", uuid::Uuid::new_v4()));
    let r2_worker = R2ObjectStore::open(&temp_dir).unwrap();
    let r2_gateway = R2ObjectStore::open(&temp_dir).unwrap();

    r2_worker
        .store_input(
            "t_shared",
            "run_shared",
            &[ChatMessage {
                role: "user".to_string(),
                content: "hello shared".to_string(),
            }],
        )
        .unwrap();
    r2_worker
        .store_event_segment(
            "t_shared",
            "run_shared",
            &RunEvent {
                id: 1,
                event: "token.delta".to_string(),
                data: serde_json::json!({"text": "hi"}),
                created_at: chrono::Utc::now(),
            },
        )
        .unwrap();

    let loaded_in = r2_gateway.load_input("t_shared", "run_shared").unwrap();
    assert_eq!(loaded_in[0].content, "hello shared");

    let replayed = r2_gateway
        .list_event_segments("t_shared", "run_shared", None)
        .unwrap();
    assert_eq!(replayed.len(), 1);
    assert_eq!(replayed[0].data["text"], "hi");

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_heav3ns_micro_in_stream_sse_error_triggers_cooldown_and_redacts_secret() {
    let sse_body = concat!(
        "event: error\n",
        "data: {\"type\":\"error\",\"error\":{\"type\":\"rate_limit_error\",\"message\":\"Rate limit for sk-live-secret-tenant-key-9999\"}}\n\n"
    );
    let http_resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        sse_body.len(),
        sse_body
    );
    let hits = Arc::new(AtomicUsize::new(0));
    let endpoint = spawn_mock_sse_server(http_resp, Arc::clone(&hits), 0).await;

    let fabric = build_production_fabric("test-master-secret-v1", None, true).unwrap();
    setup_tenant_pool(
        &fabric,
        "tenant_sse_err",
        "tok_sse_err",
        &endpoint,
        HashMap::new(),
    );

    let sub = fabric
        .submit_run(
            "tenant_sse_err",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: None,
                required_capabilities: vec![],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Trigger in-stream SSE error".to_string(),
                }],
                stream: true,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();

    let err = fabric
        .process_next_queue_item_async()
        .await
        .expect_err("in-stream SSE error should fail run");
    assert!(err.to_string().contains("SSE stream error"));

    let run = fabric
        .ledger
        .get_run_for_tenant("tenant_sse_err", &sub.run_id)
        .unwrap();
    assert_eq!(run.status, RunStatus::Failed);
    let err_msg = run.error_message.unwrap_or_default();
    assert!(
        !err_msg.contains("sk-live-secret-tenant-key-9999"),
        "secret leaked in SSE error: {err_msg}"
    );

    let shard = fabric
        .ledger
        .get_shard_for_tenant("tenant_sse_err", "shard_live_1")
        .unwrap();
    assert_eq!(
        shard.availability,
        galxai::domain::ShardAvailability::Cooldown
    );
}

#[tokio::test]
async fn test_heav3ns_micro_blocks_loopback_default_endpoint_when_disallowed() {
    let fabric = build_production_fabric("test-master-secret-v1", None, false).unwrap();
    let mut cfg = HashMap::new();
    cfg.insert("provider_id".to_string(), "ollama".to_string());
    setup_tenant_pool(&fabric, "tenant_ssrf", "tok_ssrf", "", cfg);

    let _sub = fabric
        .submit_run(
            "tenant_ssrf",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: None,
                required_capabilities: vec![],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Probe loopback".to_string(),
                }],
                stream: true,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();

    let err = fabric
        .process_next_queue_item_async()
        .await
        .expect_err("loopback default endpoint must be rejected when allow_loopback_http=false");
    assert!(err.to_string().contains("cleartext http://"));
}
