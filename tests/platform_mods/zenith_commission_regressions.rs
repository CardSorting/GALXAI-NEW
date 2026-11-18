// [LAYER: UI]
//! Zenith Commission Pass 1-4 regression tests verifying security, commerce integrity,
//! core execution WAL recovery, CAS GC disk protection, and JoyRide budget enforcement.

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use chrono::Utc;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::io::BufReader;
use tower::ServiceExt;
use uuid::Uuid;

use galxai::core::joyride::explain::explain_entry;
use galxai::core::joyride::{
    JoyRideBudgetConfig, JoyRideCacheEntry, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability,
    JoyRideEngine, JoyRideSafetyClassification, JoyRideSetMetadata, JoyRideValidity,
};
use galxai::domain::types::{
    sanitize_rich_text_html, AccountTierQuota, ChatMessage, CreateCmsAppRequest, InferenceTierKind,
    ProviderKind, ResultManifest, RunStatus, RunSubmissionRequest, UsageRecord,
};
use galxai::infrastructure::distributed::{read_resp_value, RedisEndpoint};
use galxai::providers::validate_provider_endpoint;
use galxai::storage::R2ObjectStore;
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
) -> (StatusCode, Value, axum::http::HeaderMap) {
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
    let headers = resp.headers().clone();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let parsed = serde_json::from_slice::<Value>(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).to_string()));
    (status, parsed, headers)
}

