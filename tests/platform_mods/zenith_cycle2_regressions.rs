// [LAYER: UI]
//! Zenith Commission Cycle 2 comprehensive regression test suite.

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use chrono::Utc;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use tower::ServiceExt;
use uuid::Uuid;

use galxai::core::joyride::explain::validate_fingerprint;
use galxai::core::joyride::{
    JoyRideBudgetConfig, JoyRideCacheEntry, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability,
    JoyRideEngine, JoyRideSafetyClassification, JoyRideSetMetadata, JoyRideValidationFingerprint,
};
use galxai::domain::types::{
    sanitize_rich_text_html, validate_product_media_url, AccountTierQuota, Capability,
    InferenceTierKind, ModelEvidence, ProviderKind, RunStatus, WorkloadPool,
};
use galxai::ledger::D1Ledger;
use galxai::providers::validate_provider_endpoint;
use galxai::{build_default_fabric, build_production_fabric, build_router};

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("{prefix}_{}", Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn send_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    portal_tok: Option<&str>,
    cart_tok: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header("authorization", format!("Bearer {tok}"));
    }
    if let Some(ptok) = portal_tok {
        builder = builder.header("x-portal-token", ptok);
    }
    if let Some(ctok) = cart_tok {
        builder = builder.header("x-cart-token", ctok);
    }
    let req_body = if let Some(v) = body {
        builder = builder.header("content-type", "application/json");
        Body::from(serde_json::to_vec(&v).unwrap())
    } else {
        Body::empty()
    };
    let resp = app
        .clone()
        .oneshot(builder.body(req_body).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let parsed = serde_json::from_slice::<Value>(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).to_string()));
    (status, parsed)
}

#[test]
fn test_cycle2_d1_compaction_tuple_key_maps_and_startup_recovery() {
    let dir = TempDirGuard::new("galxai_c2_compaction");
    {
        let ledger = D1Ledger::open(&dir.0).unwrap();
        ledger.register_tenant_token("tenant_c2", "tok_c2");
        let registry = galxai::federation::ShardRegistry::new(
            ledger.clone(),
            galxai::crypto::CredentialVault::new("c2-secret"),
        );
        registry
            .register_shard(
                "tenant_c2",
                "shard_c2",
                ProviderKind::OpenAI,
                "sk-c2",
                1,
                vec![],
                HashMap::new(),
            )
            .unwrap();
        ledger
            .set_shard_quota("tenant_c2", "shard_c2", Some(50), Some(10_000))
            .unwrap();
        ledger.record_inference_usage_quota("tenant_c2", "shard_c2", 320);

        let (run, created) = ledger.create_or_get_idempotent_run(
            "tenant_c2",
            Some("idem_c2_settled".to_string()),
            "gpt-4o".to_string(),
            Some(ProviderKind::OpenAI),
            vec![],
        );
        assert!(created);
        let run_id = run.run_id.clone();
        ledger
            .transition_run_status("tenant_c2", &run_id, RunStatus::Validating, None)
            .unwrap();
        ledger
            .transition_run_status("tenant_c2", &run_id, RunStatus::Routing, None)
            .unwrap();
        ledger
            .transition_run_status("tenant_c2", &run_id, RunStatus::Reserved, None)
            .unwrap();
        ledger
            .transition_run_status("tenant_c2", &run_id, RunStatus::Dispatched, None)
            .unwrap();
        ledger
            .transition_run_status("tenant_c2", &run_id, RunStatus::Streaming, None)
            .unwrap();
        ledger
            .transition_run_status("tenant_c2", &run_id, RunStatus::Finalizing, None)
            .unwrap();
        let settled = ledger
            .transition_run_status("tenant_c2", &run_id, RunStatus::Succeeded, None)
            .unwrap();
        let orig_completed = settled.completed_at.expect("Succeeded sets completed_at");
        let delivered = ledger
            .transition_run_status("tenant_c2", &run_id, RunStatus::Delivered, None)
            .unwrap();
        assert_eq!(delivered.completed_at, Some(orig_completed));

        // Create a pre-reservation Created run to verify startup recovery cleans idempotency_index
        let (pre_run, _) = ledger.create_or_get_idempotent_run(
            "tenant_c2",
            Some("idem_pre_crash".to_string()),
            "gpt-4o".to_string(),
            None,
            vec![],
        );
        ledger.compact();
        let wal_len = std::fs::metadata(dir.0.join("d1_wal.jsonl")).unwrap().len();
        assert_eq!(
            wal_len, 0,
            "compaction must truncate WAL even when tenant_daily_usage and shard_quotas are non-empty"
        );
        let _ = pre_run;
    }

    let reopened = D1Ledger::open(&dir.0).unwrap();
    let _ = reopened.recover_inflight_runs();
    let quotas = reopened.get_quota_summary("tenant_c2");
    assert_eq!(quotas["shard_quotas"].as_array().unwrap().len(), 1);
    assert_eq!(quotas["shard_quotas"][0]["daily_run_limit"], 50);
    assert_eq!(quotas["usage"]["runs_used"], 1);
    assert_eq!(quotas["usage"]["tokens_used"], 320);

    let (_, is_new) = reopened.create_or_get_idempotent_run(
        "tenant_c2",
        Some("idem_pre_crash".to_string()),
        "gpt-4o".to_string(),
        None,
        vec![],
    );
    assert!(
        is_new,
        "freed idempotency key from crashed Created run must allow fresh submission"
    );
}

