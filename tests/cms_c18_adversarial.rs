// [LAYER: UI]
//! Commission 18 Adversarial Product Domain Integrity Scenarios (Scenarios A–L):
//! A. Product rename + slug change + HTTP 301 redirect + collision conflict
//! B. Concurrent draft version conflict (409), draft/publish isolation & rollback
//! C. Variant/SKU change & retirement invalidates cart before checkout
//! D. Promotion expiration & redemption exhaustion block stale cart checkout
//! E. Concurrent checkout race for last unit (zero oversell)
//! F. Relationship & recommendation filtering (unverified/retired/incompatible excluded + provenance)
//! G. Authoritative search & checkout visibility guard after unpublish
//! H. Multi-storefront/market pricing, currency, visibility & configuration rules
//! I. Resumable staged import recovery + zero duplicates + field_owners preservation
//! J. Historical order line snapshot immutability across post-order catalog changes
//! K. Deterministic projection rebuild & reconcile idempotency across restart
//! L. Adversarial stored XSS (`<script>`, `onerror=`) & unsafe media URL rejection/quarantine

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use chrono::{Duration, Utc};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use galxai::api::build_router;
use galxai::build_production_fabric;
use galxai::domain::types::{
    CmsPageOverlay, CmsPublishTarget, CmsVisibility, CreateCmsAppRequest, PublishCmsRequest,
};

struct TempDirCleanup(std::path::PathBuf);
impl Drop for TempDirCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn send_json_raw(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    portal_tok: Option<&str>,
    cart_tok: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Option<String>, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(b) = bearer {
        builder = builder.header("authorization", format!("Bearer {b}"));
    }
    if let Some(p) = portal_tok {
        builder = builder.header("x-portal-token", p);
    }
    if let Some(c) = cart_tok {
        builder = builder.header("x-cart-token", c);
    }
    let req = if let Some(json_body) = body {
        builder
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&json_body).unwrap()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let location = resp
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, location, val)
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
    let (st, _loc, val) = send_json_raw(app, method, uri, bearer, portal_tok, cart_tok, body).await;
    (st, val)
}

