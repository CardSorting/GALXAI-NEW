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

async fn spawn_mock_resp2_redis() -> String {
    use std::collections::VecDeque;
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::sync::{broadcast, Mutex};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let queues: Arc<Mutex<HashMap<String, VecDeque<Vec<u8>>>>> =
        Arc::new(Mutex::new(HashMap::new()));
    let (pub_tx, _) = broadcast::channel::<(String, Vec<u8>)>(256);

    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                break;
            };
            let queues = Arc::clone(&queues);
            let pub_tx = pub_tx.clone();
            tokio::spawn(async move {
                let (reader_half, mut writer_half) = stream.into_split();
                let mut reader = BufReader::new(reader_half);
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).await.unwrap_or(0) == 0 {
                        break;
                    }
                    let count: usize = header
                        .trim()
                        .strip_prefix('*')
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0);
                    if count == 0 {
                        break;
                    }
                    let mut args = Vec::with_capacity(count);
                    for _ in 0..count {
                        let mut len_line = String::new();
                        if reader.read_line(&mut len_line).await.unwrap_or(0) == 0 {
                            return;
                        }
                        let len: usize = len_line
                            .trim()
                            .strip_prefix('$')
                            .and_then(|s| s.parse().ok())
                            .unwrap_or(0);
                        let mut buf = vec![0u8; len + 2];
                        if reader.read_exact(&mut buf).await.is_err() {
                            return;
                        }
                        buf.truncate(len);
                        args.push(buf);
                    }
                    let cmd = String::from_utf8_lossy(&args[0]).to_ascii_uppercase();
                    match cmd.as_str() {
                        "PING" => {
                            let _ = writer_half.write_all(b"+PONG\r\n").await;
                        }
                        "RPUSH" if args.len() >= 3 => {
                            let key = String::from_utf8_lossy(&args[1]).into_owned();
                            let mut q = queues.lock().await;
                            let entry = q.entry(key).or_default();
                            entry.push_back(args[2].clone());
                            let resp = format!(":{}\r\n", entry.len());
                            let _ = writer_half.write_all(resp.as_bytes()).await;
                        }
                        "LPOP" if args.len() >= 2 => {
                            let key = String::from_utf8_lossy(&args[1]).into_owned();
                            let mut q = queues.lock().await;
                            if let Some(val) = q.get_mut(&key).and_then(|d| d.pop_front()) {
                                let hdr = format!("${}\r\n", val.len());
                                let _ = writer_half.write_all(hdr.as_bytes()).await;
                                let _ = writer_half.write_all(&val).await;
                                let _ = writer_half.write_all(b"\r\n").await;
                            } else {
                                let _ = writer_half.write_all(b"$-1\r\n").await;
                            }
                        }
                        "PUBLISH" if args.len() >= 3 => {
                            let chan = String::from_utf8_lossy(&args[1]).into_owned();
                            let _ = pub_tx.send((chan, args[2].clone()));
                            let _ = writer_half.write_all(b":1\r\n").await;
                        }
                        "PSUBSCRIBE" if args.len() >= 2 => {
                            let pat = args[1].clone();
                            let mut sub_rx = pub_tx.subscribe();
                            let _ = writer_half.write_all(b"*3\r\n$10\r\npsubscribe\r\n").await;
                            let _ = writer_half
                                .write_all(format!("${}\r\n", pat.len()).as_bytes())
                                .await;
                            let _ = writer_half.write_all(&pat).await;
                            let _ = writer_half.write_all(b"\r\n:1\r\n").await;
                            while let Ok((chan, payload)) = sub_rx.recv().await {
                                let mut out = Vec::new();
                                out.extend_from_slice(b"*4\r\n$8\r\npmessage\r\n");
                                out.extend_from_slice(format!("${}\r\n", pat.len()).as_bytes());
                                out.extend_from_slice(&pat);
                                out.extend_from_slice(b"\r\n");
                                out.extend_from_slice(format!("${}\r\n", chan.len()).as_bytes());
                                out.extend_from_slice(chan.as_bytes());
                                out.extend_from_slice(b"\r\n");
                                out.extend_from_slice(format!("${}\r\n", payload.len()).as_bytes());
                                out.extend_from_slice(&payload);
                                out.extend_from_slice(b"\r\n");
                                if writer_half.write_all(&out).await.is_err() {
                                    break;
                                }
                            }
                            return;
                        }
                        _ => {
                            let _ = writer_half.write_all(b"-ERR unsupported\r\n").await;
                        }
                    }
                }
            });
        }
    });
    format!("redis://{addr}")
}

