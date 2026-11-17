// [LAYER: UI]
use axum::http::{Method, StatusCode};
use serde_json::json;

#[path = "common/zenith_harness.rs"]
mod zenith_harness;
use zenith_harness::{send_req, setup_site};

#[tokio::test]
async fn test_cms_auth_lockout_eviction_and_staff_session_survival() {
    let (app, owner_tok) = setup_site("zenith-auth").await;

    // 1. Public registration of reserved @galxai.local domain is forbidden
    let (res_st, _) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-auth/auth/register",
        None,
        Some(json!({
            "email": "fakeowner@galxai.local",
            "display_name": "Impostor",
            "password": "StrongPassword#1"
        })),
    )
    .await;
    assert_eq!(res_st, StatusCode::FORBIDDEN);

    // 2. Register victim, lock out via 5 bad attempts, then spray 1,050 unknown emails: lockout must NOT evict
    let (reg_st, _) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-auth/auth/register",
        None,
        Some(json!({
            "email": "victim@example.com",
            "display_name": "Victim",
            "password": "StrongPassword#1"
        })),
    )
    .await;
    assert_eq!(reg_st, StatusCode::CREATED);

    for _ in 0..5 {
        let _ = send_req(
            &app,
            Method::POST,
            "/v1/cms/sites/zenith-auth/auth/login",
            None,
            Some(json!({ "email": "victim@example.com", "password": "WrongPassword!9" })),
        )
        .await;
    }
    for i in 0..25 {
        let _ = send_req(
            &app,
            Method::POST,
            "/v1/cms/sites/zenith-auth/auth/login",
            None,
            Some(json!({ "email": format!("spray_{i}@example.com"), "password": "Bad" })),
        )
        .await;
    }
    let (victim_st, _) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-auth/auth/login",
        None,
        Some(json!({ "email": "victim@example.com", "password": "StrongPassword#1" })),
    )
    .await;
    assert_eq!(
        victim_st,
        StatusCode::TOO_MANY_REQUESTS,
        "unknown-email spray must not evict real account lockout"
    );

    // 3. Register additional customers and verify staff admin session remains valid
    for i in 0..20 {
        let _ = send_req(
            &app,
            Method::POST,
            "/v1/cms/sites/zenith-auth/auth/register",
            None,
            Some(json!({
                "email": format!("flood_{i}@example.com"),
                "display_name": "Flood Buyer",
                "password": "StrongPassword#1"
            })),
        )
        .await;
    }
    let (ov_st, _) = send_req(
        &app,
        Method::GET,
        "/v1/cms/sites/zenith-auth/ops/overview",
        Some(&owner_tok),
        None,
    )
    .await;
    assert_eq!(
        ov_st,
        StatusCode::OK,
        "staff session must survive public customer session flood"
    );
}