fn setup_store(
    data_dir: &std::path::Path,
    init: bool,
) -> (galxai::execution::HeavensFabric, axum::Router) {
    let fabric = build_production_fabric("c18-master-secret", Some(data_dir), true).unwrap();
    fabric.ledger.register_tenant_token("tenant_c18", "tok_c18");
    if init {
        let app = fabric
            .cms_bridge
            .create_app(
                "tenant_c18",
                CreateCmsAppRequest {
                    app_id: Some("app_c18".to_string()),
                    name: "C18 Catalog Integrity Store".to_string(),
                    description: "Commission 18 storefront".to_string(),
                    model: "claude-sonnet-4-5".to_string(),
                    pool_id: None,
                    files: vec![],
                    pages: vec![CmsPageOverlay {
                        slug: "home".to_string(),
                        title: "Home".to_string(),
                        badge: "Catalog".to_string(),
                        summary: "Domain Integrity Store".to_string(),
                        body: vec!["Authoritative Commerce".to_string()],
                        sections: vec![],
                        nav_placement: None,
                        nav_group: None,
                        translations: std::collections::BTreeMap::new(),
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
                "tenant_c18",
                &app.app_id,
                PublishCmsRequest {
                    publish_target: CmsPublishTarget::Heav3nsPress,
                    slug: "c18-store".to_string(),
                    visibility: CmsVisibility::Public,
                    custom_domain: None,
                },
            )
            .unwrap();
    }
    let router = build_router(fabric.clone());
    (fabric, router)
}

#[tokio::test]
async fn test_commission18_scenarios_a_b_c_g_j_l() {
    let dir = std::env::temp_dir().join(format!("galxai-c18-ab-{}", uuid::Uuid::new_v4()));
    let _cleanup = TempDirCleanup(dir.clone());
    let (_fabric, router) = setup_store(&dir, true);

    let (st, owner) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c18-store/auth/owner-sso",
        Some("tok_c18"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let owner_tok = owner["token"].as_str().unwrap().to_string();

    let (st, buyer) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/auth/register",
        None, None, None,
        Some(json!({ "email": "alice.c18@example.com", "display_name": "Alice", "password": "C18-Buyer#Password1" })),
    ).await;
    assert_eq!(st, StatusCode::CREATED);
    let buyer_tok = buyer["token"].as_str().unwrap().to_string();

    // Create base product v1 with two variants
    let (st, prod) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/products",
        None, Some(&owner_tok), None,
        Some(json!({
            "sku": "SYNTH-PRO",
            "title": "Synthesizer Pro Original",
            "slug": "synthesizer-pro-v1",
            "category": "Audio",
            "price_cents": 25000,
            "initial_stock": 10,
            "variants": [
                { "variant_id": "var_blk", "sku": "SYNTH-BLK-1", "label": "Obsidian Black", "price_cents": 25000, "attributes": {"color": "black"}, "min_qty": 1 },
                { "variant_id": "var_slv", "sku": "SYNTH-SLV-1", "label": "Silver", "price_cents": 26500, "attributes": {"color": "silver"}, "min_qty": 1 }
            ]
        })),
    ).await;
    assert_eq!(st, StatusCode::CREATED);
    let pid = prod["product_id"].as_str().unwrap().to_string();

    // Scenario L: Stored XSS & unsafe media URL blocked on draft & product create
    let (st, _) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c18-store/ops/products/draft",
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "product_id": pid,
            "expected_version": 1,
            "content": { "title": "Safe", "description_html": "<p>Hi</p><script>alert(1)</script>" }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/products",
        None, Some(&owner_tok), None,
        Some(json!({
            "sku": "XSS-IMG-1",
            "title": "Bad Img",
            "price_cents": 1000,
            "media": [{ "media_id": "m1", "url": "javascript:alert(1)", "alt_text": "bad", "sort_order": 0 }]
        })),
    ).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Scenario B: Concurrency conflict + draft isolation + publish + rollback
    let (st, d_v2) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/products/draft",
        None, Some(&owner_tok), None,
        Some(json!({
            "product_id": pid,
            "expected_version": 1,
            "price_cents": 28000,
            "content": { "title": "Synthesizer Pro UNPUBLISHED DRAFT", "description_html": "<p>Updated studio spec</p>", "seo_title": "Draft" }
        })),
    ).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(d_v2["version"], 2);

    // Second staff edit with stale expected_version=1 MUST fail 409 Conflict
    let (st, _) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/products/draft",
        None, Some(&owner_tok), None,
        Some(json!({ "product_id": pid, "expected_version": 1, "content": { "title": "Stale Overwrite", "description_html": "no" } })),
    ).await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Public storefront STILL sees v1 published title & price, never unpublished draft content
    let (st, pub_page_v1) = send_json(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/c18-store/products/{pid}/page"),
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(pub_page_v1["title"], "Synthesizer Pro Original");
    assert_eq!(pub_page_v1["price_cents"], 25000);

    // Publish v2 then check customer sees v2
    let (st, pub_v2) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c18-store/ops/products/{pid}/publish"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "expected_version": 2 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(pub_v2["published_version"], 2);

    let (st, pub_page_v2) = send_json(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/c18-store/products/{pid}"),
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(pub_page_v2["title"], "Synthesizer Pro UNPUBLISHED DRAFT");

    // Scenario A: Change slug -> old slug yields HTTP 301 Location + canonical_url works; collision rejected
    let v_now = pub_v2["version"].as_u64().unwrap();
    let (st, slugged) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c18-store/ops/products/{pid}/slug"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "new_slug": "synth-pro-mk2", "expected_version": v_now })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(slugged["slug"], "synth-pro-mk2");

    let (st, loc, redir) = send_json_raw(
        &router,
        Method::GET,
        "/v1/cms/sites/c18-store/product-url/resolve?slug=synthesizer-pro-v1",
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::MOVED_PERMANENTLY);
    assert_eq!(
        loc.as_deref(),
        Some("/v1/cms/sites/c18-store/products/synth-pro-mk2")
    );
    assert_eq!(redir["status"], "redirect");
    assert_eq!(redir["canonical_slug"], "synth-pro-mk2");

    // Following canonical_url resolves 200 OK
    let (st, canon_page) = send_json(
        &router,
        Method::GET,
        "/v1/cms/sites/c18-store/products/synth-pro-mk2",
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(canon_page["product_id"], pid);

    // Creating or renaming another product onto colliding slug MUST return 409 Conflict
    let (st, other) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/products",
        None, Some(&owner_tok), None,
        Some(json!({ "sku": "SYNTH-OTHER", "title": "Other Synth", "slug": "other-synth", "price_cents": 19000, "initial_stock": 2 })),
    ).await;
    assert_eq!(st, StatusCode::CREATED);
    let other_id = other["product_id"].as_str().unwrap();
    let (st_col, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c18-store/ops/products/{other_id}/slug"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "new_slug": "synth-pro-mk2", "expected_version": 1 })),
    )
    .await;
    assert_eq!(st_col, StatusCode::CONFLICT);
    // Retiring without replacement yields 410 Gone on URL resolution
    let (st_ret, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c18-store/ops/products/{other_id}/retire"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "reason": "end_of_life" })),
    )
    .await;
    assert_eq!(st_ret, StatusCode::OK);
    let (st_gone, _, gone_body) = send_json_raw(
        &router,
        Method::GET,
        "/v1/cms/sites/c18-store/product-url/resolve?slug=other-synth",
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_gone, StatusCode::GONE);
    assert_eq!(gone_body["status"], "retired");

    // Scenario J: Buyer places order at v2 price, then admin rolls back to v1 -> historical order stays unchanged
    let (st, _) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c18-store/ops/cart/items",
        None,
        Some(&buyer_tok),
        None,
        Some(json!({ "product_id": pid, "variant_id": "var_slv", "quantity": 1 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, ord) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c18-store/ops/cart/checkout",
        None,
        Some(&buyer_tok),
        None,
        Some(json!({ "tax_bps": 0 })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let orig_line_sku = ord["items"][0]["sku"].as_str().unwrap().to_string();
    let orig_line_price = ord["items"][0]["unit_price_cents"].as_i64().unwrap();
    let orig_line_title = ord["items"][0]["title"].as_str().unwrap().to_string();
    assert_eq!(orig_line_sku, "SYNTH-SLV-1");
    assert_eq!(orig_line_price, 26500);

    // Admin rolls back to v1
    let (st, rb) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c18-store/ops/products/{pid}/rollback"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "target_version": 1 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(rb["title"], "Synthesizer Pro Original");
    // Historical order line item MUST remain immutable
    let (st, ov) = send_json(
        &router,
        Method::GET,
        "/v1/cms/sites/c18-store/ops/overview",
        None,
        Some(&owner_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let saved_ord = ov["orders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["order_id"] == ord["order_id"])
        .unwrap();
    assert_eq!(saved_ord["items"][0]["sku"], orig_line_sku);
    assert_eq!(saved_ord["items"][0]["unit_price_cents"], orig_line_price);
    assert_eq!(saved_ord["items"][0]["title"], orig_line_title);

    // Scenario C: Buyer adds variant to cart, admin renames SKU -> revalidation flags TermsChanged & checkout blocks 409
    let (st, _) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c18-store/ops/cart/items",
        None,
        Some(&buyer_tok),
        None,
        Some(json!({ "product_id": pid, "variant_id": "var_blk", "quantity": 1 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let v_cfg = rb["version"].as_u64().unwrap();
    let (st, _) = send_json(
        &router, Method::POST, &format!("/v1/cms/sites/c18-store/ops/products/{pid}/variants"),
        None, Some(&owner_tok), None,
        Some(json!({
            "expected_version": v_cfg,
            "variants": [{ "variant_id": "var_blk", "sku": "SYNTH-BLK-MK2", "label": "Obsidian Matte", "price_cents": 25000, "min_qty": 1 }]
        })),
    ).await;
    assert_eq!(st, StatusCode::OK);
    let (st, reval) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c18-store/ops/cart/revalidate",
        None,
        Some(&buyer_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(reval["overall_status"], "terms_changed_action_required");
    let (st, _) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c18-store/ops/cart/checkout",
        None,
        Some(&buyer_tok),
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Scenario G: Unpublish removes product from search AND blocks authoritative offer/checkout
    let (st, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c18-store/ops/products/{pid}/unpublish"),
        None,
        Some(&owner_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, search) = send_json(
        &router,
        Method::GET,
        "/v1/cms/sites/c18-store/search/products?q=SYNTH",
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(search["items"].as_array().unwrap().len(), 0);
    let (st, ofr_unpub) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c18-store/ops/offers/resolve",
        None,
        None,
        None,
        Some(json!({ "product_id": pid, "quantity": 1 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ofr_unpub["eligible"], false);
}

#[tokio::test]
async fn test_commission18_scenarios_d_e_f_h_i_k() {
    let dir = std::env::temp_dir().join(format!("galxai-c18-df-{}", uuid::Uuid::new_v4()));
    let _cleanup = TempDirCleanup(dir.clone());
    let (_fabric, router) = setup_store(&dir, true);

    let (st, owner) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c18-store/auth/owner-sso",
        Some("tok_c18"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let owner_tok = owner["token"].as_str().unwrap().to_string();

    let (st, buyer1) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/auth/register",
        None, None, None,
        Some(json!({ "email": "bob@example.com", "display_name": "Bob", "password": "C18-Buyer#Password2" })),
    ).await;
    assert_eq!(st, StatusCode::CREATED);
    let tok1 = buyer1["token"].as_str().unwrap().to_string();

    let (st, buyer2) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/auth/register",
        None, None, None,
        Some(json!({ "email": "carol@example.com", "display_name": "Carol", "password": "C18-Buyer#Password3" })),
    ).await;
    assert_eq!(st, StatusCode::CREATED);
    let tok2 = buyer2["token"].as_str().unwrap().to_string();

    // Scenario H: Storefront visibility + multi-market price books + Configuration Engine
    let (st, eu_prod) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/products",
        None, Some(&owner_tok), None,
        Some(json!({
            "sku": "MOD-CHASSIS",
            "title": "Modular Chassis",
            "slug": "modular-chassis",
            "category": "Hardware",
            "price_cents": 15000,
            "initial_stock": 10,
            "storefront_visibility": { "sf-us": ["US"], "sf-eu": ["DE"] },
            "price_books": [
                { "price_book_id": "pb_us", "storefront_id": "sf-us", "market": "US", "currency": "USD", "unit_price_cents": 14900, "priority": 10 },
                { "price_book_id": "pb_eu", "storefront_id": "sf-eu", "market": "DE", "currency": "EUR", "unit_price_cents": 17900, "priority": 10 }
            ],
            "config_schema": {
                "schema_id": "sch_mod_1",
                "options": [
                    { "option_id": "opt_psu", "attribute_code": "psu", "label": "Power Supply", "required": true, "allowed_values": ["110V", "220V"], "price_deltas_cents": { "110V": 0, "220V": 1500 } }
                ]
            }
        })),
    ).await;
    assert_eq!(st, StatusCode::CREATED);
    let eu_pid = eu_prod["product_id"].as_str().unwrap().to_string();

    // sf-eu / DE resolves EUR 17900 + 1500 surcharge = 19400 EUR; sf-jp is ineligible
    let (st, ofr_eu) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/offers/resolve",
        None, None, None,
        Some(json!({ "product_id": eu_pid, "storefront_id": "sf-eu", "market": "DE", "currency": "EUR", "quantity": 1, "selections": { "psu": "220V" } })),
    ).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ofr_eu["eligible"], true);
    assert_eq!(ofr_eu["unit_price_cents"], 19400);
    assert_eq!(ofr_eu["currency"], "EUR");

    let (st, ofr_jp) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/offers/resolve",
        None, None, None,
        Some(json!({ "product_id": eu_pid, "storefront_id": "sf-jp", "market": "JP", "quantity": 1, "selections": { "psu": "110V" } })),
    ).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ofr_jp["eligible"], false);

    // Invalid/missing required config selection marks offer ineligible
    let (st, ofr_bad_cfg) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/offers/resolve",
        None, None, None,
        Some(json!({ "product_id": eu_pid, "storefront_id": "sf-eu", "market": "DE", "quantity": 1, "selections": { "psu": "999V" } })),
    ).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ofr_bad_cfg["eligible"], false);

    // Scenario F: Relationships — only verified + storefront-eligible targets appear with provenance
    let (st, acc_ok) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/products",
        None, Some(&owner_tok), None,
        Some(json!({ "sku": "ACC-OK", "title": "Verified Cable", "price_cents": 2000, "initial_stock": 5, "storefront_visibility": { "sf-eu": ["DE"] } })),
    ).await;
    assert_eq!(st, StatusCode::CREATED);
    let (st, acc_unpub) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/products",
        None, Some(&owner_tok), None,
        Some(json!({ "sku": "ACC-DRAFT", "title": "Draft Adapter", "price_cents": 1500, "status": "draft", "initial_stock": 5 })),
    ).await;
    assert_eq!(st, StatusCode::CREATED);
    let (st, acc_pend) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/products",
        None, Some(&owner_tok), None,
        Some(json!({ "sku": "ACC-PEND", "title": "Pending Filter", "price_cents": 1500, "initial_stock": 5 })),
    ).await;
    assert_eq!(st, StatusCode::CREATED);

    let (st_r1, _) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/relationships",
        None, Some(&owner_tok), None,
        Some(json!({ "source_product_id": eu_pid, "target_product_id": acc_ok["product_id"], "kind": "compatible_accessory", "verification_status": "verified", "storefront_scope": ["sf-eu"], "market_scope": ["DE"], "evidence": "bench_tested" })),
    ).await;
    assert_eq!(st_r1, StatusCode::CREATED);
    let (st_r2, _) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/relationships",
        None, Some(&owner_tok), None,
        Some(json!({ "source_product_id": eu_pid, "target_product_id": acc_unpub["product_id"], "kind": "cross_sell", "verification_status": "verified", "evidence": "draft_target" })),
    ).await;
    assert_eq!(st_r2, StatusCode::CREATED);
    let (st_r3, _) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/relationships",
        None, Some(&owner_tok), None,
        Some(json!({ "source_product_id": eu_pid, "target_product_id": acc_pend["product_id"], "kind": "up_sell", "verification_status": "unverified", "evidence": "unverified" })),
    ).await;
    assert_eq!(st_r3, StatusCode::CREATED);

    let (st, recs) = send_json(
        &router, Method::GET, &format!("/v1/cms/sites/c18-store/products/{eu_pid}/recommendations?storefront_id=sf-eu&market=DE"),
        None, None, None, None,
    ).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(recs["items"].as_array().unwrap().len(), 1);
    assert_eq!(recs["items"][0]["product_id"], acc_ok["product_id"]);
    assert_eq!(recs["items"][0]["compatibility_evaluated"], true);
    assert_eq!(recs["rejected_count"], 2);

    // Scenario D: Promo expiration blocks stale cart checkout with 409 Conflict
    let (st, _) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/promotions",
        None, Some(&owner_tok), None,
        Some(json!({ "code": "FLASH18", "kind": "percent_bps", "value": 1000, "expires_at": (Utc::now() + Duration::seconds(1)).to_rfc3339() })),
    ).await;
    assert_eq!(st, StatusCode::CREATED);
    let (st, _) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/cart/items",
        None, Some(&tok1), None,
        Some(json!({ "product_id": eu_pid, "storefront_id": "sf-eu", "market": "DE", "currency": "EUR", "quantity": 1, "promo_code": "FLASH18", "selections": { "psu": "220V" } })),
    ).await;
    assert_eq!(st, StatusCode::OK);
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let (st, _) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c18-store/ops/cart/checkout",
        None,
        Some(&tok1),
        None,
        Some(json!({ "storefront_id": "sf-eu", "market": "DE", "currency": "EUR" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Scenario E: Concurrent race for the last 1 unit — only 1 succeeds
    let (st, scar) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/products",
        None, Some(&owner_tok), None,
        Some(json!({ "sku": "LAST-ONE", "title": "Limited Relic", "price_cents": 5000, "initial_stock": 1 })),
    ).await;
    assert_eq!(st, StatusCode::CREATED);
    let scar_id = scar["product_id"].as_str().unwrap().to_string();
    let _ = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c18-store/ops/cart/items",
        None,
        Some(&tok2),
        None,
        Some(json!({ "product_id": scar_id, "quantity": 1 })),
    )
    .await;
    // Set up guest cart racing against tok2
    let (st_g, _) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c18-store/ops/cart/items",
        None,
        None,
        Some("guest_c18_race_token"),
        Some(json!({ "product_id": scar_id, "quantity": 1 })),
    )
    .await;
    assert_eq!(st_g, StatusCode::OK);
    let r_a = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c18-store/ops/cart/checkout",
        None,
        Some(&tok2),
        None,
        Some(json!({ "tax_bps": 0 })),
    );
    let r_b = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c18-store/ops/cart/checkout",
        None,
        None,
        Some("guest_c18_race_token"),
        Some(json!({ "tax_bps": 0 })),
    );
    let ((sa, _), (sb, _)) = tokio::join!(r_a, r_b);
    let wins = [sa, sb]
        .into_iter()
        .filter(|s| *s == StatusCode::CREATED)
        .count();
    let conflicts = [sa, sb]
        .into_iter()
        .filter(|s| *s == StatusCode::CONFLICT)
        .count();
    assert_eq!(wins, 1);
    assert_eq!(conflicts, 1);

    // Scenario I + L (import quarantine): Merchandising owns content, interrupted ERP import resumes with zero dupes
    let (st, merch_prod) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/products",
        None, Some(&owner_tok), None,
        Some(json!({ "sku": "MERCH-1", "title": "Curated Merch Title", "price_cents": 9900, "initial_stock": 3 })),
    ).await;
    assert_eq!(st, StatusCode::CREATED);
    let mpid = merch_prod["product_id"].as_str().unwrap().to_string();
    let (st, _) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c18-store/ops/products/draft",
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "product_id": mpid, "expected_version": 1, "field_owner": "merchandising" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, batch) = send_json(
        &router, Method::POST, "/v1/cms/sites/c18-store/ops/imports/stage",
        None, Some(&owner_tok), None,
        Some(json!({
            "source_system": "erp_sap",
            "transform_version": "v2",
            "items": [
                { "external_id": "ext_1", "sku": "MERCH-1", "title": "RAW ERP OVERWRITE", "description_html": "<p>Clean</p>", "price_cents": 8500, "initial_stock": 3 },
                { "external_id": "ext_bad", "sku": "ERP-XSS", "title": "XSS Row", "description_html": "<img src=x onerror=alert(1)>", "price_cents": 1000, "initial_stock": 1 },
                { "external_id": "ext_2", "sku": "ERP-NEW-2", "title": "Imported Module Two", "description_html": "<p>Safe</p>", "price_cents": 4500, "initial_stock": 7 }
            ]
        })),
    ).await;
    assert_eq!(st, StatusCode::CREATED);
    let bid = batch["batch_id"].as_str().unwrap().to_string();

    // Partial fail after index 1 (item 0 succeeds, item 1 stops)
    let (st, p1) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c18-store/ops/imports/{bid}/commit"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "fail_after_index": 1, "respect_existing_field_owners": true })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(p1["status"], "partial_failed");
    assert_eq!(p1["committed_external_ids"].as_array().unwrap().len(), 1);

    // Resume without fail_after_index: skips ext_1 (zero dupes!), quarantines ext_bad, creates ext_2
    let (st, p2) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c18-store/ops/imports/{bid}/commit"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "respect_existing_field_owners": true })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(p2["committed_external_ids"].as_array().unwrap().len(), 2);

    let (st, m_after) = send_json(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/c18-store/ops/products/{mpid}"),
        None,
        Some(&owner_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(m_after["title"], "Curated Merch Title");
    assert_eq!(m_after["price_cents"], 8500);

    let (st, qual) = send_json(
        &router,
        Method::GET,
        "/v1/cms/sites/c18-store/ops/products/quality",
        None,
        Some(&owner_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(qual["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["category"] == "unsafe_import_content"));

    // Scenario K: Rebuild & reconcile projections deterministically across restart (zero order/inventory side effects)
    drop(router);
    drop(_fabric);
    let (_f2, r2) = setup_store(&dir, false);
    let (st, reb1) = send_json(
        &r2,
        Method::POST,
        "/v1/cms/sites/c18-store/ops/projections/rebuild",
        None,
        Some(&owner_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, reb2) = send_json(
        &r2,
        Method::POST,
        "/v1/cms/sites/c18-store/ops/projections/rebuild",
        None,
        Some(&owner_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        reb1["search_index"].as_array().unwrap().len(),
        reb2["search_index"].as_array().unwrap().len()
    );
    let (st, rec) = send_json(
        &r2,
        Method::POST,
        "/v1/cms/sites/c18-store/ops/projections/reconcile",
        None,
        Some(&owner_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(rec["repaired_count"], 0);
}
