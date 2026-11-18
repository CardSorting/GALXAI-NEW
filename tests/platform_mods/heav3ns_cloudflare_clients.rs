// [LAYER: UI]
use chrono::Utc;
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use galxai::build_production_fabric;
use galxai::domain::{
    Capability, ChatMessage, ModelEvidence, ProviderKind, RunStatus, RunSubmissionRequest,
    SelectionPolicy, WorkloadPool,
};

async fn spawn_mock_sse_server(
    response_http: String,
    request_counter: Arc<AtomicUsize>,
    delay_ms: u64,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let counter = Arc::clone(&request_counter);
            let resp = response_http.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let _ = socket.read(&mut buf).await;
                counter.fetch_add(1, Ordering::SeqCst);
                if delay_ms > 0 {
                    tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
                }
                let _ = socket.write_all(resp.as_bytes()).await;
                let _ = socket.flush().await;
                let _ = socket.shutdown().await;
            });
        }
    });
    format!("http://{addr}/v1")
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
                application_id: None,
                tenant_application_id: None,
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
                application_id: None,
                tenant_application_id: None,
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
