// [LAYER: UI]
//! Security, concurrency, cache throughput, and accounting invariant suites for CMS Auth & Ops.

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use galxai::{build_default_fabric, build_router};

async fn send_req(
    app: &axum::Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {tok}"));
    }
    let req_body = if let Some(json_val) = body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        Body::from(serde_json::to_vec(&json_val).unwrap())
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

async fn setup_test_site(slug: &str) -> (axum::Router, String, String) {
    let fabric = build_default_fabric("hardening-secret");
    fabric.ledger.register_tenant_token("tenant_A", "tok_A");
    let app = build_router(fabric);
    let (_, created) = send_req(
        &app,
        Method::POST,
        "/v1/cms/apps",
        Some("tok_A"),
        Some(json!({
            "name": "Hardened Site",
            "description": "Hardening",
            "model": "claude-sonnet-4-5",
            "files": [],
            "pages": [{ "slug": "home", "title": "Home", "badge": "v1", "summary": "Home", "body": ["Hi"] }]
        })),
    )
    .await;
    let app_id = created["app_id"].as_str().unwrap().to_string();
    let _ = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/apps/{app_id}/publish"),
        Some("tok_A"),
        Some(json!({ "publish_target": "heav3ns-press", "slug": slug, "visibility": "public" })),
    )
    .await;
    let (_, owner) = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/auth/owner-sso"),
        Some("tok_A"),
        None,
    )
    .await;
    let (_, cust) = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/auth/register"),
        None,
        Some(json!({
            "email": "stress@example.com",
            "display_name": "Stress Buyer",
            "password": "StrongPassword#1"
        })),
    )
    .await;
    (
        app,
        owner["token"].as_str().unwrap().to_string(),
        cust["token"].as_str().unwrap().to_string(),
    )
}

#[tokio::test]
async fn test_cms_ops_duplicate_sku_oversell_concurrent_race_and_cancel_auto_refund() {
    let (app, owner_tok, cust_tok) = setup_test_site("hardened-commerce").await;

    let (_, prod) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/hardened-commerce/ops/products",
        Some(&owner_tok),
        Some(json!({ "sku": "LIMITED-1", "title": "Limited Item", "price_cents": 5000, "initial_stock": 1 })),
    )
    .await;
    let pid = prod["product_id"].as_str().unwrap().to_string();

    // 1. Single order splitting quantity=2 across two duplicate line items MUST fail with 409 Conflict
    let (dup_status, _) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/hardened-commerce/ops/orders",
        Some(&cust_tok),
        Some(json!({
            "items": [
                { "product_id": pid, "quantity": 1 },
                { "product_id": pid, "quantity": 1 }
            ],
            "tax_bps": 0
        })),
    )
    .await;
    assert_eq!(dup_status, StatusCode::CONFLICT);

    // 2. Concurrent race for last available unit: strictly 1 succeeds, 5 fail with 409 Conflict
    let payload = json!({ "items": [{ "product_id": pid, "quantity": 1 }], "tax_bps": 0 });
    let results = tokio::join!(
        send_req(
            &app,
            Method::POST,
            "/v1/cms/sites/hardened-commerce/ops/orders",
            Some(&cust_tok),
            Some(payload.clone())
        ),
        send_req(
            &app,
            Method::POST,
            "/v1/cms/sites/hardened-commerce/ops/orders",
            Some(&cust_tok),
            Some(payload.clone())
        ),
        send_req(
            &app,
            Method::POST,
            "/v1/cms/sites/hardened-commerce/ops/orders",
            Some(&cust_tok),
            Some(payload.clone())
        ),
        send_req(
            &app,
            Method::POST,
            "/v1/cms/sites/hardened-commerce/ops/orders",
            Some(&cust_tok),
            Some(payload.clone())
        ),
        send_req(
            &app,
            Method::POST,
            "/v1/cms/sites/hardened-commerce/ops/orders",
            Some(&cust_tok),
            Some(payload.clone())
        ),
        send_req(
            &app,
            Method::POST,
            "/v1/cms/sites/hardened-commerce/ops/orders",
            Some(&cust_tok),
            Some(payload)
        ),
    );
    let all = [
        results.0, results.1, results.2, results.3, results.4, results.5,
    ];
    let created_orders: Vec<&Value> = all
        .iter()
        .filter(|(st, _)| *st == StatusCode::CREATED)
        .map(|(_, v)| v)
        .collect();
    let conflicted = all
        .iter()
        .filter(|(st, _)| *st == StatusCode::CONFLICT)
        .count();
    assert_eq!(
        created_orders.len(),
        1,
        "strictly 1 concurrent order may claim the last stock unit"
    );
    assert_eq!(conflicted, 5);

    let winner_id = created_orders[0]["order_id"].as_str().unwrap();

    // 3. Cancelling that Confirmed order must release stock (reserved=0) AND auto-refund payment
    let (cancel_st, cancelled) = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/hardened-commerce/ops/orders/{winner_id}/status"),
        Some(&owner_tok),
        Some(json!({ "status": "cancelled" })),
    )
    .await;
    assert_eq!(cancel_st, StatusCode::OK);
    assert_eq!(cancelled["status"], "cancelled");
    assert_eq!(cancelled["payment_status"], "refunded");

    // 4. Attempting to return a cancelled order is blocked (409 Conflict)
    let (ret_block, _) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/hardened-commerce/ops/returns",
        Some(&cust_tok),
        Some(json!({ "order_id": winner_id, "reason": "Double dip", "refund_amount_cents": 5000, "restock": true })),
    )
    .await;
    assert_eq!(ret_block, StatusCode::CONFLICT);
}

