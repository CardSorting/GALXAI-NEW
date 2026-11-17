// [LAYER: UI]
//! End-to-end integration tests for Commissioned Order Checkout, Dedicated Order Status,
//! Guest Capability Token & Email Verification Anti-Enumeration, Shipment Tracking Progression,
//! One-Click Reorder, and Published SSR Zero-Script Navigation.

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use galxai::api::build_router;
use galxai::build_production_fabric;
use galxai::domain::types::{
    CmsPageOverlay, CmsPublishTarget, CmsVisibility, CreateCmsAppRequest, PublishCmsRequest,
};

struct TempDirGuard(std::path::PathBuf);
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn req_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    portal_tok: Option<&str>,
    cart_tok: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let (status, bytes) = req_raw(app, method, uri, bearer, portal_tok, cart_tok, body).await;
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

async fn req_raw(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    portal_tok: Option<&str>,
    cart_tok: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Vec<u8>) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        b = b.header("authorization", format!("Bearer {tok}"));
    }
    if let Some(tok) = portal_tok {
        b = b.header("x-portal-token", tok);
    }
    if let Some(tok) = cart_tok {
        b = b.header("x-cart-token", tok);
    }
    let req = if let Some(json_body) = body {
        b.header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&json_body).unwrap()))
            .unwrap()
    } else {
        b.body(Body::empty()).unwrap()
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, bytes.to_vec())
}

