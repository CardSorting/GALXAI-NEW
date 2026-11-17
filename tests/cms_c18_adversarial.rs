// [LAYER: UI]
use axum::http::Method;
use axum::http::StatusCode;
use serde_json::json;

#[path = "common/c18_harness.rs"]
mod c18_harness;
use c18_harness::{send_json, send_json_raw, setup_store, TempDirCleanup};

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