#[tokio::test]
async fn test_pass1_ssrf_obfuscation_entity_xss_path_traversal_and_ssr_headers() {
    for bad in [
        "https://[64:ff9b::169.254.169.254]/v1",
        "https://[::ffff:0:0:127.0.0.1]/v1",
        "https://[2002:7f00:0001::]/v1",
        "https://[2001:0000::1]/v1",
        "https://[fe80::1%eth0]/v1",
        "https://[::1%lo0]/v1",
        "https://0177.0.0.1/v1",
        "https://0x7f.0.0.1/v1",
        "https://127.1/v1",
    ] {
        assert!(
            validate_provider_endpoint(bad, true).is_err(),
            "endpoint validator must reject obfuscated SSRF target {bad}"
        );
    }

    for xss in [
        "&#x6a;avascript:alert(1)",
        "&lt;script&gt;alert(1)&lt;/script&gt;",
        r#"<a href="data:image/svg+xml;base64,PHN2Zz4=">x</a>"#,
        r#"<video src=x onerror=alert(1)>"#,
        r#"<p style="background:url(javascript:alert(1))">hi</p>"#,
    ] {
        assert!(
            sanitize_rich_text_html(xss).is_err(),
            "HTML sanitizer must block obfuscated payload: {xss}"
        );
    }

    let fabric = build_default_fabric("zenith-pass1-secret");
    fabric.ledger.register_tenant_token("tenant_P1", "tok_P1");
    let bad_id = fabric.cms_bridge.create_app(
        "tenant_P1",
        CreateCmsAppRequest {
            app_id: Some("../../escape".to_string()),
            name: "Bad App".to_string(),
            description: "Path traversal check".to_string(),
            model: "claude-sonnet-4-5".to_string(),
            pool_id: None,
            files: vec![],
            pages: vec![],
        },
    );
    assert!(bad_id.is_err(), "app_id path traversal must be rejected");

    let app = build_router(fabric);
    let (st, created, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps",
        Some("tok_P1"),
        None,
        None,
        Some(json!({
            "name": "Header Hardening Site",
            "description": "SSR check",
            "model": "claude-sonnet-4-5",
            "files": [],
            "pages": [{
                "slug": "home",
                "title": "Home",
                "badge": "v1",
                "summary": "Summary",
                "body": ["Body"],
                "sections": [{
                    "id": "links",
                    "type": "links",
                    "heading": "Links",
                    "handle": "@creator",
                    "bio": "Hello",
                    "items": [{
                        "id": "l1",
                        "platform": "website",
                        "label": "Main",
                        "href": "https://example.com\nEMAIL;TYPE=WORK:evil@evil.test"
                    }]
                }]
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let app_id = created["app_id"].as_str().unwrap();
    let (pst, _, _) = send_json(
        &app,
        Method::POST,
        &format!("/v1/cms/apps/{app_id}/publish"),
        Some("tok_P1"),
        None,
        None,
        Some(json!({ "publish_target": "heav3ns-press", "slug": "hdr-site", "visibility": "public" })),
    )
    .await;
    assert_eq!(pst, StatusCode::OK);

    let (prev_st, _, prev_hdrs) = send_json(
        &app,
        Method::GET,
        "/v1/cms/sites/hdr-site/preview",
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(prev_st, StatusCode::OK);
    assert_eq!(
        prev_hdrs
            .get("x-content-type-options")
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );

    let (qr_st, _, qr_hdrs) = send_json(
        &app,
        Method::GET,
        "/v1/cms/sites/hdr-site/qr.svg",
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(qr_st, StatusCode::OK);
    assert_eq!(
        qr_hdrs
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("private, no-store")
    );
}

#[tokio::test]
async fn test_pass2_multivariant_oversell_guest_email_isolation_and_cart_merge() {
    let fabric = build_default_fabric("zenith-pass2-secret");
    fabric.ledger.register_tenant_token("tenant_P2", "tok_P2");
    let app = build_router(fabric);
    let (_, created, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps",
        Some("tok_P2"),
        None,
        None,
        Some(json!({
            "name": "Pass 2 Commerce",
            "description": "Commerce invariants",
            "model": "claude-sonnet-4-5",
            "files": [],
            "pages": [{ "slug": "home", "title": "Home", "badge": "v1", "summary": "Home", "body": ["Hi"] }]
        })),
    )
    .await;
    let app_id = created["app_id"].as_str().unwrap();
    let _ = send_json(
        &app,
        Method::POST,
        &format!("/v1/cms/apps/{app_id}/publish"),
        Some("tok_P2"),
        None,
        None,
        Some(
            json!({ "publish_target": "heav3ns-press", "slug": "p2-shop", "visibility": "public" }),
        ),
    )
    .await;
    let (_, owner, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/p2-shop/auth/owner-sso",
        Some("tok_P2"),
        None,
        None,
        None,
    )
    .await;
    let owner_tok = owner["token"].as_str().unwrap();

    let (pst, prod, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/p2-shop/ops/products",
        None,
        Some(owner_tok),
        None,
        Some(json!({
            "sku": "MULTI-VAR",
            "title": "Dual Variant Sweater",
            "description": "Cotton blend",
            "price_cents": 4000,
            "initial_stock": 5,
            "publish_state": "published",
            "variants": [
                { "variant_id": "var_red", "sku": "MV-RED", "label": "Red", "price_cents": 4000, "min_qty": 1 },
                { "variant_id": "var_blu", "sku": "MV-BLU", "label": "Blue", "price_cents": 4200, "min_qty": 1 }
            ]
        })),
    )
    .await;
    assert_eq!(pst, StatusCode::CREATED);
    let pid = prod["product_id"].as_str().unwrap();

    let (rst, alice, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/p2-shop/auth/register",
        None,
        None,
        None,
        Some(json!({ "email": "alice@example.com", "display_name": "Alice", "password": "password123" })),
    )
    .await;
    assert_eq!(rst, StatusCode::CREATED);
    let alice_tok = alice["token"].as_str().unwrap();
    let alice_cid = alice["user"]["customer_id"].as_str().unwrap();

    // 1. Multi-variant 2x aggregate oversell (3 + 3 = 6 > 5 stock) must fail closed
    let (ov_st, _, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/p2-shop/ops/orders",
        None,
        Some(alice_tok),
        None,
        Some(json!({
            "items": [
                { "product_id": pid, "variant_id": "var_red", "quantity": 3 },
                { "product_id": pid, "variant_id": "var_blu", "quantity": 3 }
            ]
        })),
    )
    .await;
    assert_eq!(ov_st, StatusCode::CONFLICT);

    // 2. Guest checkout with registered Alice's email must NOT bind order to Alice's customer_id
    let guest_tok = "guest_zenith_session_012345";
    let (add_st, _, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/p2-shop/ops/cart/items",
        None,
        None,
        Some(guest_tok),
        Some(json!({ "product_id": pid, "variant_id": "var_red", "quantity": 1 })),
    )
    .await;
    assert_eq!(add_st, StatusCode::OK);
    let (chk_st, guest_ord, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/p2-shop/ops/cart/checkout",
        None,
        None,
        Some(guest_tok),
        Some(json!({ "guest_email": "alice@example.com", "shipping_cents": 0, "tax_bps": 0 })),
    )
    .await;
    assert_eq!(chk_st, StatusCode::CREATED);
    assert_ne!(
        guest_ord["customer_id"].as_str().unwrap(),
        alice_cid,
        "guest order must stay isolated from registered customer_id"
    );

    // 3. Guest cart seamlessly merges into Alice's customer cart upon /auth/login
    let guest_tok_2 = "guest_merge_token_987654";
    let _ = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/p2-shop/ops/cart/items",
        None,
        None,
        Some(guest_tok_2),
        Some(json!({ "product_id": pid, "variant_id": "var_blu", "quantity": 2 })),
    )
    .await;
    let (lst, _, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/p2-shop/auth/login",
        None,
        None,
        Some(guest_tok_2),
        Some(json!({ "email": "alice@example.com", "password": "password123", "required_portal": "customer" })),
    )
    .await;
    assert_eq!(lst, StatusCode::OK);
    let (_, merged_cart, _) = send_json(
        &app,
        Method::GET,
        "/v1/cms/sites/p2-shop/ops/cart",
        None,
        Some(alice_tok),
        None,
        None,
    )
    .await;
    assert_eq!(merged_cart["item_count"], 2);
}

#[tokio::test]
async fn test_pass3_quota_rejected_wal_idempotency_cas_disk_gc_joyride_and_redis() {
    // 1. Pre-execution quota rejection persists Created -> Rejected + clears idempotency_key across restart
    let dir = TempDirGuard::new("zenith_pass3_wal");
    {
        let fab = build_production_fabric("zenith-p3", Some(&dir.0), true).unwrap();
        let mut q = AccountTierQuota::default_for_tenant("t_wal");
        q.tier = InferenceTierKind::Free;
        q.custom_daily_run_limit = Some(0);
        fab.ledger.set_tenant_tier(q);
        let res = fab.submit_run(
            "t_wal",
            Some("idem_retry_me".to_string()),
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: None,
                required_capabilities: vec![],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "quota blocked".to_string(),
                }],
                stream: false,
                application_id: None,
                tenant_application_id: None,
            },
        );
        assert!(res.is_err());
    }
    let fab2 = build_production_fabric("zenith-p3", Some(&dir.0), true).unwrap();
    let found = fab2.ledger.create_or_get_idempotent_run(
        "t_wal",
        Some("idem_retry_me".to_string()),
        "gpt-4o".to_string(),
        None,
        vec![],
    );
    assert!(
        found.1,
        "idempotency_key invalidated after quota rejection must remain free after disk restart"
    );

    // 2. CAS disk-backed manifest protection even when manifest is written directly to disk (absent from RAM)
    let r2_dir = TempDirGuard::new("zenith_r2_gc");
    let store = R2ObjectStore::open(&r2_dir.0).unwrap();
    let (_, kept_hash) = store.put_cas_blob("t_gc", b"precious-cas-payload".to_vec());
    let (_, orphan_hash) = store.put_cas_blob("t_gc", b"orphan-cas-payload".to_vec());
    let manifest = ResultManifest {
        run_id: "run_disk".to_string(),
        tenant_id: "t_gc".to_string(),
        provider: ProviderKind::OpenAI,
        model: "gpt-4o".to_string(),
        input_key: "tenants/t_gc/runs/run_disk/input.json".to_string(),
        input_checksum_sha256: kept_hash.clone(),
        event_segment_keys: vec![],
        result_key: "tenants/t_gc/runs/run_disk/result.json".to_string(),
        result_checksum_sha256: kept_hash.clone(),
        usage: UsageRecord::default(),
        terminal_status: RunStatus::Succeeded,
        created_at: Utc::now(),
        application_id: None,
        tenant_application_id: None,
    };
    let mpath = r2_dir.0.join("tenants/t_gc/runs/run_disk/manifest.json");
    std::fs::create_dir_all(mpath.parent().unwrap()).unwrap();
    std::fs::write(&mpath, serde_json::to_vec(&manifest).unwrap()).unwrap();
    let purged = store.garbage_collect_cas_blobs("t_gc").unwrap();
    assert_eq!(purged, vec![orphan_hash]);
    assert!(store.cas_blob_exists("t_gc", &kept_hash));

    // 3. JoyRide rejects tiny spoofed estimated_bytes hint and avoids explain_entry u64 overflow
    let engine = JoyRideEngine::new(JoyRideBudgetConfig {
        max_entry_bytes: 512,
        ..JoyRideBudgetConfig::default()
    });
    let big_val = json!({ "payload": "x".repeat(1024) });
    let meta = JoyRideSetMetadata {
        cache_kind: JoyRideCacheKind::HotExecution,
        scope: JoyRideCacheScope::task("t_jr"),
        owner_task_id: "t_jr".to_string(),
        ttl_ms: 60_000,
        estimated_bytes: Some(1),
        fingerprint: "fp_big".to_string(),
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
    let set_res = engine.set("joyride:test:big", big_val, meta);
    assert!(!set_res.accepted);
    assert_eq!(set_res.reason, "rejected_oversize");

    let entry = JoyRideCacheEntry {
        key: "k".to_string(),
        value: json!(null),
        cache_kind: JoyRideCacheKind::HotExecution,
        scope: JoyRideCacheScope::task("t_jr"),
        owner_task_id: "t_jr".to_string(),
        created_at_ms: 1000,
        last_accessed_at_ms: 1000,
        access_count: 1,
        ttl_ms: u64::MAX,
        estimated_bytes: 64,
        stale_reason: None,
        fingerprint: "fp".to_string(),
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
        insertion_order: 1,
    };
    let exp = explain_entry(&entry, 2000, None);
    assert_eq!(exp.validity, JoyRideValidity::Valid);

    // 4. Redis rejects CRLF injection in URL and missing CRLF terminator in bulk strings
    assert!(RedisEndpoint::parse("redis://:pass\r\nFLUSHALL@localhost:6379").is_err());
    let bad_bulk = b"$3\r\nabcXX";
    let mut reader = BufReader::new(&bad_bulk[..]);
    assert!(read_resp_value(&mut reader).await.is_err());
}