#[tokio::test]
async fn test_multi_replica_gateway_worker_via_mock_redis() {
    use galxai::build_production_fabric_with_redis;

    let temp_dir = std::env::temp_dir().join(format!("galxai-dist-test-{}", uuid::Uuid::new_v4()));
    let redis_url = spawn_mock_resp2_redis().await;
    let sse_body = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"Cross\"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"Replica\"}}]}\n\n",
        "data: [DONE]\n\n"
    );
    let http_resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        sse_body.len(),
        sse_body
    );
    let hits = Arc::new(AtomicUsize::new(0));
    let endpoint = spawn_mock_sse_server(http_resp, Arc::clone(&hits), 0).await;

    let gateway =
        build_production_fabric_with_redis("dist-secret", Some(&temp_dir), true, Some(&redis_url))
            .unwrap();
    let _sub_task = gateway.stream_hub.spawn_redis_subscriber();
    setup_tenant_pool(&gateway, "tenant_d", "tok_d", &endpoint, HashMap::new());

    let worker =
        build_production_fabric_with_redis("dist-secret", Some(&temp_dir), true, Some(&redis_url))
            .unwrap();

    // Give PSUBSCRIBE handshake a moment to register
    tokio::time::sleep(std::time::Duration::from_millis(40)).await;

    let sub = gateway
        .submit_run(
            "tenant_d",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: None,
                required_capabilities: vec![],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "distributed test".to_string(),
                }],
                stream: true,
            },
        )
        .unwrap();

    let mut rx = gateway.stream_hub.subscribe("tenant_d", &sub.run_id);

    // Wait briefly for spawned RPUSH from enqueue()
    let mut processed = None;
    for _ in 0..20 {
        if let Some(done) = worker.process_next_queue_item_async().await.unwrap() {
            processed = Some(done);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let settled = processed.expect("worker should dequeue and complete run from Redis");
    assert_eq!(settled.status, RunStatus::Succeeded);

    let mut received_events = Vec::new();
    while let Ok(Ok(ev)) =
        tokio::time::timeout(std::time::Duration::from_millis(250), rx.recv()).await
    {
        let is_term = ev.event == "run.completed" || ev.event == "run.failed";
        received_events.push(ev);
        if is_term {
            break;
        }
    }
    assert!(received_events.iter().any(|e| e.event == "run.completed"));

    gateway.ledger.sync_from_disk();
    let res = gateway.retrieve_result("tenant_d", &sub.run_id).unwrap();
    assert_eq!(res.output_text, "CrossReplica");

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_tier2_agent_engine_runtime_mode() {
    let json_body = r#"{"choices":[{"message":{"content":"AgentEngine OK"}}],"usage":{"prompt_tokens":5,"completion_tokens":3,"total_tokens":8}}"#;
    let http_resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        json_body.len(),
        json_body
    );
    let hits = Arc::new(AtomicUsize::new(0));
    let endpoint = spawn_mock_sse_server(http_resp, Arc::clone(&hits), 0).await;

    let fabric = build_production_fabric("agent-secret-v1", None, true).unwrap();
    let mut cfg = HashMap::new();
    cfg.insert("runtime".to_string(), "agent".to_string());
    cfg.insert("posture".to_string(), "plan".to_string());
    setup_tenant_pool(&fabric, "tenant_ag", "tok_ag", &endpoint, cfg);

    let sub = fabric
        .submit_run(
            "tenant_ag",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: None,
                required_capabilities: vec![],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Hello agent".to_string(),
                }],
                stream: false,
            },
        )
        .unwrap();

    let settled = fabric
        .process_next_queue_item_async()
        .await
        .unwrap()
        .expect("agent run should complete");
    assert_eq!(settled.status, RunStatus::Succeeded);
    let res = fabric.retrieve_result("tenant_ag", &sub.run_id).unwrap();
    assert_eq!(res.output_text, "AgentEngine OK");
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn test_cloudflare_native_d1_r2_queues_and_ai_gateway_clients() {
    use galxai::infrastructure::{
        CloudflareAiGateway, CloudflareD1Client, CloudflareQueueClient, CloudflareR2Client,
    };
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    // 1. Cloudflare AI Gateway endpoint rewriting
    let gw = CloudflareAiGateway::parse("acct_123/galxai-gw").unwrap();
    assert_eq!(
        gw.endpoint_for(ProviderKind::OpenAI),
        "https://gateway.ai.cloudflare.com/v1/acct_123/galxai-gw/openai"
    );
    assert_eq!(
        gw.endpoint_for(ProviderKind::Anthropic),
        "https://gateway.ai.cloudflare.com/v1/acct_123/galxai-gw/anthropic"
    );
    assert_eq!(
        gw.endpoint_for(ProviderKind::Google),
        "https://gateway.ai.cloudflare.com/v1/acct_123/galxai-gw/google-ai-studio/v1beta"
    );

    // 2. Mock Cloudflare API server (handles D1 query, Queues push/pull/ack, and R2 SigV4 PUT/GET)
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://{addr}");
    let r2_store = Arc::new(tokio::sync::Mutex::new(HashMap::<String, Vec<u8>>::new()));
    let r2_store_srv = Arc::clone(&r2_store);
    let saw_sigv4 = Arc::new(AtomicUsize::new(0));
    let saw_sigv4_srv = Arc::clone(&saw_sigv4);

    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let r2_store = Arc::clone(&r2_store_srv);
            let saw_sigv4 = Arc::clone(&saw_sigv4_srv);
            tokio::spawn(async move {
                let mut buf = vec![0u8; 65536];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let raw = &buf[..n];
                let head_end = raw
                    .windows(4)
                    .position(|w| w == b"\r\n\r\n")
                    .map(|p| p + 4)
                    .unwrap_or(raw.len());
                let head = String::from_utf8_lossy(&raw[..head_end]);
                let body = &raw[head_end..];
                let first_line = head.lines().next().unwrap_or("");
                let mut parts = first_line.split_whitespace();
                let method = parts.next().unwrap_or("");
                let path = parts.next().unwrap_or("");

                let (status, ctype, resp_body): (&str, &str, Vec<u8>) = if path
                    .contains("/d1/database/")
                {
                    let b = br#"{"success":true,"errors":[],"result":[{"results":[{"run_id":"run_cf_1"}]}]}"#.to_vec();
                    ("200 OK", "application/json", b)
                } else if path.ends_with("/messages/pull") {
                    let b = br#"{"success":true,"result":{"messages":[{"id":"m1","lease_id":"lease_1","body":{"run_id":"run_cf_1"},"attempts":1}]}}"#.to_vec();
                    ("200 OK", "application/json", b)
                } else if path.contains("/queues/") {
                    (
                        "200 OK",
                        "application/json",
                        br#"{"success":true}"#.to_vec(),
                    )
                } else if path.starts_with("/galxai-r2/") {
                    if head.contains("AWS4-HMAC-SHA256")
                        && head.to_ascii_lowercase().contains("x-amz-date:")
                    {
                        saw_sigv4.fetch_add(1, Ordering::SeqCst);
                    }
                    if method == "PUT" {
                        r2_store
                            .lock()
                            .await
                            .insert(path.to_string(), body.to_vec());
                        ("200 OK", "text/plain", b"ok".to_vec())
                    } else if method == "GET" {
                        if let Some(val) = r2_store.lock().await.get(path).cloned() {
                            ("200 OK", "application/octet-stream", val)
                        } else {
                            ("404 Not Found", "text/plain", b"not found".to_vec())
                        }
                    } else {
                        ("200 OK", "text/plain", Vec::new())
                    }
                } else {
                    ("404 Not Found", "text/plain", b"unknown".to_vec())
                };

                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    resp_body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
                let _ = stream.write_all(&resp_body).await;
            });
        }
    });

    let d1 = CloudflareD1Client::with_base_url(&base_url, "acct_1", "db_1", "tok_cf");
    let rows = d1
        .query("SELECT run_id FROM execution_runs", vec![])
        .await
        .unwrap();
    assert_eq!(rows[0]["run_id"], "run_cf_1");

    let q = CloudflareQueueClient::with_base_url(&base_url, "acct_1", "q_1", "tok_cf");
    q.push_message(&serde_json::json!({"run_id": "run_cf_1"}))
        .await
        .unwrap();
    let pulled = q.pull_messages(5, 30_000).await.unwrap();
    assert_eq!(pulled.len(), 1);
    assert_eq!(pulled[0].lease_id, "lease_1");
    q.ack_messages(&[pulled[0].lease_id.clone()]).await.unwrap();

    let r2 = CloudflareR2Client::with_endpoint(&base_url, "galxai-r2", "r2_ak", "r2_sk");
    r2.put_object(
        "tenants/t1/runs/r1/result.json",
        b"{\"ok\":true}".to_vec(),
        "application/json",
    )
    .await
    .unwrap();
    let fetched = r2
        .get_object("tenants/t1/runs/r1/result.json")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fetched, b"{\"ok\":true}");
    assert!(saw_sigv4.load(Ordering::SeqCst) >= 2);
}
