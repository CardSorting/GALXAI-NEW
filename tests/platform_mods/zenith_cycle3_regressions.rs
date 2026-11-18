// [LAYER: UI]
//! Zenith Commission Cycle 3 Regression Suite
//! Covers Cycle 3 remediations across PLUMBING, CORE/Federation/Storage,
//! C17 Commerce/Fulfillment/Webhooks, C18 Product Domain Integrity, and SSR Admin RBAC.

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use tower::ServiceExt;

use crate::c18_harness;
use c18_harness::{send_json, send_json_raw, TempDirCleanup};

use galxai::api::build_router;
use galxai::core::joyride::{
    ExecutionIdentityV1, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability,
    JoyRideSafetyClassification, JoyRideSetMetadata,
};
use galxai::domain::types::{
    AccountTierQuota, Capability, ChatMessage, CmsPageOverlay, CmsPublishTarget, CmsVisibility,
    CreateCmsAppRequest, InferenceTierKind, ModelEvidence, NormalizedResult, ProviderKind,
    PublishCmsRequest, RunStatus, RunSubmissionRequest, SelectionPolicy, UsageRecord, WorkloadPool,
};
use galxai::plumbing::crypto::{hmac_sha256, verify_stripe_webhook_signature};
use galxai::plumbing::html::safe_script_json;
use galxai::plumbing::qr::encode_qr_matrix;
use galxai::storage::R2ObjectStore;
use galxai::{build_default_fabric, build_production_fabric};

#[test]
fn test_cycle3_plumbing_qr_v11_stripe_abs_diff_and_script_json_escaping() {
    // 1. QR Version 11 (61x61, max_bytes = 248) encodes up to 248-byte URLs without panic/underflow
    let url_248 = format!(
        "https://example.com/{}",
        "a".repeat(248 - "https://example.com/".len())
    );
    assert_eq!(url_248.len(), 248);
    let (dim, modules) = encode_qr_matrix(&url_248).expect("Version 11 must fit 248 bytes");
    assert_eq!(dim, 61);
    assert_eq!(modules.len(), dim * dim);

    // 2. Stripe webhook timestamp check handles extreme signed delta via abs_diff without overflow panic
    let secret = "whsec_cycle3_extreme_ts";
    let body = b"{\"event_id\":\"evt_extreme\"}";
    let bad = verify_stripe_webhook_signature(
        secret,
        &format!("t={},v1={}", i64::MIN, "00".repeat(32)),
        body,
        i64::MAX,
        300,
    );
    assert!(bad.is_err());

    let now_ts = i64::MAX - 5;
    let mut signed = format!("{now_ts}.").into_bytes();
    signed.extend_from_slice(body);
    let sig_hex = hex::encode(hmac_sha256(secret.as_bytes(), &signed));
    let good = verify_stripe_webhook_signature(
        secret,
        &format!("t={now_ts},v1={sig_hex}"),
        body,
        i64::MAX,
        300,
    );
    assert!(good.is_ok());

    // 3. safe_script_json neutralizes script breakout and JS line terminators while remaining valid JSON
    let payload = json!({
        "msg": "</script><script>alert(1)</script><!--comment-->\u{2028}\u{2029}"
    });
    let escaped = safe_script_json(&payload);
    assert!(!escaped.contains("</script"));
    assert!(!escaped.contains("<!--"));
    assert!(!escaped.contains('\u{2028}'));
    assert!(!escaped.contains('\u{2029}'));
    let reparsed: Value =
        serde_json::from_str(&escaped).expect("escaped output remains valid JSON");
    assert_eq!(reparsed, payload);
}