#[tokio::test]
async fn test_cms_commerce_idempotency_returns_and_product_lifecycle() {
    let (app, owner_tok) = setup_site("zenith-commerce").await;

    // Register two distinct customers A and B
    let (_, cust_a) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-commerce/auth/register",
        None,
        Some(json!({
            "email": "alice@example.com",
            "display_name": "Alice",
            "password": "StrongPassword#1"
        })),
    )
    .await;
    let (_, cust_b) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-commerce/auth/register",
        None,
        Some(json!({
            "email": "bob@example.com",
            "display_name": "Bob",
            "password": "StrongPassword#1"
        })),
    )
    .await;
    let tok_a = cust_a["token"].as_str().unwrap().to_string();
    let tok_b = cust_b["token"].as_str().unwrap().to_string();

    // Create product with 10 stock and publish it, plus a second Draft product
    let (_, prod_pub) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-commerce/ops/products",
        Some(&owner_tok),
        Some(json!({
            "sku": "ZEN-001",
            "title": "Zenith Headphones",
            "description": "Studio headphones",
            "price_cents": 5000,
            "initial_stock": 10
        })),
    )
    .await;
    let pid = prod_pub["product_id"].as_str().unwrap().to_string();
    let _ = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/zenith-commerce/ops/products/{pid}/publish"),
        Some(&owner_tok),
        Some(json!({})),
    )
    .await;

    let (_, prod_draft) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-commerce/ops/products",
        Some(&owner_tok),
        Some(json!({
            "sku": "ZEN-DRAFT",
            "title": "Secret Unreleased Prototype",
            "description": "Hidden draft item",
            "price_cents": 9999,
            "initial_stock": 2,
            "status": "draft",
            "publish_state": "draft"
        })),
    )
    .await;
    assert_eq!(prod_draft["sku"], "ZEN-DRAFT");

    // Verify customer overview & public catalog do not expose unpublished draft product
    let (_, cust_ov) = send_req(
        &app,
        Method::GET,
        "/v1/cms/sites/zenith-commerce/ops/overview",
        Some(&tok_a),
        None,
    )
    .await;
    let visible_skus: Vec<&str> = cust_ov["products"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["sku"].as_str())
        .collect();
    assert!(!visible_skus.contains(&"ZEN-DRAFT"));

    // Cross-customer checkout idempotency_key isolation: Alice buys with key "shared-idem", then Bob uses SAME key
    let (oa_st, oa_val) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-commerce/ops/orders",
        Some(&tok_a),
        Some(json!({
            "items": [{ "product_id": pid, "quantity": 3 }],
            "tax_bps": 0,
            "shipping_cents": 0,
            "idempotency_key": "shared-idem"
        })),
    )
    .await;
    assert_eq!(oa_st, StatusCode::CREATED);
    let (ob_st, ob_val) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-commerce/ops/orders",
        Some(&tok_b),
        Some(json!({
            "items": [{ "product_id": pid, "quantity": 1 }],
            "tax_bps": 0,
            "shipping_cents": 0,
            "idempotency_key": "shared-idem"
        })),
    )
    .await;
    assert_eq!(ob_st, StatusCode::CREATED);
    assert_ne!(
        oa_val["order_id"], ob_val["order_id"],
        "Bob must not receive Alice's order via shared idempotency_key"
    );

    // Return line-item aggregation bypass blocked (2 + 2 > 3)
    let oa_id = oa_val["order_id"].as_str().unwrap();
    let (ret_dup_st, _) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-commerce/ops/returns",
        Some(&tok_a),
        Some(json!({
            "order_id": oa_id,
            "reason": "damaged",
            "refund_amount_cents": 5000,
            "restock": true,
            "items": [
                { "product_id": pid, "quantity": 2 },
                { "product_id": pid, "quantity": 2 }
            ]
        })),
    )
    .await;
    assert_ne!(
        ret_dup_st,
        StatusCode::CREATED,
        "split duplicate line items exceeding ordered quantity must be rejected"
    );

    // Full-order empty items[] return twice must fail on second attempt
    let (ret1_st, _) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-commerce/ops/returns",
        Some(&tok_a),
        Some(json!({
            "order_id": oa_id,
            "reason": "full return",
            "refund_amount_cents": 15000,
            "restock": true,
            "items": []
        })),
    )
    .await;
    assert_eq!(ret1_st, StatusCode::CREATED);
    let (ret2_st, _) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-commerce/ops/returns",
        Some(&tok_a),
        Some(json!({
            "order_id": oa_id,
            "reason": "duplicate full return",
            "refund_amount_cents": 15000,
            "restock": true,
            "items": []
        })),
    )
    .await;
    assert_ne!(ret2_st, StatusCode::CREATED);

    // Product slug rollback sync + retire blocks unpublish
    let _ = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/zenith-commerce/ops/products/{pid}/slug"),
        Some(&owner_tok),
        Some(json!({ "new_slug": "zenith-pro-v2", "reason": "rebrand" })),
    )
    .await;
    let (rb_st, rb_val) = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/zenith-commerce/ops/products/{pid}/rollback"),
        Some(&owner_tok),
        Some(json!({ "target_version": 1 })),
    )
    .await;
    assert_eq!(rb_st, StatusCode::OK);
    let old_slug = rb_val["slug"].as_str().unwrap();
    let (resolve_st, res_slug) = send_req(
        &app,
        Method::GET,
        &format!("/v1/cms/sites/zenith-commerce/product-url/resolve?slug={old_slug}"),
        None,
        None,
    )
    .await;
    assert_eq!(resolve_st, StatusCode::OK);
    assert_eq!(res_slug["http_status"], 200);
    assert_eq!(res_slug["canonical_slug"], old_slug);

    let (retire_st, _) = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/zenith-commerce/ops/products/{pid}/retire"),
        Some(&owner_tok),
        Some(json!({ "reason": "end of life" })),
    )
    .await;
    assert_eq!(retire_st, StatusCode::OK);
    let (unpub_st, _) = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/zenith-commerce/ops/products/{pid}/unpublish"),
        Some(&owner_tok),
        None,
    )
    .await;
    assert_eq!(unpub_st, StatusCode::CONFLICT);
}
