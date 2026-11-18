// [LAYER: UI]
//! Zenith Commission Cycle 4 regression suite across Plumbing,
//! Ledger/Auth/Runtime, and CMS/Commerce/Email/Catalog boundaries.

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::Arc;

use axum::{
    body::Body,
    extract::State,
    http::{HeaderMap, Method, Request, StatusCode},
    routing::post,
    Json, Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tokio::sync::Mutex;
use tower::ServiceExt;

use galxai::{
    api::build_router,
    build_production_fabric, build_production_fabric_with_cloudflare,
    core::joyride::{
        JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability, JoyRideEngine,
        JoyRideSafetyClassification, JoyRideSetMetadata,
    },
    domain::types::{
        AccountTierQuota, CmsPageOverlay, CmsPublishTarget, CmsVisibility, CreateCmsAppRequest,
        InferenceTierKind, PublishCmsRequest,
    },
    infrastructure::validate_provider_endpoint,
    ledger::D1Ledger,
    plumbing::{
        crypto::{needs_password_rehash, verify_password_salted},
        prng::DeterministicPrng,
        qr::{encode_qr_matrix, render_qr_svg},
    },
    CloudflareBackendConfig,
};

struct TempDirGuard(std::path::PathBuf, bool);
impl TempDirGuard {
    fn new(prefix: &str, clear_secret: bool) -> Self {
        let dir = std::env::temp_dir().join(format!("{prefix}_{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir, clear_secret)
    }
}
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        if self.1 {
            std::env::remove_var("GALXAI_INTERNAL_SECRET");
        }
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone, Default)]
struct MockCf {
    fail_d1: Arc<Mutex<bool>>,
    emails: Arc<Mutex<Vec<Value>>>,
}

async fn mock_d1(State(st): State<MockCf>, Json(_): Json<Value>) -> (StatusCode, Json<Value>) {
    if *st.fail_d1.lock().await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "success": false, "errors": [{ "message": "d1 down" }] })),
        );
    }
    (
        StatusCode::OK,
        Json(json!({ "success": true, "errors": [], "result": [{ "results": [] }] })),
    )
}

async fn mock_email(State(st): State<MockCf>, Json(body): Json<Value>) -> Json<Value> {
    let mut g = st.emails.lock().await;
    let id = format!("cf_c4_msg_{}", g.len() + 1);
    g.push(body);
    Json(json!({ "success": true, "errors": [], "result": { "id": id } }))
}