#[tokio::test]
async fn test_cms_ops_login_bruteforce_lockout_and_warm_cache_throughput() {
    let (app, owner_tok, cust_tok) = setup_test_site("hardened-auth").await;

    // 5 failed login attempts trigger 429 cooldown even if the 6th uses the right password
    for _ in 0..5 {
        let (st, _) = send_req(
            &app,
            Method::POST,
            "/v1/cms/sites/hardened-auth/auth/login",
            None,
            Some(json!({ "email": "stress@example.com", "password": "WrongPassword!" })),
        )
        .await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
    }

    let (locked_st, _) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/hardened-auth/auth/login",
        None,
        Some(json!({ "email": "stress@example.com", "password": "StrongPassword#1" })),
    )
    .await;
    assert_eq!(locked_st, StatusCode::TOO_MANY_REQUESTS);

    // Existing customer session still works until logged out; logout revokes it cleanly
    let (me_ok, _) = send_req(
        &app,
        Method::GET,
        "/v1/cms/sites/hardened-auth/auth/me",
        Some(&cust_tok),
        None,
    )
    .await;
    assert_eq!(me_ok, StatusCode::OK);

    let _ = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/hardened-auth/auth/logout",
        Some(&cust_tok),
        None,
    )
    .await;
    let (me_revoked, _) = send_req(
        &app,
        Method::GET,
        "/v1/cms/sites/hardened-auth/auth/me",
        Some(&cust_tok),
        None,
    )
    .await;
    assert_eq!(me_revoked, StatusCode::UNAUTHORIZED);

    // Measure 50 warm-cache owner overview snapshots
    let start = std::time::Instant::now();
    for _ in 0..50 {
        let (st, _) = send_req(
            &app,
            Method::GET,
            "/v1/cms/sites/hardened-auth/ops/overview",
            Some(&owner_tok),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }
    let elapsed = start.elapsed();
    assert!(
        elapsed.as_secs_f64() < 2.0,
        "50 warm cached ops/overview reads took unexpectedly long: {elapsed:?}"
    );
}

