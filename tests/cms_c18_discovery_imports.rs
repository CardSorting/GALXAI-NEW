// [LAYER: UI]
use axum::http::Method;
use axum::http::StatusCode;
use chrono::{Duration, Utc};
use serde_json::json;

#[path = "common/c18_harness.rs"]
mod c18_harness;
use c18_harness::{send_json, setup_store, TempDirCleanup};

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