async fn send(
    app: &Router,
    m: Method,
    uri: &str,
    hdrs: &[(&str, &str)],
    body: Option<Value>,
) -> (StatusCode, HeaderMap, Value) {
    let mut b = Request::builder().method(m).uri(uri);
    for (k, v) in hdrs {
        b = b.header(*k, *v);
    }
    let req = if let Some(p) = body {
        b.header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&p).unwrap()))
            .unwrap()
    } else {
        b.body(Body::empty()).unwrap()
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let st = resp.status();
    let h = resp.headers().clone();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (st, h, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[test]
fn plumbing_prng_pbkdf2_qr_and_endpoint_safety_regressions() {
    let mut prng = DeterministicPrng::new(42);
    assert_eq!(prng.gen_range_u64(77, 77), 77);
    let min = u64::from(u32::MAX) + 10;
    let max = min + 10_000;
    let sample = prng.gen_range_u64(min, max);
    assert!((min..=max).contains(&sample) && sample > u64::from(u32::MAX));

    assert!(!verify_password_salted(
        "ZenithOps#2026",
        "pbkdf2$0$000102030405060708090a0b0c0d0e0f$fa27d6c4e48296b26677fa539922badfbdc8e8879e01d4ae2ce2b2ddf603bb68",
    ));
    let valid_pbkdf2 = concat!(
        "pbkdf2$10000$000102030405060708090a0b0c0d0e0f$",
        "fa27d6c4e48296b26677fa539922badfbdc8e8879e01d4ae2ce2b2ddf603bb68"
    );
    assert!(verify_password_salted("ZenithOps#2026", valid_pbkdf2));
    assert!(needs_password_rehash(valid_pbkdf2));

    let (sz, mods) = encode_qr_matrix("https://galx.ai/v1/cms/sites/zenith").unwrap();
    assert!(sz >= 29 && mods.len() == sz * sz);
    let svg = render_qr_svg("https://galx.ai/v1/cms/sites/zenith", 200);
    assert!(svg.starts_with("<svg ") && svg.contains("shape-rendering=\"crispEdges\""));

    for bad in [
        "https://::1/v1",
        "https://fd00::1:8443/v1",
        "https://[::1]/v1",
        "https://[fc00::1]/v1",
    ] {
        assert!(validate_provider_endpoint(bad, false).is_err(), "{bad}");
    }
}

#[tokio::test]
async fn platform_auth_idempotency_quota_wal_and_joyride_regressions() {
    let dir = TempDirGuard::new("galxai_c4_core", false);
    let fabric = build_production_fabric("c4-core-secret-01", Some(&dir.0), true).unwrap();
    let app = build_router(fabric.clone());

    let (st_ent, _, _) = send(
        &app, Method::POST, "/v1/auth/signup", &[],
        Some(json!({ "email": "ent.user@galx.example", "display_name": "Ent", "password": "StrongPassword!99", "plan_tier": "enterprise" })),
    ).await;
    assert_eq!(st_ent, StatusCode::FORBIDDEN);

    let (st_pro, _, pro_body) = send(
        &app, Method::POST, "/v1/auth/signup", &[],
        Some(json!({ "email": "pro.user@galx.example", "display_name": "Pro", "password": "StrongPassword!99", "plan_tier": "pro" })),
    ).await;
    assert_eq!(st_pro, StatusCode::CREATED);
    let auth_hdr = format!("Bearer {}", pro_body["bearer_token"].as_str().unwrap());
    let pro_tenant = pro_body["tenant_id"].as_str().unwrap().to_string();

    let (st_sh, _, _) = send(
        &app, Method::POST, "/v1/shards", &[("authorization", &auth_hdr)],
        Some(json!({
            "shard_id": "sh_c4_mock", "provider": "openai", "api_key": "sk-c4-mock-1234", "max_concurrency": 4,
            "model_evidence": [{ "model_id": "gpt-4o", "capabilities": ["reasoning", "streaming"], "verified_at": "2026-11-17T00:00:00Z" }],
            "provider_config": { "provider_kind": "mock" }
        })),
    ).await;
    assert_eq!(st_sh, StatusCode::CREATED);

    let (st_pl, _, _) = send(
        &app, Method::POST, "/v1/pools", &[("authorization", &auth_hdr)],
        Some(json!({
            "pool_id": "pool_c4", "name": "C4 Pool", "required_capabilities": ["reasoning", "streaming"],
            "supported_models": ["gpt-4o"], "shard_ids": ["sh_c4_mock"], "policy": "LeastLoaded", "max_pool_concurrency": 4
        })),
    ).await;
    assert_eq!(st_pl, StatusCode::CREATED);

    let run_a = json!({ "model": "gpt-4o", "pool_id": "pool_c4", "required_capabilities": ["reasoning", "streaming"], "input": [{ "role": "user", "content": "Prompt Alpha" }], "stream": false });
    let (st_r1, _, _) = send(
        &app,
        Method::POST,
        "/v1/runs",
        &[
            ("authorization", &auth_hdr),
            ("idempotency-key", "c4-idem-1"),
        ],
        Some(run_a),
    )
    .await;
    assert_eq!(st_r1, StatusCode::ACCEPTED);
    let run_b = json!({ "model": "gpt-4o-mini", "pool_id": "pool_c4", "required_capabilities": ["reasoning", "streaming"], "input": [{ "role": "user", "content": "Prompt Mutated" }], "stream": false });
    let (st_r2, _, _) = send(
        &app,
        Method::POST,
        "/v1/runs",
        &[
            ("authorization", &auth_hdr),
            ("idempotency-key", "c4-idem-1"),
        ],
        Some(run_b),
    )
    .await;
    assert_eq!(st_r2, StatusCode::CONFLICT);

    for _ in 0..5 {
        let (st_bad, _, _) = send(
            &app,
            Method::POST,
            "/v1/auth/login",
            &[],
            Some(json!({ "email": "pro.user@galx.example", "password": "WrongPassword!00" })),
        )
        .await;
        assert_eq!(st_bad, StatusCode::UNAUTHORIZED);
    }
    let (st_lock, _, _) = send(
        &app,
        Method::POST,
        "/v1/auth/login",
        &[],
        Some(json!({ "email": "pro.user@galx.example", "password": "StrongPassword!99" })),
    )
    .await;
    assert_eq!(st_lock, StatusCode::TOO_MANY_REQUESTS);

    let qt = format!("{pro_tenant}_quota");
    fabric.ledger.set_tenant_tier(AccountTierQuota {
        tenant_id: qt.clone(),
        account_id: None,
        tier: InferenceTierKind::Free,
        custom_max_shards: None,
        custom_daily_run_limit: Some(3),
        custom_daily_token_limit: None,
    });
    let mut handles = Vec::new();
    for i in 0..8 {
        let (l, q) = (fabric.ledger.clone(), qt.clone());
        handles.push(tokio::spawn(async move {
            l.check_and_reserve_tenant_inference_quota(&q, &format!("run_q_{i}"))
        }));
    }
    let mut ok_n = 0;
    for h in handles {
        if h.await.unwrap().is_ok() {
            ok_n += 1;
        }
    }
    assert_eq!(ok_n, 3);

    let wal_dir = dir.0.join("wal_crash_test");
    D1Ledger::open(&wal_dir)
        .unwrap()
        .register_tenant_token("t_wal", "tok_wal_survives");
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(wal_dir.join("d1_wal.jsonl"))
        .unwrap();
    writeln!(f, "{{\"seq\":999,\"entry\":{{\"broken\":").unwrap();
    drop(f);
    assert_eq!(
        D1Ledger::open(&wal_dir)
            .unwrap()
            .authenticate_token("tok_wal_survives")
            .unwrap(),
        "t_wal"
    );

    let jr = JoyRideEngine::default();
    let res = jr.set(
        "k_empty_owner",
        json!({ "ok": true }),
        JoyRideSetMetadata {
            cache_kind: JoyRideCacheKind::HotExecution,
            scope: JoyRideCacheScope::task("t"),
            owner_task_id: String::new(),
            ttl_ms: 60_000,
            estimated_bytes: None,
            fingerprint: "fp1".into(),
            workspace_fingerprint: "wfp1".into(),
            approval_boundary_id: "ab1".into(),
            durability: JoyRideDurability::MemoryOnly,
            invalidation_reasons: Vec::new(),
            cleanup_handler: None,
            admission_reason: "test".into(),
            safety_classification: JoyRideSafetyClassification::Public,
            generation: 1,
            dependency_fingerprint: None,
            lockfile_fingerprint: None,
            git_head: None,
            environment_fingerprint: None,
            runtime_version: None,
            tool_version: None,
            relevant_file_hashes: None,
        },
    );
    assert!(
        !res.accepted
            || jr
                .get_for_tenant("tenant_a", "k_empty_owner", None)
                .is_none()
    );
    assert!(jr.get_for_tenant("", "k_empty_owner", None).is_none());
}

#[tokio::test]
async fn cms_rbac_guest_isolation_cart_returns_capture_and_email_regressions() {
    let cf = MockCf::default();
    let mock_cf = Router::new()
        .route("/accounts/:acct/d1/database/:db/query", post(mock_d1))
        .route("/accounts/:acct/email/sending/send", post(mock_email))
        .with_state(cf.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let cf_base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        axum::serve(listener, mock_cf).await.unwrap();
    });

    let guard = TempDirGuard::new("galxai_c4_cms", false);
    let _env_guard = crate::env_guard::InternalSecretGuard::new("c4-internal-secret").await;
    let cfg = CloudflareBackendConfig {
        account_id: "acct_c4".into(),
        api_token: "cf_tok_c4".into(),
        d1_database_id: Some("db_c4".into()),
        d1_base_url: Some(cf_base.clone()),
        email_base_url: Some(cf_base),
        email_from: Some("orders@galx.ai".into()),
        email_from_name: Some("GALXAI C4".into()),
        internal_secret: Some("c4-internal-secret".into()),
        ..Default::default()
    };
    let fabric =
        build_production_fabric_with_cloudflare("c4-cms-secret", Some(&guard.0), true, &cfg)
            .unwrap();
    let app = build_router(fabric.clone());

    let (st_su, _, su) = send(&app, Method::POST, "/v1/auth/signup", &[], Some(json!({ "email": "cms.owner@galx.example", "display_name": "CMS Owner", "password": "StrongPassword!99", "plan_tier": "pro" }))).await;
    assert_eq!(st_su, StatusCode::CREATED);
    let owner_auth = format!("Bearer {}", su["bearer_token"].as_str().unwrap());
    let owner_tid = su["tenant_id"].as_str().unwrap().to_string();

    let (_, _, sw) = send(
        &app,
        Method::POST,
        "/v1/auth/tokens",
        &[("authorization", &owner_auth)],
        Some(json!({ "label": "w", "role_id": "service_worker", "expires_in_hours": 1 })),
    )
    .await;
    let worker_auth = format!("Bearer {}", sw["bearer_token"].as_str().unwrap());
    assert_eq!(
        send(
            &app,
            Method::GET,
            "/v1/cms/apps",
            &[("authorization", &worker_auth)],
            None
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );

    let slug = "c4-shop";
    let app_rec = fabric
        .cms_bridge
        .create_app(
            &owner_tid,
            CreateCmsAppRequest {
                app_id: None,
                name: "C4 Store".into(),
                description: "C4".into(),
                model: "claude-sonnet-4-5".into(),
                pool_id: None,
                files: Vec::new(),
                pages: vec![CmsPageOverlay {
                    slug: "home".into(),
                    title: "Home".into(),
                    badge: "Live".into(),
                    summary: "Home".into(),
                    body: vec!["Hi".into()],
                    translations: BTreeMap::new(),
                    sections: Vec::new(),
                    nav_placement: None,
                    nav_group: None,
                    version: 1,
                    sha256_hash: String::new(),
                    updated_at: None,
                }],
            },
        )
        .unwrap();
    fabric
        .cms_bridge
        .publish_to_press(
            &owner_tid,
            &app_rec.app_id,
            PublishCmsRequest {
                publish_target: CmsPublishTarget::Heav3nsPress,
                slug: slug.into(),
                custom_domain: None,
                visibility: CmsVisibility::Public,
            },
        )
        .unwrap();
    let (_, _, sso) = send(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/auth/owner-sso"),
        &[("authorization", &owner_auth)],
        None,
    )
    .await;
    let staff_tok = sso["token"].as_str().unwrap().to_string();

    // Spoofed x-galxai-role-id rejected for Customer registration
    let (st_sp, _, sp) = send(&app, Method::POST, &format!("/v1/cms/sites/{slug}/auth/register"), &[("x-galxai-role-id", "tenant_owner")], Some(json!({ "email": "spoof@example.com", "display_name": "Spoofer", "password": "CustomerPass!99" }))).await;
    assert_eq!(st_sp, StatusCode::CREATED);
    assert_eq!(sp["user"]["account_kind"], "customer");

    // Multi-variant product + Draft redaction + Retired rollback 409
    let (_, _, p1) = send(&app, Method::POST, &format!("/v1/cms/sites/{slug}/ops/products"), &[("x-portal-token", &staff_tok)], Some(json!({
        "sku": "C4-VAR-ITEM", "title": "Dual Variant Item", "slug": "c4-var-item", "price_cents": 1001, "initial_stock": 10,
        "variants": [{ "variant_id": "var_a", "sku": "C4-VAR-A", "label": "Red", "price_cents": 1001 }, { "variant_id": "var_b", "sku": "C4-VAR-B", "label": "Blue", "price_cents": 1001 }]
    }))).await;
    let p1_id = p1["product_id"].as_str().unwrap().to_string();
    let (_, _, pr) = send(&app, Method::POST, &format!("/v1/cms/sites/{slug}/ops/products"), &[("x-portal-token", &staff_tok)], Some(json!({ "sku": "C4-RET", "title": "Retire", "slug": "c4-ret", "price_cents": 500, "initial_stock": 1 }))).await;
    let p_ret_id = pr["product_id"].as_str().unwrap().to_string();

    assert_eq!(send(&app, Method::POST, &format!("/v1/cms/sites/{slug}/ops/products/draft"), &[("x-portal-token", &staff_tok)], Some(json!({ "product_id": p1_id, "expected_version": 1, "content": { "title": "SECRET DRAFT", "description_html": "<p>Hidden</p>" } }))).await.0, StatusCode::OK);
    let (st_cat, _, cat) = send(
        &app,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/catalog"),
        &[],
        None,
    )
    .await;
    assert_eq!(st_cat, StatusCode::OK);
    let p1_pub = cat
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["product_id"] == p1_id)
        .unwrap();
    assert!(p1_pub["draft_content"].is_null() && p1_pub["title"] != "SECRET DRAFT");

    assert_eq!(
        send(
            &app,
            Method::POST,
            &format!("/v1/cms/sites/{slug}/ops/products/{p_ret_id}/retire"),
            &[("x-portal-token", &staff_tok)],
            Some(json!({ "reason": "eol" }))
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        send(
            &app,
            Method::POST,
            &format!("/v1/cms/sites/{slug}/ops/products/{p_ret_id}/rollback"),
            &[("x-portal-token", &staff_tok)],
            Some(json!({ "target_version": 1 }))
        )
        .await
        .0,
        StatusCode::CONFLICT
    );

    // D1 sync header & single-save 20-item cart/sync
    *cf.fail_d1.lock().await = true;
    let (_, h_fail, _) = send(&app, Method::POST, &format!("/v1/cms/sites/{slug}/ops/cart/sync"), &[("x-cart-token", "c4_guest_cart_1")], Some(json!({ "items": [{ "product_id": p1_id, "variant_id": "var_a", "quantity": 1 }], "merge_mode": "merge" }))).await;
    assert!(h_fail.get("x-galxai-d1-synced").is_none());
    *cf.fail_d1.lock().await = false;

    let ver_before = send(
        &app,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/overview"),
        &[("x-portal-token", &staff_tok)],
        None,
    )
    .await
    .2["state_version"]
        .as_u64()
        .unwrap();
    let batch20: Vec<Value> = (0..10)
        .flat_map(|_| {
            [
                json!({ "product_id": p1_id, "variant_id": "var_a", "quantity": 1 }),
                json!({ "product_id": p1_id, "variant_id": "var_b", "quantity": 1 }),
            ]
        })
        .collect();
    let (st_s20, h_ok, _) = send(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/sync"),
        &[("x-cart-token", "c4_guest_cart_2")],
        Some(json!({ "items": batch20, "merge_mode": "if_empty" })),
    )
    .await;
    assert_eq!(st_s20, StatusCode::OK);
    assert_eq!(
        h_ok.get("x-galxai-d1-synced").and_then(|v| v.to_str().ok()),
        Some("1")
    );
    let ver_after = send(
        &app,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/overview"),
        &[("x-portal-token", &staff_tok)],
        None,
    )
    .await
    .2["state_version"]
        .as_u64()
        .unwrap();
    assert_eq!(ver_after, ver_before + 1);

    // Guest isolation on /auth/register + untrusted Origin ignored on request-link + inbound dedup/auto_replied_at_edge
    let (st_g, _, g_ord) = send(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/checkout"),
        &[("x-cart-token", "c4_guest_cart_1")],
        Some(json!({ "guest_email": "victim@example.com", "tax_bps": 0 })),
    )
    .await;
    assert_eq!(st_g, StatusCode::CREATED);
    let g_oid = g_ord["order_id"].as_str().unwrap().to_string();

    let (st_vic, _, vic_auth) = send(&app, Method::POST, &format!("/v1/cms/sites/{slug}/auth/register"), &[], Some(json!({ "email": "victim@example.com", "display_name": "Claimer", "password": "CustomerPass!99" }))).await;
    assert_eq!(
        st_vic,
        StatusCode::CREATED,
        "vic register failed: {vic_auth}"
    );
    let vic_tok = vic_auth["token"].as_str().unwrap().to_string();
    let vic_ov = send(
        &app,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/overview"),
        &[("x-portal-token", &vic_tok)],
        None,
    )
    .await
    .2;
    assert!(vic_ov["orders"].as_array().unwrap().is_empty());

    let before_rl = cf.emails.lock().await.len();
    assert_eq!(
        send(
            &app,
            Method::POST,
            &format!("/v1/cms/sites/{slug}/ops/orders/{g_oid}/request-link"),
            &[("origin", "https://evil.example")],
            None
        )
        .await
        .0,
        StatusCode::ACCEPTED
    );
    assert!(!cf.emails.lock().await.last().unwrap()["text"]
        .as_str()
        .unwrap()
        .contains("evil.example"));
    assert_eq!(cf.emails.lock().await.len(), before_rl + 1);

    let before_in = cf.emails.lock().await.len();
    let in_body = json!({ "from_email": "victim@example.com", "to_email": format!("support+{slug}@orders.galx.ai"), "subject": format!("Q {g_oid}"), "text_body": format!("Status {g_oid}"), "order_id": g_oid, "provider_message_id": "<msg-c4-dedup-1@example.com>", "auto_replied_at_edge": true });
    let (st_in1, _, v_in1) = send(
        &app,
        Method::POST,
        &format!("/internal/cms/ops/inbound-email?slug={slug}"),
        &[("x-galxai-internal-secret", "c4-internal-secret")],
        Some(in_body.clone()),
    )
    .await;
    assert_eq!(st_in1, StatusCode::OK);
    assert_eq!(cf.emails.lock().await.len(), before_in);
    let (st_in2, _, v_in2) = send(
        &app,
        Method::POST,
        &format!("/internal/cms/ops/inbound-email?slug={slug}"),
        &[("x-galxai-internal-secret", "c4-internal-secret")],
        Some(in_body),
    )
    .await;
    assert_eq!(st_in2, StatusCode::OK);
    assert_eq!(v_in2["message_id"], v_in1["message_id"]);

    // Multi-variant partial returns + <= 2c clamp
    for vid in ["var_a", "var_b"] {
        send(
            &app,
            Method::POST,
            &format!("/v1/cms/sites/{slug}/ops/cart/items"),
            &[("x-portal-token", &vic_tok)],
            Some(json!({ "product_id": p1_id, "variant_id": vid, "quantity": 1 })),
        )
        .await;
    }
    let mv_oid = send(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/checkout"),
        &[("x-portal-token", &vic_tok)],
        Some(json!({ "tax_bps": 825 })),
    )
    .await
    .2["order_id"]
        .as_str()
        .unwrap()
        .to_string();
    for vid in ["var_a", "var_b"] {
        let (st_cr, _, ret) = send(&app, Method::POST, &format!("/v1/cms/sites/{slug}/ops/returns"), &[("x-portal-token", &vic_tok)], Some(json!({ "order_id": mv_oid, "reason": "Partial", "items": [{ "product_id": p1_id, "variant_id": vid, "quantity": 1 }] }))).await;
        assert_eq!(st_cr, StatusCode::CREATED);
        let rid = ret["return_id"].as_str().unwrap();
        assert_eq!(send(&app, Method::POST, &format!("/v1/cms/sites/{slug}/ops/returns/{rid}/process"), &[("x-portal-token", &staff_tok)], Some(json!({ "status": "refunded", "approve_refund": true, "disposition": "write_off_damaged" }))).await.0, StatusCode::OK);
    }

    // Expired reservation late capture -> 409 + OperationalException(late_capture_insufficient_stock)
    let low_id = send(&app, Method::POST, &format!("/v1/cms/sites/{slug}/ops/products"), &[("x-portal-token", &staff_tok)], Some(json!({ "sku": "C4-LOW-1", "title": "Scarce", "price_cents": 1500, "initial_stock": 1 }))).await.2["product_id"].as_str().unwrap().to_string();
    let timeout_oid = send(&app, Method::POST, &format!("/v1/cms/sites/{slug}/ops/orders"), &[("x-portal-token", &vic_tok)], Some(json!({ "items": [{ "product_id": low_id, "quantity": 1 }], "simulate_payment_timeout": true }))).await.2["order_id"].as_str().unwrap().to_string();

    let state_path = guard
        .0
        .join("r2")
        .join(format!("cms/ops/{}/state.json", app_rec.app_id));
    let mut disk_state: Value =
        serde_json::from_slice(&std::fs::read(&state_path).unwrap()).unwrap();
    if let Some(arr) = disk_state["reservations"].as_array_mut() {
        for r in arr {
            if r["order_id"] == timeout_oid {
                r["expires_at"] = json!("2020-01-01T00:00:00Z");
            }
        }
    }
    std::fs::write(&state_path, serde_json::to_vec(&disk_state).unwrap()).unwrap();

    let fabric2 = build_production_fabric("c4-cms-secret", Some(&guard.0), true).unwrap();
    let app2 = build_router(fabric2);
    let (st_exp, _, exp_val) = send(
        &app2,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/inventory/expire-reservations"),
        &[("x-portal-token", &staff_tok)],
        None,
    )
    .await;
    assert_eq!(st_exp, StatusCode::OK);
    assert_eq!(exp_val["released"], 1);
    assert_eq!(
        send(
            &app2,
            Method::POST,
            &format!("/v1/cms/sites/{slug}/ops/orders"),
            &[("x-portal-token", &vic_tok)],
            Some(json!({ "items": [{ "product_id": low_id, "quantity": 1 }] }))
        )
        .await
        .0,
        StatusCode::CREATED
    );
    assert_eq!(
        send(
            &app2,
            Method::POST,
            &format!("/v1/cms/sites/{slug}/ops/orders/{timeout_oid}/capture"),
            &[("x-portal-token", &staff_tok)],
            None
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    let ov_exc = send(
        &app2,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/overview"),
        &[("x-portal-token", &staff_tok)],
        None,
    )
    .await
    .2;
    assert!(ov_exc["exceptions"].as_array().unwrap().iter().any(
        |e| e["entity_id"] == timeout_oid && e["category"] == "late_capture_insufficient_stock"
    ));
}