#[tokio::test]
async fn test_order_checkout_tracking_security_reorder_and_ssr_nav() {
    let dir = std::env::temp_dir().join(format!("galxai_order_ux_{}", uuid::Uuid::new_v4()));
    let _guard = TempDirGuard(dir.clone());
    let fabric = build_production_fabric("order-ux-secret", Some(&dir), true).unwrap();
    let tenant_tok = "tok_order_ux_a";
    fabric.ledger.register_tenant_token("tenant_ux", tenant_tok);
    let router = build_router(fabric.clone());
    let slug = "zenith-ux-shop";

    let app_rec = fabric
        .cms_bridge
        .create_app(
            "tenant_ux",
            CreateCmsAppRequest {
                app_id: None,
                name: "Zenith UX Store".to_string(),
                description: "Order & cart UX test site".to_string(),
                model: "claude-sonnet-4-5".to_string(),
                pool_id: None,
                files: Vec::new(),
                pages: vec![CmsPageOverlay {
                    slug: "home".to_string(),
                    title: "Home".to_string(),
                    badge: "Live".to_string(),
                    summary: "Storefront home".to_string(),
                    body: vec!["Browse our hardware.".to_string()],
                    translations: Default::default(),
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
            "tenant_ux",
            &app_rec.app_id,
            PublishCmsRequest {
                publish_target: CmsPublishTarget::Heav3nsPress,
                slug: slug.to_string(),
                custom_domain: None,
                visibility: CmsVisibility::Public,
            },
        )
        .unwrap();

    // 1. Provision product via Owner SSO
    let (st_sso, sso_val) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/auth/owner-sso"),
        Some(tenant_tok),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_sso, StatusCode::OK);
    let staff_tok = sso_val["token"].as_str().unwrap().to_string();

    let (st_prod, prod_val) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/products"),
        None,
        Some(&staff_tok),
        None,
        Some(json!({
            "sku": "ZEN-KEY-1",
            "title": "Zenith NFC Key",
            "description": "Titanium pass",
            "price_cents": 4500,
            "initial_stock": 20
        })),
    )
    .await;
    assert_eq!(st_prod, StatusCode::CREATED);
    let prod_id = prod_val["product_id"].as_str().unwrap().to_string();

    // 2. Guest adds item & completes structured checkout with shipping address & express shipping
    let guest_cart_a = "guest_cart_alpha_123456";
    let (st_add, _) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/items"),
        None,
        None,
        Some(guest_cart_a),
        Some(json!({ "product_id": prod_id, "quantity": 2 })),
    )
    .await;
    assert_eq!(st_add, StatusCode::OK);

    let (st_chk, chk_val) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/checkout"),
        None,
        None,
        Some(guest_cart_a),
        Some(json!({
            "guest_email": "Alice@Example.COM",
            "shipping_cents": 1200,
            "payment_method": "express_wallet",
            "shipping_address": {
                "label": "Office",
                "line1": "742 Evergreen Terrace",
                "city": "San Francisco",
                "country": "US",
                "postal_code": "94107"
            }
        })),
    )
    .await;
    assert_eq!(st_chk, StatusCode::CREATED);
    let order_id = chk_val["order_id"].as_str().unwrap().to_string();
    let tracking_tok = chk_val["tracking_token"].as_str().unwrap().to_string();
    assert!(tracking_tok.starts_with("otk_"));
    assert_eq!(chk_val["shipping_cents"], json!(1200));
    assert_eq!(chk_val["tax_cents"], json!(743));
    assert_eq!(chk_val["total_cents"], json!(10943));

    // 3. Anti-enumeration: unverified guest lookup, wrong email, wrong token, or @guest.local all return uniform 404
    let (st_unverified, err_unverified) = req_json(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/orders/{order_id}/tracking"),
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_unverified, StatusCode::NOT_FOUND);

    let (st_missing, err_missing) = req_json(
        &router,
        Method::GET,
        &format!(
            "/v1/cms/sites/{slug}/ops/orders/ord_nonexistent/tracking?email=alice@example.com"
        ),
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_missing, StatusCode::NOT_FOUND);
    assert_eq!(
        err_unverified["error"]["message"], err_missing["error"]["message"],
        "must return uniform anti-enumeration error"
    );

    let (st_wrong_tok, _) = req_json(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/orders/{order_id}/tracking?order_token=otk_wrong"),
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_wrong_tok, StatusCode::NOT_FOUND);

    let (st_guest_probe, _) = req_json(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/orders/{order_id}/tracking?email=foo@guest.local"),
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_guest_probe, StatusCode::NOT_FOUND);

    // 4. Capability token lookup returns masked email & destination city without raw street line1
    let (st_tok_ok, tok_view) = req_json(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/orders/{order_id}/tracking?order_token={tracking_tok}"),
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_tok_ok, StatusCode::OK);
    assert_eq!(tok_view["customer_email_masked"], json!("a***@example.com"));
    assert_eq!(
        tok_view["shipping_destination_summary"],
        json!("San Francisco, US, 94107")
    );
    assert!(tok_view["shipping_address"].is_null());
    assert_eq!(tok_view["steps"].as_array().unwrap().len(), 5);

    // 5. Case-insensitive email verification succeeds cleanly
    let (st_email_ok, _) = req_json(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/orders/{order_id}/tracking?email=ALICE@example.com"),
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_email_ok, StatusCode::OK);

    // 6. Foreign customer registration cannot read Alice's order; staff gets full shipping_address
    let (st_reg_bob, bob_val) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/auth/register"),
        None,
        None,
        None,
        Some(json!({
            "email": "bob@example.com",
            "display_name": "Bob Other",
            "password": "Password!123"
        })),
    )
    .await;
    assert_eq!(st_reg_bob, StatusCode::CREATED);
    let bob_tok = bob_val["token"].as_str().unwrap();

    let (st_bob_denied, _) = req_json(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/orders/{order_id}/tracking"),
        None,
        Some(bob_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_bob_denied, StatusCode::NOT_FOUND);

    let (st_staff_ok, staff_view) = req_json(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/orders/{order_id}/tracking"),
        None,
        Some(&staff_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_staff_ok, StatusCode::OK);
    assert_eq!(staff_view["viewer_scope"], json!("staff"));
    assert_eq!(
        staff_view["shipping_address"]["line1"],
        json!("742 Evergreen Terrace")
    );

    // 7. Capture -> Fulfill -> Post Shipment Scans -> Verify Delivered Lifecycle Step
    let (st_cap, _) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/orders/{order_id}/capture"),
        None,
        Some(&staff_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_cap, StatusCode::OK);

    let (st_ful, ful_val) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/orders/{order_id}/fulfill"),
        None,
        Some(&staff_tok),
        None,
        Some(json!({ "carrier": "UPS Next Day", "tracking_number": "1Z-UX-999" })),
    )
    .await;
    assert_eq!(st_ful, StatusCode::CREATED);
    let shipment_id = ful_val["shipment_id"].as_str().unwrap().to_string();

    let (st_ev1, _) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/shipments/{shipment_id}/events"),
        None,
        Some(&staff_tok),
        None,
        Some(json!({ "status": "out_for_delivery", "detail": "On delivery truck", "source": "carrier" })),
    )
    .await;
    assert_eq!(st_ev1, StatusCode::OK);

    let (st_ev2, _) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/shipments/{shipment_id}/events"),
        None,
        Some(&staff_tok),
        None,
        Some(
            json!({ "status": "delivered", "detail": "Front concierge desk", "source": "carrier" }),
        ),
    )
    .await;
    assert_eq!(st_ev2, StatusCode::OK);

    let (st_tracked, tracked_view) = req_json(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/orders/{order_id}/tracking?email=alice@example.com"),
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_tracked, StatusCode::OK);
    let steps = tracked_view["steps"].as_array().unwrap();
    assert_eq!(steps[4]["key"], json!("delivered"));
    assert_eq!(steps[4]["state"], json!("completed"));
    assert_eq!(steps[4]["detail"], json!("Front concierge desk"));
    assert_eq!(
        tracked_view["shipments"][0]["events"]
            .as_array()
            .unwrap()
            .len(),
        3
    );

    // 8. One-click Reorder repopulates guest cart cleanly
    let (st_reord, reord_cart) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/orders/{order_id}/reorder"),
        None,
        None,
        Some(guest_cart_a),
        Some(json!({ "order_token": tracking_tok })),
    )
    .await;
    assert_eq!(st_reord, StatusCode::OK);
    assert_eq!(reord_cart["item_count"], json!(2));
    assert_eq!(reord_cart["subtotal_cents"], json!(9000));

    // 9. Published SSR /preview preserves header/footer commerce nav on overview and subpages
    let (st_prev, prev_bytes) = req_raw(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/preview?page=home"),
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_prev, StatusCode::OK);
    let prev_html = String::from_utf8(prev_bytes).unwrap();
    assert!(prev_html.contains("/portal?view=shop"));
    assert!(prev_html.contains("/portal?view=cart"));
    assert!(prev_html.contains("/portal?view=track"));

    let (st_port, port_bytes) = req_raw(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/portal"),
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_port, StatusCode::OK);
    let port_html = String::from_utf8(port_bytes).unwrap();
    assert!(port_html.contains("renderOrderStatusPanel"));
    assert!(port_html.contains("track-order-id"));
    assert!(port_html.contains("checkout-shipping-method"));
    assert!(port_html.contains("recent-orders-panel"));
}
