// [LAYER: UI]
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Mutex;

use galxai::{
    build_production_fabric_with_cloudflare,
    domain::{
        Capability, ChatMessage, ModelEvidence, ProviderKind, RunStatus, RunSubmissionRequest,
        SelectionPolicy, WorkloadPool,
    },
    CloudflareBackendConfig,
};

async fn spawn_mock_openai_sse_server() -> String {
    let sse_body = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"Edge\"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"Cloudflare\"}}]}\n\n",
        "data: [DONE]\n\n"
    );
    let http_resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        sse_body.len(),
        sse_body
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let resp = http_resp.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf).await;
                let _ = stream.write_all(resp.as_bytes()).await;
            });
        }
    });
    format!("http://{addr}/v1")
}

#[tokio::test]
async fn test_end_to_end_fabric_with_cloudflare_queues_and_r2() {
    let openai_endpoint = spawn_mock_openai_sse_server().await;

    // Mock Cloudflare API (Queues push/pull/ack + R2 SigV4 PUT/GET)
    let cf_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let cf_addr = cf_listener.local_addr().unwrap();
    let cf_base = format!("http://{cf_addr}");

    let queue_msgs = Arc::new(Mutex::new(VecDeque::<serde_json::Value>::new()));
    let ack_count = Arc::new(AtomicUsize::new(0));
    let d1_count = Arc::new(AtomicUsize::new(0));
    let stream_count = Arc::new(AtomicUsize::new(0));
    let r2_objects = Arc::new(Mutex::new(HashMap::<String, Vec<u8>>::new()));

    let q_srv = Arc::clone(&queue_msgs);
    let ack_srv = Arc::clone(&ack_count);
    let d1_srv = Arc::clone(&d1_count);
    let stream_srv = Arc::clone(&stream_count);
    let r2_srv = Arc::clone(&r2_objects);

    tokio::spawn(async move {
        while let Ok((mut stream, _)) = cf_listener.accept().await {
            let q = Arc::clone(&q_srv);
            let acks = Arc::clone(&ack_srv);
            let d1 = Arc::clone(&d1_srv);
            let streams = Arc::clone(&stream_srv);
            let r2 = Arc::clone(&r2_srv);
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
                let first = head.lines().next().unwrap_or("");
                let mut parts = first.split_whitespace();
                let method = parts.next().unwrap_or("");
                let path = parts.next().unwrap_or("");

                let (status, ctype, resp_body): (&str, &str, Vec<u8>) =
                    if path.contains("/d1/database/") {
                        d1.fetch_add(1, Ordering::SeqCst);
                        (
                            "200 OK",
                            "application/json",
                            br#"{"success":true,"errors":[],"result":[{"results":[]}]}"#.to_vec(),
                        )
                    } else if path.ends_with("/publish") {
                        streams.fetch_add(1, Ordering::SeqCst);
                        ("200 OK", "text/plain", b"ok".to_vec())
                    } else if path.ends_with("/messages") && method == "POST" {
                        let v: serde_json::Value = serde_json::from_slice(body).unwrap();
                        q.lock().await.push_back(v["body"].clone());
                        (
                            "200 OK",
                            "application/json",
                            br#"{"success":true}"#.to_vec(),
                        )
                    } else if path.ends_with("/messages/pull") {
                        let maybe = q.lock().await.pop_front();
                        let msgs = match maybe {
                            Some(b) => vec![serde_json::json!({
                                "id": "msg_1",
                                "lease_id": "lease_cf_1",
                                "body": b,
                                "attempts": 1
                            })],
                            None => vec![],
                        };
                        let out = serde_json::to_vec(&serde_json::json!({
                            "success": true,
                            "result": { "messages": msgs }
                        }))
                        .unwrap();
                        ("200 OK", "application/json", out)
                    } else if path.ends_with("/messages/ack") {
                        acks.fetch_add(1, Ordering::SeqCst);
                        (
                            "200 OK",
                            "application/json",
                            br#"{"success":true}"#.to_vec(),
                        )
                    } else if path.starts_with("/galxai-r2/") {
                        if method == "PUT" {
                            r2.lock().await.insert(path.to_string(), body.to_vec());
                            ("200 OK", "text/plain", b"ok".to_vec())
                        } else if method == "GET" {
                            if let Some(val) = r2.lock().await.get(path).cloned() {
                                ("200 OK", "application/octet-stream", val)
                            } else {
                                ("404 Not Found", "text/plain", b"missing".to_vec())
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

    let temp_dir = std::env::temp_dir().join(format!("galxai-cf-e2e-{}", uuid::Uuid::new_v4()));
    let cf_cfg = CloudflareBackendConfig {
        account_id: "acct_cf_1".to_string(),
        api_token: "cf_tok_1".to_string(),
        d1_database_id: Some("db_cf_1".to_string()),
        d1_base_url: Some(cf_base.clone()),
        queue_id: Some("q_cf_1".to_string()),
        queue_base_url: Some(cf_base.clone()),
        r2_bucket: Some("galxai-r2".to_string()),
        r2_endpoint: Some(cf_base.clone()),
        r2_access_key_id: Some("r2_ak".to_string()),
        r2_secret_access_key: Some("r2_sk".to_string()),
        stream_hub_url: Some(format!("{cf_base}/stream")),
    };

    let fabric =
        build_production_fabric_with_cloudflare("cf-secret-v1", Some(&temp_dir), true, &cf_cfg)
            .unwrap();
    assert!(fabric.ledger.has_cloudflare());
    assert!(fabric.queue.has_cloudflare());
    assert!(fabric.r2.has_cloudflare());

    fabric.ledger.register_tenant_token("tenant_cf", "tok_cf");
    let mut provider_config = HashMap::new();
    provider_config.insert("endpoint".to_string(), openai_endpoint);
    let shard = fabric
        .shard_registry
        .register_shard(
            "tenant_cf",
            "shard_cf_1",
            ProviderKind::OpenAI,
            "sk-cf-test",
            4,
            vec![ModelEvidence {
                model_id: "gpt-4o".to_string(),
                capabilities: [Capability::Reasoning, Capability::Streaming]
                    .into_iter()
                    .collect(),
                verified_at: chrono::Utc::now(),
                expires_at: None,
            }],
            provider_config,
        )
        .unwrap();
    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_cf".to_string(),
            tenant_id: "tenant_cf".to_string(),
            name: "CF Pool".to_string(),
            required_capabilities: std::collections::BTreeSet::new(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec![shard.shard_id],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 4,
        })
        .unwrap();

    let sub = fabric
        .submit_run(
            "tenant_cf",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: Some("pool_cf".to_string()),
                required_capabilities: vec![],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Run on Cloudflare".to_string(),
                }],
                stream: true,
            },
        )
        .unwrap();

    // Poll until background RPUSH reaches mock Cloudflare Queue and worker completes + acks it
    let mut done = None;
    for _ in 0..20 {
        if let Some(run) = fabric.process_next_queue_item_async().await.unwrap() {
            done = Some(run);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let settled = done.expect("worker should pull from Cloudflare Queue and complete run");
    assert_eq!(settled.status, RunStatus::Succeeded);
    assert_eq!(ack_count.load(Ordering::SeqCst), 1);

    // Wait briefly for spawned R2 PUTs, D1 SQL mirrors, and StreamHubDO publishes
    tokio::time::sleep(std::time::Duration::from_millis(80)).await;
    assert!(d1_count.load(Ordering::SeqCst) >= 6);
    assert!(stream_count.load(Ordering::SeqCst) >= 3);
    let res = fabric.retrieve_result("tenant_cf", &sub.run_id).unwrap();
    assert_eq!(res.output_text, "EdgeCloudflare");

    let reader_r2 = galxai::storage::R2ObjectStore::with_cloudflare(
        None,
        Arc::new(galxai::infrastructure::CloudflareR2Client::with_endpoint(
            cf_cfg.r2_endpoint.unwrap(),
            "galxai-r2",
            "r2_ak",
            "r2_sk",
        )),
    )
    .unwrap();
    let remote_bytes = reader_r2
        .get_bytes_async(&format!(
            "tenants/tenant_cf/runs/{}/result.json",
            sub.run_id
        ))
        .await
        .unwrap();
    let remote_json: serde_json::Value = serde_json::from_slice(&remote_bytes).unwrap();
    assert_eq!(remote_json["output_text"], "EdgeCloudflare");

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_internal_execute_endpoint_for_cloudflare_container() {
    use axum::{body::Body, http::Request};
    use galxai::{api::build_router, build_production_fabric};
    use tower::ServiceExt;

    let openai_endpoint = spawn_mock_openai_sse_server().await;
    let fabric = build_production_fabric("cf-container-secret", None, true).unwrap();
    fabric.ledger.register_tenant_token("tenant_c", "tok_c");
    let mut cfg = HashMap::new();
    cfg.insert("endpoint".to_string(), openai_endpoint);
    let shard = fabric
        .shard_registry
        .register_shard(
            "tenant_c",
            "shard_c_1",
            ProviderKind::OpenAI,
            "sk-c-test",
            4,
            vec![ModelEvidence {
                model_id: "gpt-4o".to_string(),
                capabilities: [Capability::Reasoning, Capability::Streaming]
                    .into_iter()
                    .collect(),
                verified_at: chrono::Utc::now(),
                expires_at: None,
            }],
            cfg,
        )
        .unwrap();
    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_c".to_string(),
            tenant_id: "tenant_c".to_string(),
            name: "Container Pool".to_string(),
            required_capabilities: std::collections::BTreeSet::new(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec![shard.shard_id],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 4,
        })
        .unwrap();

    let sub = fabric
        .submit_run(
            "tenant_c",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: Some("pool_c".to_string()),
                required_capabilities: vec![],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Execute via /internal/execute".to_string(),
                }],
                stream: true,
            },
        )
        .unwrap();

    let (claimed, att_id) = fabric
        .ledger
        .claim_execution("tenant_c", &sub.run_id)
        .unwrap();
    assert_eq!(claimed.status, RunStatus::Streaming);

    let app = build_router(fabric.clone());
    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/internal/execute")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({
                        "tenant_id": "tenant_c",
                        "run_id": sub.run_id,
                        "attempt_id": att_id
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    let res = fabric.retrieve_result("tenant_c", &sub.run_id).unwrap();
    assert_eq!(res.output_text, "EdgeCloudflare");
}

#[tokio::test]
async fn test_cold_container_hydrates_from_cloudflare_d1_and_executes_via_internal_execute() {
    use axum::{body::Body, http::Request};
    use galxai::api::build_router;
    use tower::ServiceExt;

    let openai_endpoint = spawn_mock_openai_sse_server().await;

    // Stateful mock Cloudflare D1 + R2 backend shared between Producer Container A and Cold Container B
    let cf_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let cf_addr = cf_listener.local_addr().unwrap();
    let cf_base = format!("http://{cf_addr}");

    let d1_shards = Arc::new(Mutex::new(HashMap::<String, serde_json::Value>::new()));
    let d1_pools = Arc::new(Mutex::new(HashMap::<String, serde_json::Value>::new()));
    let d1_runs = Arc::new(Mutex::new(HashMap::<String, serde_json::Value>::new()));
    let r2_objects = Arc::new(Mutex::new(HashMap::<String, Vec<u8>>::new()));
    let stream_events = Arc::new(Mutex::new(Vec::<String>::new()));

    let shards_srv = Arc::clone(&d1_shards);
    let pools_srv = Arc::clone(&d1_pools);
    let runs_srv = Arc::clone(&d1_runs);
    let r2_srv = Arc::clone(&r2_objects);
    let stream_srv = Arc::clone(&stream_events);

    tokio::spawn(async move {
        while let Ok((mut stream, _)) = cf_listener.accept().await {
            let shards = Arc::clone(&shards_srv);
            let pools = Arc::clone(&pools_srv);
            let runs = Arc::clone(&runs_srv);
            let r2 = Arc::clone(&r2_srv);
            let streams = Arc::clone(&stream_srv);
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
                let first = head.lines().next().unwrap_or("");
                let mut parts = first.split_whitespace();
                let method = parts.next().unwrap_or("");
                let path = parts.next().unwrap_or("");

                let (status, ctype, resp_body): (&str, &str, Vec<u8>) =
                    if path.contains("/d1/database/") {
                        let q: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
                        let sql = q["sql"].as_str().unwrap_or("");
                        let params = q["params"].as_array().cloned().unwrap_or_default();
                        let mut results = Vec::new();
                        if sql.starts_with("INSERT OR REPLACE INTO shards") {
                            let sid = params[0].as_str().unwrap_or("").to_string();
                            shards.lock().await.insert(
                                sid.clone(),
                                serde_json::json!({
                                    "shard_id": params[0],
                                    "tenant_id": params[1],
                                    "provider": params[2],
                                    "max_concurrency": params[3],
                                    "credential_revision": params[4],
                                    "credential_nonce_hex": params[5],
                                    "credential_ciphertext_hex": params[6],
                                    "capabilities_json": params[7],
                                    "provider_config_json": params[8],
                                    "enabled": params[9],
                                    "cooldown_until": params[10],
                                }),
                            );
                        } else if sql.starts_with("INSERT OR REPLACE INTO workload_pools") {
                            let pid = params[0].as_str().unwrap_or("").to_string();
                            pools.lock().await.insert(
                                pid,
                                serde_json::json!({
                                    "pool_id": params[0],
                                    "tenant_id": params[1],
                                    "name": params[2],
                                    "required_capabilities_json": params[3],
                                    "supported_models_json": params[4],
                                    "selection_policy": params[5],
                                    "max_pool_concurrency": params[6],
                                    "shard_ids_json": params[7],
                                }),
                            );
                        } else if sql.starts_with("INSERT OR IGNORE INTO execution_runs") {
                            let rid = params[0].as_str().unwrap_or("").to_string();
                            runs.lock().await.insert(
                                rid,
                                serde_json::json!({
                                    "run_id": params[0],
                                    "tenant_id": params[1],
                                    "idempotency_key": params[2],
                                    "model": params[3],
                                    "provider": params[4],
                                    "pool_id": params[5],
                                    "shard_id": params[6],
                                    "lease_id": params[7],
                                    "attempt_id": params[8],
                                    "status": params[9],
                                    "created_at": params[10],
                                }),
                            );
                        } else if sql.starts_with("UPDATE execution_runs SET pool_id =") {
                            let rid = params[5].as_str().unwrap_or("");
                            if let Some(row) = runs.lock().await.get_mut(rid) {
                                row["pool_id"] = params[0].clone();
                                row["shard_id"] = params[1].clone();
                                row["lease_id"] = params[2].clone();
                                row["provider"] = params[3].clone();
                                row["status"] = params[4].clone();
                            }
                        } else if sql.starts_with("UPDATE execution_runs SET status = ?1 WHERE") {
                            let rid = params[1].as_str().unwrap_or("");
                            if let Some(row) = runs.lock().await.get_mut(rid) {
                                row["status"] = params[0].clone();
                            }
                        } else if sql.starts_with("UPDATE execution_runs SET attempt_id =") {
                            let rid = params[3].as_str().unwrap_or("");
                            if let Some(row) = runs.lock().await.get_mut(rid) {
                                row["attempt_id"] = params[0].clone();
                                row["status"] = params[1].clone();
                            }
                        } else if sql.starts_with(
                            "UPDATE execution_runs SET status = ?1, result_manifest_key",
                        ) {
                            let rid = params[4].as_str().unwrap_or("");
                            if let Some(row) = runs.lock().await.get_mut(rid) {
                                row["status"] = params[0].clone();
                                row["result_manifest_key"] = params[1].clone();
                                row["usage_json"] = params[2].clone();
                                row["completed_at"] = params[3].clone();
                            }
                        } else if sql.contains("FROM execution_runs WHERE run_id =") {
                            let rid = params[0].as_str().unwrap_or("");
                            if let Some(row) = runs.lock().await.get(rid).cloned() {
                                results.push(row);
                            }
                        } else if sql.contains("FROM shards WHERE shard_id =") {
                            let sid = params[0].as_str().unwrap_or("");
                            if let Some(row) = shards.lock().await.get(sid).cloned() {
                                results.push(row);
                            }
                        } else if sql.contains("FROM workload_pools WHERE pool_id =") {
                            let pid = params[0].as_str().unwrap_or("");
                            if let Some(row) = pools.lock().await.get(pid).cloned() {
                                results.push(row);
                            }
                        }
                        let out = serde_json::to_vec(&serde_json::json!({
                            "success": true,
                            "errors": [],
                            "result": [{ "results": results }]
                        }))
                        .unwrap();
                        ("200 OK", "application/json", out)
                    } else if path.ends_with("/publish") {
                        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(body) {
                            if let Some(ev) = v["event"].as_str() {
                                streams.lock().await.push(ev.to_string());
                            }
                        }
                        ("200 OK", "text/plain", b"ok".to_vec())
                    } else if path.starts_with("/galxai-r2/") {
                        if method == "PUT" {
                            r2.lock().await.insert(path.to_string(), body.to_vec());
                            ("200 OK", "text/plain", b"ok".to_vec())
                        } else if method == "GET" {
                            if let Some(val) = r2.lock().await.get(path).cloned() {
                                ("200 OK", "application/octet-stream", val)
                            } else {
                                ("404 Not Found", "text/plain", b"missing".to_vec())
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

    let cf_cfg = CloudflareBackendConfig {
        account_id: "acct_cf_cold".to_string(),
        api_token: "cf_tok_cold".to_string(),
        d1_database_id: Some("db_cf_cold".to_string()),
        d1_base_url: Some(cf_base.clone()),
        queue_id: None,
        queue_base_url: None,
        r2_bucket: Some("galxai-r2".to_string()),
        r2_endpoint: Some(cf_base.clone()),
        r2_access_key_id: Some("r2_ak".to_string()),
        r2_secret_access_key: Some("r2_sk".to_string()),
        stream_hub_url: Some(format!("{cf_base}/stream")),
    };

    // Container A registers shard, pool, and submits a run
    let fabric_a =
        build_production_fabric_with_cloudflare("shared-master-secret", None, true, &cf_cfg)
            .unwrap();
    fabric_a
        .ledger
        .register_tenant_token("tenant_cold", "tok_cold");
    let mut cfg = HashMap::new();
    cfg.insert("endpoint".to_string(), openai_endpoint);
    let shard = fabric_a
        .shard_registry
        .register_shard(
            "tenant_cold",
            "shard_cold_1",
            ProviderKind::OpenAI,
            "sk-cold-test",
            4,
            vec![ModelEvidence {
                model_id: "gpt-4o".to_string(),
                capabilities: [Capability::Reasoning, Capability::Streaming]
                    .into_iter()
                    .collect(),
                verified_at: chrono::Utc::now(),
                expires_at: None,
            }],
            cfg,
        )
        .unwrap();
    fabric_a
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_cold".to_string(),
            tenant_id: "tenant_cold".to_string(),
            name: "Cold Pool".to_string(),
            required_capabilities: std::collections::BTreeSet::new(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: vec![shard.shard_id],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 4,
        })
        .unwrap();

    let sub = fabric_a
        .submit_run(
            "tenant_cold",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: Some("pool_cold".to_string()),
                required_capabilities: vec![],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "Execute on cold container B".to_string(),
                }],
                stream: true,
            },
        )
        .unwrap();

    // Wait briefly for ordered D1 + R2 mirrors from Container A to flush
    tokio::time::sleep(std::time::Duration::from_millis(120)).await;

    // Container B starts completely empty (no local disk, no in-memory runs/shards/pools)
    let fabric_b =
        build_production_fabric_with_cloudflare("shared-master-secret", None, true, &cf_cfg)
            .unwrap();
    assert!(fabric_b
        .ledger
        .get_run_for_tenant("tenant_cold", &sub.run_id)
        .is_err());

    let app_b = build_router(fabric_b.clone());
    let resp = app_b
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/internal/execute")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({
                        "tenant_id": "tenant_cold",
                        "run_id": sub.run_id
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);

    let res = fabric_b
        .retrieve_result("tenant_cold", &sub.run_id)
        .unwrap();
    assert_eq!(res.output_text, "EdgeCloudflare");

    tokio::time::sleep(std::time::Duration::from_millis(80)).await;
    let events = stream_events.lock().await;
    assert_eq!(events.first().map(String::as_str), Some("run.started"));
    assert_eq!(events.last().map(String::as_str), Some("run.completed"));
}

#[tokio::test]
async fn tiered_quota_enforces_free_tier_shard_and_concurrency_limits() {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use galxai::{api::build_router, build_production_fabric};
    use tower::ServiceExt;

    let fabric = build_production_fabric("quota-master-secret", None, false).unwrap();
    fabric
        .ledger
        .register_tenant_token("tenant_free", "tok_free_1");
    let app = build_router(fabric);

    // Assign tenant_free to the Free tier (max_shards = 2, max_concurrency_per_shard = 2)
    let tier_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/v1/quotas/tier")
                .header("authorization", "Bearer tok_free_1")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({ "tier": "free" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tier_resp.status(), StatusCode::OK);

    // Concurrency 3 exceeds Free tier max_concurrency_per_shard (2)
    let bad_conc_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/shards")
                .header("authorization", "Bearer tok_free_1")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({
                        "shard_id": "shard-too-wide",
                        "provider": "openai",
                        "api_key": "sk-test-1",
                        "max_concurrency": 3
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_conc_resp.status(), StatusCode::TOO_MANY_REQUESTS);

    // Register 2 allowed shards (max_shards = 2)
    for idx in 1..=2 {
        let ok_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/shards")
                    .header("authorization", "Bearer tok_free_1")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&serde_json::json!({
                            "shard_id": format!("shard-free-{idx}"),
                            "provider": "openai",
                            "api_key": format!("sk-test-{idx}"),
                            "max_concurrency": 2
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_resp.status(), StatusCode::CREATED);
    }

    // 3rd shard exceeds Free tier max_shards (2)
    let third_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/shards")
                .header("authorization", "Bearer tok_free_1")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({
                        "shard_id": "shard-free-3",
                        "provider": "openai",
                        "api_key": "sk-test-3",
                        "max_concurrency": 1
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(third_resp.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn shard_quota_enforces_daily_run_limit_and_mirrors_to_d1() {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
        routing::post,
        Json, Router,
    };
    use galxai::api::build_router;
    use http_body_util::BodyExt;
    use tokio::net::TcpListener;
    use tower::ServiceExt;

    let openai_endpoint = spawn_mock_openai_sse_server().await;
    let captured_sql = Arc::new(Mutex::new(Vec::<String>::new()));
    let captured_sql_clone = captured_sql.clone();

    let cf_mock = Router::new().route(
        "/client/v4/accounts/:account/d1/database/:db/query",
        post(move |Json(body): Json<serde_json::Value>| {
            let sqls = captured_sql_clone.clone();
            async move {
                if let Some(sql) = body.get("sql").and_then(|v| v.as_str()) {
                    sqls.lock().await.push(sql.to_string());
                }
                Json(serde_json::json!({ "success": true, "result": [{ "results": [] }] }))
            }
        }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mock_addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, cf_mock).await.unwrap();
    });

    let cf_cfg = CloudflareBackendConfig {
        account_id: "acct_quota".to_string(),
        api_token: "cf_tok".to_string(),
        d1_database_id: Some("d1_quota".to_string()),
        d1_base_url: Some(format!("http://{mock_addr}/client/v4")),
        queue_id: None,
        queue_base_url: None,
        r2_bucket: None,
        r2_endpoint: None,
        r2_access_key_id: None,
        r2_secret_access_key: None,
        stream_hub_url: None,
    };

    let fabric =
        build_production_fabric_with_cloudflare("quota-secret", None, true, &cf_cfg).unwrap();
    fabric.ledger.register_tenant_token("tenant_q", "tok_q");

    let mut cfg = HashMap::new();
    cfg.insert("endpoint".to_string(), openai_endpoint);
    fabric
        .shard_registry
        .register_shard(
            "tenant_q",
            "shard-q-1",
            ProviderKind::OpenAI,
            "sk-mock",
            2,
            vec![ModelEvidence {
                model_id: "gpt-4o-mini".to_string(),
                capabilities: [Capability::Reasoning, Capability::Streaming]
                    .into_iter()
                    .collect(),
                verified_at: chrono::Utc::now(),
                expires_at: None,
            }],
            cfg,
        )
        .unwrap();
    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool-q".to_string(),
            tenant_id: "tenant_q".to_string(),
            name: "Quota Pool".to_string(),
            required_capabilities: std::collections::BTreeSet::new(),
            supported_models: ["gpt-4o-mini".to_string()].into_iter().collect(),
            shard_ids: vec!["shard-q-1".to_string()],
            policy: SelectionPolicy::RoundRobin,
            max_pool_concurrency: 4,
        })
        .unwrap();

    let app = build_router(fabric.clone());

    // Set per-shard daily_run_limit = 1 via HTTP API
    let set_quota_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/v1/shards/shard-q-1/quota")
                .header("authorization", "Bearer tok_q")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({
                        "daily_run_limit": 1,
                        "daily_token_limit": 50000
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(set_quota_resp.status(), StatusCode::OK);

    // First run succeeds and records usage
    let sub1 = fabric
        .submit_run(
            "tenant_q",
            Some("quota-run-1".to_string()),
            RunSubmissionRequest {
                model: "gpt-4o-mini".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: Some("pool-q".to_string()),
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "hello quota".to_string(),
                }],
                required_capabilities: vec![],
                stream: true,
            },
        )
        .unwrap();
    let msg = fabric.queue.dequeue().unwrap();
    assert_eq!(msg.run_id, sub1.run_id);
    fabric
        .execute_queued_run(&msg.tenant_id, &msg.run_id)
        .unwrap();

    // Check GET /v1/quotas reflects runs_used == 1
    let quotas_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/v1/quotas")
                .header("authorization", "Bearer tok_q")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(quotas_resp.status(), StatusCode::OK);
    let q_bytes = quotas_resp.into_body().collect().await.unwrap().to_bytes();
    let q_json: serde_json::Value = serde_json::from_slice(&q_bytes).unwrap();
    assert_eq!(q_json["usage"]["runs_used"], 1);
    assert!(q_json["usage"]["tokens_used"].as_u64().unwrap() > 0);

    // Second run on same shard is rejected with 429 quota_exceeded
    let second_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/runs")
                .header("authorization", "Bearer tok_q")
                .header("content-type", "application/json")
                .header("idempotency-key", "quota-run-2")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({
                        "model": "gpt-4o-mini",
                        "provider": "openai",
                        "pool_id": "pool-q",
                        "input": [{ "role": "user", "content": "second run" }],
                        "stream": true
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(second_resp.status(), StatusCode::TOO_MANY_REQUESTS);
    let err_bytes = second_resp.into_body().collect().await.unwrap().to_bytes();
    let err_json: serde_json::Value = serde_json::from_slice(&err_bytes).unwrap();
    assert_eq!(err_json["error"]["code"], "quota_exceeded");

    tokio::time::sleep(std::time::Duration::from_millis(80)).await;
    let sqls = captured_sql.lock().await;
    assert!(sqls.iter().any(|s| s.contains("INSERT INTO shard_quotas")));
    assert!(sqls
        .iter()
        .any(|s| s.contains("INSERT INTO tenant_usage_counters")));
}
