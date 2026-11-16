// [LAYER: UI]
//! End-to-end acceptance tests for CMS Customer Auth, Staff Admin RBAC separation,
//! and the interconnected Commission 16 Enterprise Operations platform.

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use galxai::{build_default_fabric, build_router};

async fn send_json(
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

#[tokio::test]
async fn test_cms_rbac_auth_separation_and_majo_enterprise_workflow() {
    let fabric = build_default_fabric("master-secret-ops-test");
    fabric.ledger.register_tenant_token("tenant_A", "tok_A");
    let app = build_router(fabric);

    // 1. Create and publish a customer CMS site
    let (create_status, created) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps",
        Some("tok_A"),
        Some(json!({
            "name": "Zenith Commerce Studio",
            "description": "Multi-tenant enterprise storefront",
            "model": "claude-sonnet-4-5",
            "files": [{
                "path": "src/micro/pages.ts",
                "content": "export const MICRO_THEME = { siteTitle: \"Zenith Commerce Studio\", accentClass: \"indigo\" }; export const CMS_PAGES = [];",
                "language": "typescript",
                "read_only": false,
                "layer": "micro-overlay"
            }],
            "pages": [{
                "slug": "home",
                "title": "Home",
                "badge": "Storefront",
                "summary": "Enterprise CMS site",
                "body": ["Welcome"]
            }]
        })),
    )
    .await;
    assert_eq!(create_status, StatusCode::CREATED);
    let app_id = created["app_id"].as_str().unwrap().to_string();

    let (pub_status, _pub) = send_json(
        &app,
        Method::POST,
        &format!("/v1/cms/apps/{app_id}/publish"),
        Some("tok_A"),
        Some(json!({
            "publish_target": "heav3ns-press",
            "slug": "zenith-ops-site",
            "visibility": "public"
        })),
    )
    .await;
    assert_eq!(pub_status, StatusCode::OK);

    // Portal HTML & SSR Footer discovery link
    let (portal_status, portal_html) = send_json(
        &app,
        Method::GET,
        "/v1/cms/sites/zenith-ops-site/portal",
        None,
        None,
    )
    .await;
    assert_eq!(portal_status, StatusCode::OK);
    assert!(portal_html
        .as_str()
        .unwrap()
        .contains("Portal & Admin RBAC"));

    // 2. Public registration MUST reject staff role escalation
    let (esc_status, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-ops-site/auth/register",
        None,
        Some(json!({
            "email": "hacker@example.com",
            "display_name": "Evil Attacker",
            "password": "StrongPassword#1",
            "role": "ops_admin"
        })),
    )
    .await;
    assert_eq!(esc_status, StatusCode::FORBIDDEN);

    // 3. Public Customer registration succeeds and produces strictly isolated Customer account
    let (cust_reg_status, cust_reg) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-ops-site/auth/register",
        None,
        Some(json!({
            "email": "alice.customer@example.com",
            "display_name": "Alice Customer",
            "password": "CustomerPass#99"
        })),
    )
    .await;
    assert_eq!(cust_reg_status, StatusCode::CREATED);
    let alice_tok = cust_reg["token"].as_str().unwrap().to_string();
    assert!(alice_tok.starts_with("cusr_"));
    assert_eq!(cust_reg["user"]["account_kind"], "customer");
    assert_eq!(cust_reg["user"]["role"], "customer_standard");
    assert_eq!(
        cust_reg["permissions"].as_array().unwrap().len(),
        0,
        "Customer accounts must have zero admin RBAC permissions"
    );

    // Customer CANNOT log in via required_portal=admin
    let (cust_admin_login_status, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-ops-site/auth/login",
        None,
        Some(json!({
            "email": "alice.customer@example.com",
            "password": "CustomerPass#99",
            "required_portal": "admin"
        })),
    )
    .await;
    assert_eq!(cust_admin_login_status, StatusCode::FORBIDDEN);

    // Customer CANNOT call staff-only mutations
    let (denied_prod, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-ops-site/ops/products",
        Some(&alice_tok),
        Some(json!({ "sku": "HACK-1", "title": "Hacked", "price_cents": 100 })),
    )
    .await;
    assert_eq!(denied_prod, StatusCode::FORBIDDEN);

    // 4. Site Owner authenticates via GALXAI tenant SSO and provisions scoped staff roles
    let (sso_status, sso) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-ops-site/auth/owner-sso",
        Some("tok_A"),
        None,
    )
    .await;
    assert_eq!(sso_status, StatusCode::OK);
    let owner_tok = sso["token"].as_str().unwrap().to_string();
    assert!(owner_tok.starts_with("cadm_"));
    assert_eq!(sso["user"]["account_kind"], "staff");
    assert_eq!(sso["user"]["role"], "site_owner");

    let (sup_status, sup_user) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-ops-site/ops/users",
        Some(&owner_tok),
        Some(json!({
            "email": "sam.support@zenith.io",
            "display_name": "Sam Support",
            "password": "SupportPass#123",
            "role": "support_agent",
            "team": "Customer Care"
        })),
    )
    .await;
    assert_eq!(sup_status, StatusCode::CREATED);
    assert_eq!(sup_user["account_kind"], "staff");
    assert_eq!(sup_user["role"], "support_agent");

    let (wh_status, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-ops-site/ops/users",
        Some(&owner_tok),
        Some(json!({
            "email": "wendy.warehouse@zenith.io",
            "display_name": "Wendy Warehouse",
            "password": "WarehousePass#123",
            "role": "warehouse_operator",
            "team": "Fulfillment"
        })),
    )
    .await;
    assert_eq!(wh_status, StatusCode::CREATED);

    let (_, sup_login) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-ops-site/auth/login",
        None,
        Some(json!({
            "email": "sam.support@zenith.io",
            "password": "SupportPass#123",
            "required_portal": "admin"
        })),
    )
    .await;
    let support_tok = sup_login["token"].as_str().unwrap().to_string();

    let (_, wh_login) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-ops-site/auth/login",
        None,
        Some(json!({
            "email": "wendy.warehouse@zenith.io",
            "password": "WarehousePass#123",
            "required_portal": "admin"
        })),
    )
    .await;
    let warehouse_tok = wh_login["token"].as_str().unwrap().to_string();

    // Verify RBAC duties boundaries across staff roles
    let (sup_inv_deny, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-ops-site/ops/inventory/adjust",
        Some(&support_tok),
        Some(json!({ "product_id": "prod_core_pro", "delta": 10, "reason": "Unauthorized" })),
    )
    .await;
    assert_eq!(sup_inv_deny, StatusCode::FORBIDDEN);

    let (sup_user_deny, _) = send_json(
        &app,
        Method::GET,
        "/v1/cms/sites/zenith-ops-site/ops/users",
        Some(&support_tok),
        None,
    )
    .await;
    assert_eq!(sup_user_deny, StatusCode::FORBIDDEN);

    // 5. Customer places an order -> stock is atomically reserved
    let (cat_status, catalog) = send_json(
        &app,
        Method::GET,
        "/v1/cms/sites/zenith-ops-site/ops/catalog",
        None,
        None,
    )
    .await;
    assert_eq!(cat_status, StatusCode::OK);
    let first_prod = catalog.as_array().unwrap()[0]["product_id"]
        .as_str()
        .unwrap()
        .to_string();

    let (ord_status, ord) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-ops-site/ops/orders",
        Some(&alice_tok),
        Some(json!({
            "items": [{ "product_id": first_prod, "quantity": 2 }]
        })),
    )
    .await;
    assert_eq!(ord_status, StatusCode::CREATED);
    let order_id = ord["order_id"].as_str().unwrap().to_string();
    assert_eq!(ord["status"], "confirmed");
    assert_eq!(ord["payment_status"], "captured");

    // 6. Warehouse operator fulfills order -> shipment created & inventory decremented
    let (shp_status, shp) = send_json(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/zenith-ops-site/ops/orders/{order_id}/fulfill"),
        Some(&warehouse_tok),
        Some(json!({ "carrier": "UPS", "tracking_number": "1Z999ZENITH" })),
    )
    .await;
    assert_eq!(shp_status, StatusCode::CREATED);
    assert_eq!(shp["carrier"], "UPS");

    // 7. Customer opens Support Ticket; Staff Support Agent posts BOTH internal & public replies
    let (tkt_status, tkt) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-ops-site/ops/tickets",
        Some(&alice_tok),
        Some(json!({
            "order_id": order_id,
            "subject": "Delivery inquiry",
            "body": "When does my package arrive?",
            "priority": "high"
        })),
    )
    .await;
    assert_eq!(tkt_status, StatusCode::CREATED);
    let ticket_id = tkt["ticket_id"].as_str().unwrap().to_string();

    let (int_msg_status, _) = send_json(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/zenith-ops-site/ops/tickets/{ticket_id}/messages"),
        Some(&support_tok),
        Some(json!({ "body": "Internal note: check UPS hub scan.", "is_internal": true })),
    )
    .await;
    assert_eq!(int_msg_status, StatusCode::CREATED);

    let (pub_msg_status, _) = send_json(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/zenith-ops-site/ops/tickets/{ticket_id}/messages"),
        Some(&support_tok),
        Some(json!({ "body": "Shipped via UPS 1Z999ZENITH!", "is_internal": false })),
    )
    .await;
    assert_eq!(pub_msg_status, StatusCode::CREATED);

    // Customer snapshot MUST strip internal notes!
    let (cust_snap_status, cust_snap) = send_json(
        &app,
        Method::GET,
        "/v1/cms/sites/zenith-ops-site/ops/overview",
        Some(&alice_tok),
        None,
    )
    .await;
    assert_eq!(cust_snap_status, StatusCode::OK);
    let alice_msgs = cust_snap["tickets"][0]["messages"].as_array().unwrap();
    assert_eq!(alice_msgs.len(), 2);
    assert!(
        alice_msgs.iter().all(|m| m["is_internal"] == false),
        "customer portal view must never leak internal staff notes"
    );

    // Staff snapshot sees internal notes AND full audit trail
    let (owner_snap_status, owner_snap) = send_json(
        &app,
        Method::GET,
        "/v1/cms/sites/zenith-ops-site/ops/overview",
        Some(&owner_tok),
        None,
    )
    .await;
    assert_eq!(owner_snap_status, StatusCode::OK);
    assert_eq!(
        owner_snap["tickets"][0]["messages"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert!(!owner_snap["audit_logs"].as_array().unwrap().is_empty());

    // 8. Second Customer is isolated from Alice's customer record & orders
    let (_, bob_reg) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-ops-site/auth/register",
        None,
        Some(json!({
            "email": "bob.customer@example.com",
            "display_name": "Bob Shopper",
            "password": "BobPassword#1"
        })),
    )
    .await;
    let bob_tok = bob_reg["token"].as_str().unwrap().to_string();
    let alice_cust_id = cust_reg["user"]["customer_id"].as_str().unwrap();
    let (cross_cust_status, _) = send_json(
        &app,
        Method::GET,
        &format!("/v1/cms/sites/zenith-ops-site/ops/customers/{alice_cust_id}"),
        Some(&bob_tok),
        None,
    )
    .await;
    assert_eq!(cross_cust_status, StatusCode::FORBIDDEN);

    // 9. Warehouse Operator cannot issue refunds (`payments:refund` denied), while Site Owner can process Return & Refund once (re-processing is blocked)
    let (ret_status, ret) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/zenith-ops-site/ops/returns",
        Some(&alice_tok),
        Some(json!({
            "order_id": order_id,
            "reason": "Need different tier",
            "refund_amount_cents": 2000,
            "restock": true
        })),
    )
    .await;
    assert_eq!(ret_status, StatusCode::CREATED);
    let return_id = ret["return_id"].as_str().unwrap().to_string();

    let (wh_ref_deny, _) = send_json(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/zenith-ops-site/ops/returns/{return_id}/process"),
        Some(&warehouse_tok),
        Some(json!({ "status": "refunded", "approve_refund": true })),
    )
    .await;
    assert_eq!(wh_ref_deny, StatusCode::FORBIDDEN);

    let (proc_status, processed) = send_json(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/zenith-ops-site/ops/returns/{return_id}/process"),
        Some(&owner_tok),
        Some(json!({ "status": "refunded", "approve_refund": true })),
    )
    .await;
    assert_eq!(proc_status, StatusCode::OK);
    assert_eq!(processed["status"], "refunded");

    // Re-processing a terminal Refunded return must fail with 409 Conflict (no double-restock/double-refund)
    let (reproc_status, _) = send_json(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/zenith-ops-site/ops/returns/{return_id}/process"),
        Some(&owner_tok),
        Some(json!({ "status": "refunded", "approve_refund": true })),
    )
    .await;
    assert_eq!(reproc_status, StatusCode::CONFLICT);
}