#[tokio::test]
async fn test_cms_ops_deep_hardening_invariants() {
    let fabric = build_default_fabric("master-secret-deep-ops");
    fabric.ledger.register_tenant_token("tenant_A", "tok_A");
    let app = build_router(fabric.clone());

    let (_, created) = send_req(
        &app,
        Method::POST,
        "/v1/cms/apps",
        Some("tok_A"),
        Some(json!({
            "name": "Deep Ops Site",
            "description": "Hardening invariant suite",
            "model": "claude-sonnet-4-5",
            "files": [],
            "pages": [{ "slug": "home", "title": "Home", "badge": "Store", "summary": "Home", "body": ["Hi"] }]
        })),
    )
    .await;
    let app_id = created["app_id"].as_str().unwrap().to_string();
    let (pub_st, _) = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/apps/{app_id}/publish"),
        Some("tok_A"),
        Some(json!({ "publish_target": "heav3ns-press", "slug": "deep-ops", "visibility": "public" })),
    )
    .await;
    assert_eq!(pub_st, StatusCode::OK);

    let (_, owner_sso) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/deep-ops/auth/owner-sso",
        Some("tok_A"),
        None,
    )
    .await;
    let owner_tok = owner_sso["token"].as_str().unwrap().to_string();
    let owner_uid = owner_sso["user"]["user_id"].as_str().unwrap().to_string();

    // 1. Public self-signup cannot claim customer_vip without admin authorization
    let (vip_deny, _) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/deep-ops/auth/register",
        None,
        Some(json!({
            "email": "attacker@example.com",
            "display_name": "Attacker",
            "password": "Password#123",
            "role": "customer_vip"
        })),
    )
    .await;
    assert_eq!(vip_deny, StatusCode::FORBIDDEN);

    // 2. Full refund of unfulfilled order releases reserved inventory cleanly
    let (prod_st, prod) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/deep-ops/ops/products",
        Some(&owner_tok),
        Some(json!({
            "sku": "DEEP-2",
            "title": "Bounded Item",
            "price_cents": 2500,
            "initial_stock": 2
        })),
    )
    .await;
    assert_eq!(prod_st, StatusCode::CREATED);
    let prod_id = prod["product_id"].as_str().unwrap().to_string();

    let (reg1_st, reg1) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/deep-ops/auth/register",
        None,
        Some(json!({
            "email": "buyer@example.com",
            "display_name": "Buyer One",
            "password": "OldPassword#1"
        })),
    )
    .await;
    assert_eq!(reg1_st, StatusCode::CREATED);
    let sess1 = reg1["token"].as_str().unwrap().to_string();
    let buyer_uid = reg1["user"]["user_id"].as_str().unwrap().to_string();

    let (ord_st, ord) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/deep-ops/ops/orders",
        Some(&sess1),
        Some(json!({ "items": [{ "product_id": prod_id, "quantity": 2 }] })),
    )
    .await;
    assert_eq!(ord_st, StatusCode::CREATED);
    let ord_id = ord["order_id"].as_str().unwrap().to_string();
    let total_cents = ord["total_cents"].as_i64().unwrap();

    let (ref_st, refunded) = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/deep-ops/ops/orders/{ord_id}/refund"),
        Some(&owner_tok),
        Some(json!({ "amount_cents": total_cents, "reason": "Cancelled before shipment" })),
    )
    .await;
    assert_eq!(ref_st, StatusCode::CREATED);
    assert_eq!(refunded["amount_cents"], total_cents);

    // Stock must now be fully released (available == 2 again) so a new order for 2 succeeds
    let (reorder_st, reorder) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/deep-ops/ops/orders",
        Some(&sess1),
        Some(json!({ "items": [{ "product_id": prod_id, "quantity": 2 }] })),
    )
    .await;
    assert_eq!(
        reorder_st,
        StatusCode::CREATED,
        "full refund of unfulfilled order must release reserved stock"
    );
    let reorder_id = reorder["order_id"].as_str().unwrap().to_string();

    // 3. Contradictory return reject+refund is 400; task double-resolve is 409
    let (ret_st, ret) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/deep-ops/ops/returns",
        Some(&sess1),
        Some(json!({ "order_id": reorder_id, "reason": "Broken seal", "refund_amount_cents": 1000, "restock": false })),
    )
    .await;
    assert_eq!(ret_st, StatusCode::CREATED);
    let ret_id = ret["return_id"].as_str().unwrap().to_string();
    let (bad_proc, _) = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/deep-ops/ops/returns/{ret_id}/process"),
        Some(&owner_tok),
        Some(json!({ "status": "rejected", "approve_refund": true })),
    )
    .await;
    assert_eq!(bad_proc, StatusCode::BAD_REQUEST);

    let (_, task) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/deep-ops/ops/tasks",
        Some(&owner_tok),
        Some(json!({ "kind": "approval", "title": "Approve Exception", "target_type": "order", "target_id": reorder_id })),
    )
    .await;
    let task_id = task["task_id"].as_str().unwrap().to_string();
    let (tsk1, _) = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/deep-ops/ops/tasks/{task_id}/resolve"),
        Some(&owner_tok),
        Some(json!({ "status": "approved" })),
    )
    .await;
    assert_eq!(tsk1, StatusCode::OK);
    let (tsk2, _) = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/deep-ops/ops/tasks/{task_id}/resolve"),
        Some(&owner_tok),
        Some(json!({ "status": "rejected" })),
    )
    .await;
    assert_eq!(tsk2, StatusCode::CONFLICT);

    // 4. Password rotation keeps active caller session alive and revokes sibling sessions
    let (login2_st, login2) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/deep-ops/auth/login",
        None,
        Some(json!({ "email": "buyer@example.com", "password": "OldPassword#1" })),
    )
    .await;
    assert_eq!(login2_st, StatusCode::OK);
    let sess2 = login2["token"].as_str().unwrap().to_string();

    let (pwd_st, _) = send_req(
        &app,
        Method::POST,
        "/v1/cms/sites/deep-ops/auth/password",
        Some(&sess2),
        Some(json!({ "current_password": "OldPassword#1", "new_password": "NewPassword#2" })),
    )
    .await;
    assert_eq!(pwd_st, StatusCode::NO_CONTENT);

    let (s1_after, _) = send_req(
        &app,
        Method::GET,
        "/v1/cms/sites/deep-ops/auth/me",
        Some(&sess1),
        None,
    )
    .await;
    assert_eq!(s1_after, StatusCode::UNAUTHORIZED);
    let (s2_after, _) = send_req(
        &app,
        Method::GET,
        "/v1/cms/sites/deep-ops/auth/me",
        Some(&sess2),
        None,
    )
    .await;
    assert_eq!(s2_after, StatusCode::OK);

    // 5. Targeted session revocation blocks customer revoking SiteOwner and lets owner revoke buyer
    let (deny_rev, _) = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/deep-ops/ops/users/{owner_uid}/revoke-sessions"),
        Some(&sess2),
        None,
    )
    .await;
    assert_eq!(deny_rev, StatusCode::FORBIDDEN);

    let (ok_rev, rev_body) = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/deep-ops/ops/users/{buyer_uid}/revoke-sessions"),
        Some(&owner_tok),
        None,
    )
    .await;
    assert_eq!(ok_rev, StatusCode::OK);
    assert_eq!(rev_body["revoked_count"], 1);

    let (s2_revoked, _) = send_req(
        &app,
        Method::GET,
        "/v1/cms/sites/deep-ops/auth/me",
        Some(&sess2),
        None,
    )
    .await;
    assert_eq!(s2_revoked, StatusCode::UNAUTHORIZED);

    // 6. App deletion purges persisted R2 ops state cleanly
    assert!(fabric
        .r2
        .get_bytes(&format!("cms/ops/{app_id}/state.json"))
        .is_ok());
    let (del_st, _) = send_req(
        &app,
        Method::DELETE,
        &format!("/v1/cms/apps/{app_id}"),
        Some("tok_A"),
        None,
    )
    .await;
    assert_eq!(del_st, StatusCode::NO_CONTENT);
    assert!(
        fabric
            .r2
            .get_bytes(&format!("cms/ops/{app_id}/state.json"))
            .is_err(),
        "deleting a CMS app must purge persisted ops/auth/PII state"
    );
}