#[tokio::test]
async fn test_cycle3_core_long_context_pool_cache_isolation_and_r2_bounds() {
    let dir = std::env::temp_dir().join(format!("galxai-c3-core-{}", uuid::Uuid::new_v4()));
    let _cleanup = TempDirCleanup(dir.clone());

    let cap_parsed: Capability = serde_json::from_str("\"long_context\"").unwrap();
    assert_eq!(cap_parsed, Capability::LongContext);

    let make_req = |pool: &str| RunSubmissionRequest {
        model: "gpt-long-1".to_string(),
        provider: Some(ProviderKind::OpenAI),
        pool_id: Some(pool.to_string()),
        required_capabilities: vec![Capability::LongContext],
        input: vec![ChatMessage {
            role: "user".to_string(),
            content: "Summarize quarterly financials".to_string(),
        }],
        stream: false,
        application_id: None,
        tenant_application_id: None,
    };
    let id_a = ExecutionIdentityV1::from_submission("t_c3", &make_req("pool_a"));
    let id_b = ExecutionIdentityV1::from_submission("t_c3", &make_req("pool_b"));
    assert_ne!(id_a.compute_cache_key().key, id_b.compute_cache_key().key);

    let fabric = build_default_fabric("c3-core-secret");
    fabric.ledger.register_tenant_token("t_c3", "tok_c3");
    fabric
        .shard_registry
        .register_shard(
            "t_c3",
            "sh_c3",
            ProviderKind::OpenAI,
            "provider-credential-c3",
            4,
            vec![ModelEvidence {
                model_id: "gpt-long-1".to_string(),
                capabilities: [Capability::LongContext, Capability::Streaming]
                    .into_iter()
                    .collect(),
                verified_at: chrono::Utc::now(),
                expires_at: None,
            }],
            HashMap::new(),
        )
        .unwrap();
    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: "pool_c3".to_string(),
            tenant_id: "t_c3".to_string(),
            name: "Long Context Pool".to_string(),
            required_capabilities: [Capability::LongContext].into_iter().collect(),
            supported_models: ["gpt-long-1".to_string()].into_iter().collect(),
            shard_ids: vec!["sh_c3".to_string()],
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency: 4,
        })
        .unwrap();

    assert!(fabric
        .router
        .verify_cache_hit_admission(
            "t_c3",
            Some("pool_c3"),
            "gpt-long-1",
            Some(ProviderKind::OpenAI),
            &[Capability::LongContext],
        )
        .is_ok());

    let req_hit = make_req("pool_c3");
    let key_mat = ExecutionIdentityV1::from_submission("t_c3", &req_hit).compute_cache_key();
    let cached_payload = serde_json::to_value(NormalizedResult {
        run_id: "run_seed".to_string(),
        tenant_id: "t_c3".to_string(),
        provider: ProviderKind::OpenAI,
        model: "gpt-long-1".to_string(),
        shard_id: "sh_c3".to_string(),
        output_text: "cached c3 summary".to_string(),
        tool_calls: vec![],
        usage: UsageRecord {
            prompt_tokens: 10,
            completion_tokens: 5,
            total_tokens: 15,
        },
        completed_at: chrono::Utc::now(),
        application_id: None,
        tenant_application_id: None,
    })
    .unwrap();
    let set_res = fabric.joyride.set(
        &key_mat.key,
        cached_payload,
        JoyRideSetMetadata {
            cache_kind: JoyRideCacheKind::HotExecution,
            scope: JoyRideCacheScope::task("t_c3"),
            owner_task_id: "t_c3".to_string(),
            ttl_ms: 60_000,
            estimated_bytes: None,
            fingerprint: key_mat.fingerprint,
            workspace_fingerprint: String::new(),
            approval_boundary_id: String::new(),
            durability: JoyRideDurability::MemoryOnly,
            invalidation_reasons: Vec::new(),
            cleanup_handler: None,
            admission_reason: "seed".to_string(),
            safety_classification: JoyRideSafetyClassification::Workspace,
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
    assert!(set_res.accepted, "{}", set_res.reason);

    // Exhausted shard daily_run_limit=0 blocks even a seeded cache hit via verify_cache_hit_admission
    fabric
        .ledger
        .set_shard_quota("t_c3", "sh_c3", Some(0), None)
        .unwrap();
    assert!(
        fabric
            .submit_run("t_c3", None, make_req("pool_c3"))
            .is_err(),
        "exhausted shard quota must block even cache hits"
    );

    // With shard quota restored and tenant daily_run_limit=1, first hit succeeds with 0 billable tokens; second blocks
    fabric
        .ledger
        .set_shard_quota("t_c3", "sh_c3", Some(10), None)
        .unwrap();
    fabric.ledger.set_tenant_tier(AccountTierQuota {
        tenant_id: "t_c3".to_string(),
        account_id: None,
        tier: InferenceTierKind::Standard,
        custom_max_shards: None,
        custom_daily_run_limit: Some(1),
        custom_daily_token_limit: Some(5),
    });

    let hit_run = fabric
        .submit_run("t_c3", None, req_hit)
        .expect("seeded cache hit should succeed under daily_run_limit=1");
    assert_eq!(hit_run.run_status, RunStatus::Succeeded);
    assert_eq!(
        fabric
            .r2
            .load_result("t_c3", &hit_run.run_id)
            .unwrap()
            .output_text,
        "cached c3 summary"
    );
    assert_eq!(
        fabric.ledger.get_quota_summary("t_c3")["usage"]["tokens_used"],
        0
    );
    assert!(
        fabric
            .submit_run("t_c3", None, make_req("pool_c3"))
            .is_err(),
        "exhausted tenant quota must block subsequent cache hits"
    );

    let r2 = Arc::new(R2ObjectStore::open(dir.join("r2")).unwrap());
    assert!(r2.put_if_absent("tenants/t_c3/cas/k1", b"first".to_vec()));
    assert!(!r2.put_if_absent("tenants/t_c3/cas/k1", b"second".to_vec()));
    assert_eq!(
        r2.get_bytes("tenants/t_c3/cas/k1").unwrap(),
        b"first".to_vec()
    );

    for i in 0..4120usize {
        r2.put_bytes(
            &format!("tenants/t_c3/cas/blob_{i}"),
            format!("v_{i}").into_bytes(),
        );
    }
    assert_eq!(
        r2.get_bytes("tenants/t_c3/cas/blob_0").unwrap(),
        b"v_0".to_vec(),
        "evicted keys must still read transparently from durable disk"
    );
}

async fn setup_c3_site(
    dir: &std::path::Path,
    slug: &str,
) -> (galxai::execution::HeavensFabric, axum::Router, String) {
    let fabric = build_production_fabric("c3-master-secret", Some(dir), true).unwrap();
    fabric.ledger.register_tenant_token("tenant_c3", "tok_c3");
    fabric
        .ledger
        .register_tenant_token("tenant_other", "tok_other");
    let app = fabric
        .cms_bridge
        .create_app(
            "tenant_c3",
            CreateCmsAppRequest {
                app_id: Some(format!("app_{}", slug.replace('-', "_"))),
                name: "Cycle 3 Storefront".to_string(),
                description: "Regression verification site".to_string(),
                model: "mock-1".to_string(),
                pool_id: None,
                files: vec![],
                pages: vec![CmsPageOverlay {
                    slug: "home".to_string(),
                    title: "Home".to_string(),
                    badge: "Store".to_string(),
                    summary: "Home".to_string(),
                    body: vec!["Cycle 3".to_string()],
                    sections: vec![],
                    nav_placement: None,
                    nav_group: None,
                    translations: Default::default(),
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
            "tenant_c3",
            &app.app_id,
            PublishCmsRequest {
                publish_target: CmsPublishTarget::Heav3nsPress,
                slug: slug.to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
            },
        )
        .unwrap();
    let router = build_router(fabric.clone());
    let (st, sso) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/auth/owner-sso"),
        Some("tok_c3"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let owner_tok = sso["token"].as_str().unwrap().to_string();
    (fabric, router, owner_tok)
}

#[tokio::test]
async fn test_cycle3_commerce_returns_capture_gate_promo_and_webhook_currency() {
    let dir = std::env::temp_dir().join(format!("galxai-c3-comm-{}", uuid::Uuid::new_v4()));
    let _cleanup = TempDirCleanup(dir.clone());
    let slug = "c3-comm";
    let (_fabric, router, owner_tok) = setup_c3_site(&dir, slug).await;

    let (_, cust) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/auth/register"),
        None,
        None,
        None,
        Some(json!({
            "email": "buyer@example.com",
            "display_name": "Buyer",
            "password": "StrongPassword#2026"
        })),
    )
    .await;
    let cust_tok = cust["token"].as_str().unwrap().to_string();

    // Create product with EUR & USD price books
    let (st_p, prod) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/products"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "sku": "C3-PB-1",
            "title": "Global Hardware",
            "category": "hardware",
            "price_cents": 4000,
            "currency": "USD",
            "initial_stock": 5
        })),
    )
    .await;
    assert_eq!(st_p, StatusCode::CREATED);
    let pid = prod["product_id"].as_str().unwrap().to_string();
    let (st_d, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/products/draft"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "product_id": pid,
            "expected_version": 1,
            "price_books": [
                { "price_book_id": "pb_eu", "storefront_id": "default", "market": "EU", "currency": "EUR", "unit_price_cents": 3500 },
                { "price_book_id": "pb_us", "storefront_id": "default", "market": "US", "currency": "USD", "unit_price_cents": 4000 }
            ]
        })),
    )
    .await;
    assert_eq!(st_d, StatusCode::OK);
    let (st_pub, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/products/{pid}/publish"),
        None,
        Some(&owner_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_pub, StatusCode::OK);

    // Price book resolves matching currency ("EUR" -> 3500)
    let (st_ofr, ofr) = send_json(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/products/{pid}/page?currency=EUR&market=EU"),
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_ofr, StatusCode::OK);
    assert_eq!(ofr["price_cents"], 3500);
    assert_eq!(ofr["currency"], "EUR");

    // Create 1-use promo PROMO10
    let (st_pr, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/promotions"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "code": "PROMO10",
            "kind": "percent_bps",
            "value": 1000,
            "usage_limit": 1
        })),
    )
    .await;
    assert_eq!(st_pr, StatusCode::CREATED);

    // Order #1 (captured, unfulfilled): unshipped return releases reserved without inflating on_hand
    let (st_o1, ord1) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/orders"),
        None,
        Some(&cust_tok),
        None,
        Some(json!({ "items": [{ "product_id": pid, "quantity": 1 }], "promo_code": "PROMO10" })),
    )
    .await;
    assert_eq!(st_o1, StatusCode::CREATED);
    let o1_id = ord1["order_id"].as_str().unwrap().to_string();

    let (st_r1, r1) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/returns"),
        None,
        Some(&cust_tok),
        None,
        Some(json!({ "order_id": o1_id, "reason": "cancel unshipped", "items": [{ "product_id": pid, "quantity": 1 }] })),
    )
    .await;
    assert_eq!(st_r1, StatusCode::CREATED);
    let r1_id = r1["return_id"].as_str().unwrap().to_string();
    let (st_p1, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/returns/{r1_id}/process"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "status": "refunded", "approve_refund": true, "disposition": "restock" })),
    )
    .await;
    assert!(st_p1.is_success());

    // Order #2 (payment timeout => Pending/Ambiguous): cannot fulfill before capture, rejects mismatched webhook, then capture -> fulfill -> write_off_damaged
    let (st_o2, ord2) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/orders"),
        None,
        Some(&cust_tok),
        None,
        Some(json!({ "items": [{ "product_id": pid, "quantity": 1 }], "simulate_payment_timeout": true })),
    )
    .await;
    assert_eq!(st_o2, StatusCode::CREATED);
    let o2_id = ord2["order_id"].as_str().unwrap().to_string();

    let (st_ful_early, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/orders/{o2_id}/fulfill"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "carrier": "UPS", "tracking_number": "PREMATURE" })),
    )
    .await;
    assert!(
        !st_ful_early.is_success(),
        "uncaptured order must not fulfill"
    );

    let (st_wh_bad, wh_ord) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/payments/webhook"),
        None,
        None,
        None,
        Some(json!({
            "event_id": "evt_bad_ccy",
            "order_id": o2_id,
            "provider_ref": "ch_bad",
            "outcome": "captured",
            "amount_cents": 1,
            "currency": "EUR"
        })),
    )
    .await;
    assert_eq!(st_wh_bad, StatusCode::OK);
    assert_ne!(
        wh_ord["payment_status"], "captured",
        "mismatched webhook must refuse settlement and keep payment uncaptured"
    );

    let (st_cap, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/orders/{o2_id}/capture"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "provider_ref": "ch_good" })),
    )
    .await;
    assert_eq!(st_cap, StatusCode::OK);

    let (st_ful, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/orders/{o2_id}/fulfill"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "carrier": "UPS", "tracking_number": "TRK_C3_2" })),
    )
    .await;
    assert!(st_ful.is_success());

    let (st_r2, r2) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/returns"),
        None,
        Some(&cust_tok),
        None,
        Some(json!({ "order_id": o2_id, "reason": "damaged in transit", "items": [{ "product_id": pid, "quantity": 1 }] })),
    )
    .await;
    assert_eq!(st_r2, StatusCode::CREATED);
    let r2_id = r2["return_id"].as_str().unwrap().to_string();
    let (st_p2, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/returns/{r2_id}/process"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "status": "refunded", "approve_refund": true, "disposition": "write_off_damaged" })),
    )
    .await;
    assert!(st_p2.is_success());

    // Inventory snapshot should now have on_hand=5 (not 6!) and damaged=1; adjusting below damaged floor (e.g. -5) must fail!
    let (st_ov, snap) = send_json(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/overview"),
        None,
        Some(&owner_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_ov, StatusCode::OK);
    let lvl = snap["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["product_id"] == pid)
        .unwrap();
    assert_eq!(lvl["on_hand"], 5);
    assert_eq!(lvl["reserved"], 0);
    assert_eq!(lvl["damaged"], 1);
    assert!(snap["exceptions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["entity_id"] == o2_id && e["category"] == "webhook_amount_mismatch"));

    let (st_floor, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/inventory/adjust"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "product_id": pid, "delta": -5, "reason": "below damaged floor" })),
    )
    .await;
    assert!(
        !st_floor.is_success(),
        "must not adjust on_hand below reserved+damaged+quarantined"
    );
}

#[tokio::test]
async fn test_cycle3_c18_relations_retired_410_import_xss_and_ssr_admin_rbac() {
    let dir = std::env::temp_dir().join(format!("galxai-c3-c18-{}", uuid::Uuid::new_v4()));
    let _cleanup = TempDirCleanup(dir.clone());
    let slug = "c3-c18";
    let (_fabric, router, owner_tok) = setup_c3_site(&dir, slug).await;

    // 1. Create live, draft, and retired products
    let (_, p_live) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/products"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "sku": "C3-LIVE", "title": "Live SKU", "slug": "live-sku", "price_cents": 2000, "initial_stock": 2 })),
    )
    .await;
    let (_, p_draft) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/products"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "sku": "C3-DRAFT", "title": "Draft SKU", "slug": "draft-sku", "publish_state": "draft", "price_cents": 2000, "initial_stock": 2 })),
    )
    .await;
    let (_, p_ret) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/products"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "sku": "C3-RET", "title": "Retired SKU", "slug": "retired-sku", "price_cents": 2000, "initial_stock": 2 })),
    )
    .await;
    let live_id = p_live["product_id"].as_str().unwrap().to_string();
    let draft_id = p_draft["product_id"].as_str().unwrap().to_string();
    let ret_id = p_ret["product_id"].as_str().unwrap().to_string();

    let (st_ret, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/products/{ret_id}/retire"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "reason": "end of life" })),
    )
    .await;
    assert_eq!(st_ret, StatusCode::OK);

    // Draft relationship target allowed; Retired target blocked!
    let rel_uri = format!("/v1/cms/sites/{slug}/ops/relationships");
    let (st_rel_draft, _) = send_json(&router, Method::POST, &rel_uri, None, Some(&owner_tok), None, Some(json!({
        "source_product_id": live_id, "target_product_id": draft_id, "kind": "related", "evidence": "Verified compatibility"
    }))).await;
    assert!(st_rel_draft.is_success());

    let (st_rel_ret, _) = send_json(&router, Method::POST, &rel_uri, None, Some(&owner_tok), None, Some(json!({
        "source_product_id": live_id, "target_product_id": ret_id, "kind": "related", "evidence": "Retired target attempt"
    }))).await;
    assert_eq!(st_rel_ret, StatusCode::CONFLICT);

    let (st_410, _, _) = send_json_raw(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/products/{ret_id}/page"),
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_410, StatusCode::GONE);

    let (st_imp, batch) = send_json(&router, Method::POST, &format!("/v1/cms/sites/{slug}/ops/imports/stage"), None, Some(&owner_tok), None, Some(json!({
        "source_system": "erp",
        "transform_version": "1",
        "items": [{ "external_id": "ext-xss-1", "sku": "C3-IMP-1", "title": "Imported Widget", "price_cents": 1500, "initial_stock": 3, "description_html": "<p>Clean</p><script>alert(1)</script>" }]
    }))).await;
    assert_eq!(st_imp, StatusCode::CREATED);
    let batch_id = batch["batch_id"].as_str().unwrap().to_string();
    let (st_commit, commit_res) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/imports/{batch_id}/commit"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(st_commit, StatusCode::OK);
    if commit_res["committed_count"].as_u64().unwrap_or(0) > 0 {
        let (_, imp_ov) = send_json(
            &router,
            Method::GET,
            &format!("/v1/cms/sites/{slug}/ops/overview"),
            None,
            Some(&owner_tok),
            None,
            None,
        )
        .await;
        assert!(!imp_ov.to_string().contains("<script>alert(1)</script>"));
    }

    let esc_req = Request::builder()
        .method(Method::POST)
        .uri(format!("/v1/cms/sites/{slug}/auth/register"))
        .header("content-type", "application/json")
        .header("x-galxai-role-id", "site_owner")
        .body(Body::from(serde_json::to_vec(&json!({ "email": "escalate@example.com", "display_name": "Escalator", "password": "StrongPassword#2026" })).unwrap()))
        .unwrap();
    let esc_resp = router.clone().oneshot(esc_req).await.unwrap();
    assert_eq!(esc_resp.status(), StatusCode::CREATED);
    let esc_bytes = axum::body::to_bytes(esc_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let esc_json: Value = serde_json::from_slice(&esc_bytes).unwrap();
    assert_eq!(esc_json["user"]["role"], "customer_standard");
    let cust_portal_tok = esc_json["token"].as_str().unwrap().to_string();

    let admin_uri = format!("/v1/cms/sites/{slug}/admin");
    for (hdr, val, expected) in [
        (None, None, StatusCode::UNAUTHORIZED),
        (
            Some(header::AUTHORIZATION.as_str()),
            Some("Bearer tok_other"),
            StatusCode::FORBIDDEN,
        ),
        (
            Some("x-portal-token"),
            Some(cust_portal_tok.as_str()),
            StatusCode::FORBIDDEN,
        ),
        (
            Some("x-portal-token"),
            Some(owner_tok.as_str()),
            StatusCode::OK,
        ),
    ] {
        let mut builder = Request::builder().uri(&admin_uri);
        if let (Some(k), Some(v)) = (hdr, val) {
            builder = builder.header(k, v);
        }
        let resp = router
            .clone()
            .oneshot(builder.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            expected,
            "unexpected status for header={hdr:?}"
        );
    }
}
