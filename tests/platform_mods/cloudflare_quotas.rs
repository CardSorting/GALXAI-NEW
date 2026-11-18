// [LAYER: UI]
use std::collections::HashMap;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Mutex;

use galxai::{
    build_production_fabric_with_cloudflare,
    domain::{
        Capability, ChatMessage, ModelEvidence, ProviderKind, RunSubmissionRequest,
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
        ..Default::default()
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
                application_id: None,
                tenant_application_id: None,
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