#[test]
fn test_cycle2_ssrf_media_url_xss_and_joyride_invariants() {
    assert!(validate_provider_endpoint("https://localhost:8443/v1", false).is_err());
    assert!(validate_provider_endpoint("https://[::127.0.0.1]/v1", false).is_err());
    assert!(validate_provider_endpoint("https://[64:ff9b:1::10.0.0.1]/v1", false).is_err());
    let cleartext_err = validate_provider_endpoint("http://localhost:8080/v1", false).unwrap_err();
    assert!(cleartext_err.to_string().contains("cleartext http://"));

    assert!(validate_product_media_url("https://0177.0.0.1/img.png").is_err());
    assert!(validate_product_media_url("https://[::1%eth0]/img.png").is_err());
    assert!(validate_product_media_url("https://example.com\\evil.png").is_err());
    assert!(sanitize_rich_text_html("&#000000000000106;avascript:alert(1)").is_err());

    // Fail-closed 11-point fingerprint when entry has empty workspace_fingerprint
    let entry = JoyRideCacheEntry {
        key: "k1".to_string(),
        value: json!({"ok": true}),
        cache_kind: JoyRideCacheKind::HotExecution,
        scope: JoyRideCacheScope::task("t1"),
        owner_task_id: "t1".to_string(),
        created_at_ms: 1,
        last_accessed_at_ms: 1,
        ttl_ms: 60_000,
        estimated_bytes: 64,
        stale_reason: None,
        fingerprint: "fp1".to_string(),
        workspace_fingerprint: String::new(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: None,
        admission_reason: "test".to_string(),
        safety_classification: JoyRideSafetyClassification::Workspace,
        generation: 0,
        dependency_fingerprint: None,
        lockfile_fingerprint: None,
        git_head: None,
        environment_fingerprint: None,
        runtime_version: None,
        tool_version: None,
        relevant_file_hashes: None,
        access_count: 1,
        insertion_order: 1,
    };
    let vf = JoyRideValidationFingerprint {
        workspace_fingerprint: Some("ws_prod".to_string()),
        ..Default::default()
    };
    assert!(
        !validate_fingerprint(&entry, &vf),
        "empty workspace_fingerprint must not match explicit requirement"
    );

    // Oversized update must not evict existing valid entry under same key
    let engine = JoyRideEngine::new(JoyRideBudgetConfig {
        max_per_task_bytes: 512,
        ..Default::default()
    });
    let small_meta = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::TaskLocal,
        scope: JoyRideCacheScope::task("t1"),
        owner_task_id: "t1".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(64),
        fingerprint: "fp_ok".to_string(),
        workspace_fingerprint: "ws_1".to_string(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: None,
        admission_reason: "small".to_string(),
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
            .set("k_keep", json!({"v": 1}), small_meta.clone())
            .accepted
    );
    let mut huge_meta = small_meta;
    huge_meta.estimated_bytes = Some(1024);
    let rejected = engine.set("k_keep", json!({"v": 2}), huge_meta);
    assert!(!rejected.accepted);
    assert_eq!(
        engine.get_for_tenant("t1", "k_keep", None),
        Some(json!({"v": 1}))
    );
}

#[tokio::test]
async fn test_cycle2_tenant_isolation_shard_quota_reregister_and_full_pool_422() {
    let fabric = build_default_fabric("cycle2-iso-secret");
    fabric.ledger.register_tenant_token("tenant_A", "tok_A");
    fabric.ledger.register_tenant_token("tenant_B", "tok_B");

    // Seed JoyRide entries for both tenants and verify /v1/cache/stats isolates per-tenant keys
    let meta_for = |tid: &str| JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::HotExecution,
        scope: JoyRideCacheScope::task(tid),
        owner_task_id: tid.to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(128),
        fingerprint: format!("fp_{tid}"),
        workspace_fingerprint: "ws".to_string(),
        approval_boundary_id: String::new(),
        durability: JoyRideDurability::MemoryOnly,
        invalidation_reasons: vec![],
        cleanup_handler: None,
        admission_reason: "iso".to_string(),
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
    let _ = fabric
        .joyride
        .set("secret_key_A", json!({"t": "A"}), meta_for("tenant_A"));
    let _ = fabric
        .joyride
        .set("secret_key_B", json!({"t": "B"}), meta_for("tenant_B"));

    // Cross-tenant manifest must return 403 Forbidden
    let (owner_run, _) = fabric.ledger.create_or_get_idempotent_run(
        "tenant_A",
        None,
        "gpt-4o".to_string(),
        Some(ProviderKind::OpenAI),
        vec![],
    );
    let owner_run_id = owner_run.run_id;

    // Free tier max_shards = 2: revoke + re-register must NOT exceed limit
    let mut free = AccountTierQuota::default_for_tenant("tenant_A");
    free.tier = InferenceTierKind::Free;
    fabric.ledger.set_tenant_tier(free);

    let ev = vec![ModelEvidence {
        model_id: "gpt-4o".to_string(),
        capabilities: BTreeSet::from([Capability::Reasoning, Capability::Streaming]),
        verified_at: Utc::now(),
        expires_at: None,
    }];
    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "s1",
            ProviderKind::OpenAI,
            "sk-1",
            1,
            ev.clone(),
            HashMap::new(),
        )
        .unwrap();
    let s2 = fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "s2",
            ProviderKind::OpenAI,
            "sk-2",
            1,
            ev.clone(),
            HashMap::new(),
        )
        .unwrap();
    assert_eq!(s2.credential.revision, 1);
    let s2_re = fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "s2",
            ProviderKind::OpenAI,
            "sk-2b",
            1,
            ev.clone(),
            HashMap::new(),
        )
        .unwrap();
    assert_eq!(
        s2_re.credential.revision, 2,
        "re-registering active shard increments revision"
    );

    fabric
        .shard_registry
        .revoke_shard("tenant_A", "s1")
        .unwrap();
    fabric
        .shard_registry
        .register_shard(
            "tenant_A",
            "s3",
            ProviderKind::OpenAI,
            "sk-3",
            1,
            ev,
            HashMap::new(),
        )
        .unwrap();
    let bypass_attempt = fabric.shard_registry.register_shard(
        "tenant_A",
        "s1",
        ProviderKind::OpenAI,
        "sk-1-re",
        1,
        vec![],
        HashMap::new(),
    );
    assert!(
        bypass_attempt.is_err(),
        "revoked shard re-registration must still enforce max_shards"
    );

    // Full pool must still return 422 UnsupportedCapability for unsupported model
    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_full".to_string(),
            tenant_id: "tenant_A".to_string(),
            name: "Full Pool".to_string(),
            required_capabilities: BTreeSet::new(),
            supported_models: BTreeSet::from(["gpt-4o".to_string()]),
            shard_ids: vec!["s2".to_string()],
            policy: galxai::domain::types::SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 1,
        })
        .unwrap();
    let coord = fabric
        .router
        .get_or_create_coordinator("tenant_A", "pool_full");
    let _lease = coord
        .acquire_lease("tenant_A", "run_fill", "gpt-4o", None, &[])
        .unwrap();

    let app = build_router(fabric);
    let (st, stats_json) = send_json(
        &app,
        Method::GET,
        "/v1/cache/stats",
        Some("tok_A"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let stats_text = stats_json.to_string();
    assert!(stats_text.contains("secret_key_A"));
    assert!(
        !stats_text.contains("secret_key_B"),
        "tenant_B cache keys leaked in tenant_A stats"
    );

    let (mst, _) = send_json(
        &app,
        Method::GET,
        &format!("/v1/runs/{owner_run_id}/manifest"),
        Some("tok_B"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(mst, StatusCode::FORBIDDEN);

    let (rst, _) = send_json(
        &app,
        Method::POST,
        "/v1/runs",
        Some("tok_A"),
        None,
        None,
        Some(json!({
            "model": "unsupported-model-xyz",
            "pool_id": "pool_full",
            "required_capabilities": ["vision"],
            "input": [{ "role": "user", "content": "hi" }],
            "stream": false
        })),
    )
    .await;
    assert_eq!(rst, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn test_cycle2_cms_return_vip_feed_and_analytics_isolation() {
    let fabric = build_production_fabric("c2-cms-secret", None, true).unwrap();
    fabric.ledger.register_tenant_token("tenant_C2", "tok_c2");
    let app = build_router(fabric);

    let (_, created) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps",
        Some("tok_c2"),
        None,
        None,
        Some(json!({
            "name": "Cycle2 Store",
            "description": "Test",
            "model": "claude-sonnet-4-5",
            "files": [],
            "pages": [
                { "slug": "home", "title": "Home", "badge": "v1", "summary": "Home", "body": ["Hi"] },
                { "slug": "secret-ops", "title": "Secret", "badge": "hidden", "summary": "Internal", "body": ["Secret"], "nav_placement": "hidden" }
            ]
        })),
    )
    .await;
    let app_id = created["app_id"].as_str().unwrap();
    let _ = send_json(
        &app,
        Method::POST,
        &format!("/v1/cms/apps/{app_id}/publish"),
        Some("tok_c2"),
        None,
        None,
        Some(json!({ "publish_target": "heav3ns-press", "slug": "c2-store", "visibility": "public" })),
    )
    .await;

    // Hidden page excluded from feed.json
    let (fst, feed) = send_json(
        &app,
        Method::GET,
        "/v1/cms/sites/c2-store/feed.json",
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(fst, StatusCode::OK);
    let items = feed["items"].as_array().unwrap();
    assert!(items.iter().all(|p| p["slug"] != "secret-ops"));

    // Owner SSO + VIP customer + VIP pricebook + product
    let (_, owner) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/c2-store/auth/owner-sso",
        Some("tok_c2"),
        None,
        None,
        None,
    )
    .await;
    let owner_tok = owner["token"].as_str().unwrap();
    let (_, prod) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/c2-store/ops/products",
        None,
        Some(owner_tok),
        None,
        Some(json!({
            "sku": "VIP-SKU",
            "title": "VIP Coat",
            "description": "Warm coat",
            "price_cents": 10000,
            "initial_stock": 10
        })),
    )
    .await;
    let pid = prod["product_id"].as_str().unwrap();
    let (dst, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/c2-store/ops/products/draft",
        None,
        Some(owner_tok),
        None,
        Some(json!({
            "product_id": pid,
            "expected_version": prod["version"],
            "price_books": [
                { "price_book_id": "pb_vip", "storefront_id": "default", "market": "US", "currency": "USD", "segment": "VIP", "unit_price_cents": 7500, "priority": 10 }
            ]
        })),
    )
    .await;
    assert_eq!(dst, StatusCode::OK);
    let (pst_pub, _) = send_json(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/c2-store/ops/products/{pid}/publish"),
        None,
        Some(owner_tok),
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(pst_pub, StatusCode::OK);

    // Owner creates VIP customer user (`role: "customer_vip"` -> segment = "VIP") and VIP logs in
    let (vip_reg_st, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/c2-store/auth/register",
        None,
        Some(owner_tok),
        None,
        Some(json!({ "email": "vip@example.com", "display_name": "VIP User", "password": "password123", "role": "customer_vip" })),
    )
    .await;
    assert_eq!(vip_reg_st, StatusCode::CREATED);
    let (vip_login_st, vip_login) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/c2-store/auth/login",
        None,
        None,
        None,
        Some(json!({ "email": "vip@example.com", "password": "password123", "required_portal": "customer" })),
    )
    .await;
    assert_eq!(vip_login_st, StatusCode::OK);
    let vip_tok = vip_login["token"].as_str().unwrap();

    // VIP cart add + checkout must honor 7500 VIP price without false 409 conflict
    let (add_st, cart) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/c2-store/ops/cart/items",
        None,
        Some(vip_tok),
        None,
        Some(json!({ "product_id": pid, "quantity": 1 })),
    )
    .await;
    assert_eq!(add_st, StatusCode::OK);
    assert_eq!(cart["items"][0]["unit_price_cents"], 7500);
    let (chk_st, ord) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/c2-store/ops/cart/checkout",
        None,
        Some(vip_tok),
        None,
        Some(json!({ "shipping_cents": 0, "tax_bps": 0 })),
    )
    .await;
    assert_eq!(chk_st, StatusCode::CREATED);
    assert_eq!(ord["total_cents"], 7500);
    let ord_id = ord["order_id"].as_str().unwrap();

    // Return backward transition (Received -> Approved) must be rejected; unfulfilled restock must not inflate on_hand
    let (_, ret) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/c2-store/ops/returns",
        None,
        Some(vip_tok),
        None,
        Some(json!({ "order_id": ord_id, "reason": "changed mind", "refund_amount_cents": 7500, "restock": true })),
    )
    .await;
    let ret_id = ret["return_id"].as_str().unwrap();
    let (rst1, _) = send_json(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/c2-store/ops/returns/{ret_id}/process"),
        None,
        Some(owner_tok),
        None,
        Some(json!({ "status": "received", "approve_refund": false })),
    )
    .await;
    assert_eq!(rst1, StatusCode::OK);
    let (rst_back, _) = send_json(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/c2-store/ops/returns/{ret_id}/process"),
        None,
        Some(owner_tok),
        None,
        Some(json!({ "status": "approved", "approve_refund": false })),
    )
    .await;
    assert_eq!(rst_back, StatusCode::CONFLICT);
    let (_, overview) = send_json(
        &app,
        Method::GET,
        "/v1/cms/sites/c2-store/ops/overview",
        None,
        Some(owner_tok),
        None,
        None,
    )
    .await;
    let lvl = overview["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["product_id"] == pid)
        .unwrap();
    assert_eq!(
        lvl["on_hand"], 10,
        "unfulfilled restock return must not inflate on_hand"
    );
    assert_eq!(
        lvl["reserved"], 0,
        "unfulfilled restock return releases reservation"
    );
}
