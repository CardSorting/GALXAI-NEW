// [LAYER: UI]
//! Commission 17 Adversarial Engineering Scenarios (Scenarios 1–10) verifying
//! commercial, financial, inventory, fulfillment, event-replay, exception, and
//! outage-recovery invariants across HTTP & `CmsOpsStore` boundaries.

use std::sync::Arc;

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

struct TempDirCleanup(std::path::PathBuf);
impl Drop for TempDirCleanup {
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
) -> (StatusCode, Value) {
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
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or_else(|_| Value::Null);
    (status, val)
}

fn setup_published_app(
    data_dir: &std::path::Path,
) -> (galxai::execution::HeavensFabric, axum::Router) {
    let fabric = build_production_fabric("c17-master-secret", Some(data_dir), true).unwrap();
    fabric.ledger.register_tenant_token("tenant_c17", "tok_c17");
    let app = fabric
        .cms_bridge
        .create_app(
            "tenant_c17",
            CreateCmsAppRequest {
                app_id: Some("app_c17".to_string()),
                name: "HEAV3NS Enterprise Store".to_string(),
                description: "Commission 17 test storefront".to_string(),
                model: "claude-sonnet-4-5".to_string(),
                pool_id: None,
                files: vec![],
                pages: vec![CmsPageOverlay {
                    slug: "home".to_string(),
                    title: "Home".to_string(),
                    badge: "Store".to_string(),
                    summary: "Enterprise Storefront".to_string(),
                    body: vec!["Unified Commerce".to_string()],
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
            "tenant_c17",
            &app.app_id,
            PublishCmsRequest {
                publish_target: CmsPublishTarget::Heav3nsPress,
                slug: "c17-store".to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
            },
        )
        .unwrap();
    let router = build_router(fabric.clone());
    (fabric, router)
}

#[tokio::test]
async fn test_commission17_all_10_adversarial_scenarios() {
    let dir = std::env::temp_dir().join(format!("galxai-c17-{}", uuid::Uuid::new_v4()));
    let _cleanup = TempDirCleanup(dir.clone());
    let (_fabric, router) = setup_published_app(&dir);

    // Owner SSO & Customer Registration
    let (st, owner) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c17-store/auth/owner-sso",
        Some("tok_c17"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let owner_tok = owner["token"].as_str().unwrap().to_string();

    let (st, cust_a) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c17-store/auth/register",
        None,
        None,
        None,
        Some(json!({
            "email": "alice.c17@example.com",
            "display_name": "Alice C17",
            "password": "StrongPassword#2026"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let cust_a_tok = cust_a["token"].as_str().unwrap().to_string();

    let (st, cust_b) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c17-store/auth/register",
        None,
        None,
        None,
        Some(json!({
            "email": "bob.c17@example.com",
            "display_name": "Bob C17",
            "password": "StrongPassword#2026"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let cust_b_tok = cust_b["token"].as_str().unwrap().to_string();

    // Create scarce product (1 unit) and multi-unit product ($100 each, 10 units)
    let (st, p_scarce) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c17-store/ops/products",
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "sku": "C17-SCARCE",
            "title": "Scarce Collector Unit",
            "price_cents": 5000,
            "initial_stock": 1
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let p_scarce_id = p_scarce["product_id"].as_str().unwrap().to_string();

    let (st, p_bulk) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c17-store/ops/products",
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "sku": "C17-BULK",
            "title": "Enterprise Node",
            "price_cents": 10000,
            "initial_stock": 10
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let p_bulk_id = p_bulk["product_id"].as_str().unwrap().to_string();

    // Create 20% off coupon C17PROMO20
    let (st, _) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c17-store/ops/promotions",
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "code": "C17PROMO20",
            "kind": "percent_bps",
            "value": 2000,
            "min_order_cents": 1000
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    // -------------------------------------------------------------------------
    // SCENARIO 2: Inventory Contention (last unit raced concurrently)
    // -------------------------------------------------------------------------
    let r_arc = Arc::new(router.clone());
    let pid_c1 = p_scarce_id.clone();
    let pid_c2 = p_scarce_id.clone();
    let tok1 = cust_a_tok.clone();
    let tok2 = cust_b_tok.clone();
    let r1 = Arc::clone(&r_arc);
    let r2 = Arc::clone(&r_arc);
    let (res1, res2) = tokio::join!(
        async move {
            send_json(
                &r1,
                Method::POST,
                "/v1/cms/sites/c17-store/ops/orders",
                None,
                Some(&tok1),
                None,
                Some(json!({ "items": [{ "product_id": pid_c1, "quantity": 1 }], "tax_bps": 0 })),
            )
            .await
        },
        async move {
            send_json(
                &r2,
                Method::POST,
                "/v1/cms/sites/c17-store/ops/orders",
                None,
                Some(&tok2),
                None,
                Some(json!({ "items": [{ "product_id": pid_c2, "quantity": 1 }], "tax_bps": 0 })),
            )
            .await
        }
    );
    let statuses = [res1.0, res2.0];
    assert!(
        statuses.contains(&StatusCode::CREATED) && statuses.contains(&StatusCode::CONFLICT),
        "expected exactly one winner (201) and one contention loser (409), got: {statuses:?}"
    );

    // -------------------------------------------------------------------------
    // SCENARIO 1 & 3 & 9: Duplicate Payment Timeout + Retry + Delayed Webhook + Replay
    // -------------------------------------------------------------------------
    let (st, _) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c17-store/ops/cart/items",
        None,
        Some(&cust_a_tok),
        None,
        Some(json!({ "product_id": p_bulk_id, "quantity": 2 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, ord_timeout) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c17-store/ops/cart/checkout",
        None,
        Some(&cust_a_tok),
        None,
        Some(json!({
            "promo_code": "C17PROMO20",
            "tax_bps": 0,
            "idempotency_key": "idem_checkout_1",
            "simulate_payment_timeout": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(ord_timeout["status"], "pending");
    assert_eq!(ord_timeout["payment_status"], "ambiguous");
    assert_eq!(ord_timeout["total_cents"], 16000); // $200 - 20% = $160
    let ord1_id = ord_timeout["order_id"].as_str().unwrap().to_string();

    // Retry with same idempotency_key via direct order endpoint must return exact same order
    let (st, ord_retry) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c17-store/ops/orders",
        None,
        Some(&cust_a_tok),
        None,
        Some(json!({
            "items": [{ "product_id": p_bulk_id, "quantity": 2 }],
            "idempotency_key": "idem_checkout_1"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(ord_retry["order_id"], ord1_id);

    // Scenario 3: Delayed payment webhook reconciles ambiguous order + resolves exception
    let (st, ord_reconciled) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c17-store/ops/payments/webhook",
        None,
        None,
        None,
        Some(json!({
            "event_id": "wh_ev_pay_1",
            "order_id": ord1_id,
            "provider_ref": "stripe_ch_999",
            "outcome": "succeeded"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ord_reconciled["status"], "confirmed");
    assert_eq!(ord_reconciled["payment_status"], "captured");

    // Scenario 9: Webhook replay with same event_id is idempotent (no duplicate side effects)
    let (st, ord_replay) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c17-store/ops/payments/webhook",
        None,
        None,
        None,
        Some(json!({
            "event_id": "wh_ev_pay_1",
            "order_id": ord1_id,
            "provider_ref": "stripe_ch_999",
            "outcome": "succeeded"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ord_replay["status"], "confirmed");

    // -------------------------------------------------------------------------
    // SCENARIO 4 & 6: Partial Fulfillment + Concurrent Cancellation Conflict
    // -------------------------------------------------------------------------
    let (st, shp1) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c17-store/ops/orders/{ord1_id}/fulfill"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "carrier": "UPS",
            "tracking_number": "1Z999AA101",
            "items": [{ "product_id": p_bulk_id, "quantity": 1 }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let shp1_id = shp1["shipment_id"].as_str().unwrap().to_string();

    // Concurrent cancel after partial shipment must be rejected (409 Conflict) and logged as exception
    let (st, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c17-store/ops/orders/{ord1_id}/status"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "status": "cancelled" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Fulfill remaining 1 unit on second shipment
    let (st, _shp2) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c17-store/ops/orders/{ord1_id}/fulfill"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "carrier": "FedEx",
            "tracking_number": "FDX888222"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    // -------------------------------------------------------------------------
    // SCENARIO 7 & 9: Contradictory Carrier Events + Event Replay Idempotency
    // -------------------------------------------------------------------------
    let (st, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c17-store/ops/shipments/{shp1_id}/events"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "event_id": "trk_ev_1",
            "status": "exception",
            "detail": "Address verification delay"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Replay same event_id -> deduplicated
    let (st, shp_replay) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c17-store/ops/shipments/{shp1_id}/events"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "event_id": "trk_ev_1",
            "status": "exception",
            "detail": "Address verification delay"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(shp_replay["events"].as_array().unwrap().len(), 2);

    // Contradictory Delivered after Exception surfaces OperationalException
    let (st, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c17-store/ops/shipments/{shp1_id}/events"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "event_id": "trk_ev_2",
            "status": "delivered",
            "detail": "Left at front door"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // -------------------------------------------------------------------------
    // SCENARIO 5: Partial Return (1 of 2 discounted units = $80) + WriteOffDamaged
    // -------------------------------------------------------------------------
    let (st, ret) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c17-store/ops/returns",
        None,
        Some(&cust_a_tok),
        None,
        Some(json!({
            "order_id": ord1_id,
            "reason": "Damaged in transit",
            "items": [{ "product_id": p_bulk_id, "quantity": 1 }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(ret["refund_amount_cents"], 8000); // 1/2 of $160 discounted paid total
    let ret_id = ret["return_id"].as_str().unwrap().to_string();

    let (st, ret_done) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c17-store/ops/returns/{ret_id}/process"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "status": "refunded",
            "approve_refund": true,
            "disposition": "write_off_damaged"
        })),
    )
    .await;
    assert!(st.is_success());
    assert_eq!(ret_done["disposition"], "write_off_damaged");

    // -------------------------------------------------------------------------
    // SCENARIO 8: Admin Intervention (Warehouse transfer + Resolve Exception + RBAC)
    // -------------------------------------------------------------------------
    let (st, _) = send_json(
        &router,
        Method::POST,
        "/v1/cms/sites/c17-store/ops/inventory/transfer",
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "product_id": p_bulk_id,
            "from_warehouse_id": "wh_primary",
            "to_warehouse_id": "wh_east",
            "quantity": 3,
            "reason": "East hub rebalance"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, snap) = send_json(
        &router,
        Method::GET,
        "/v1/cms/sites/c17-store/ops/overview",
        None,
        Some(&owner_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let exc_id = snap["exceptions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["category"] == "shipment_contradiction")
        .unwrap()["exception_id"]
        .as_str()
        .unwrap()
        .to_string();

    // Customer blocked from resolving exceptions (403)
    let (st, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c17-store/ops/exceptions/{exc_id}/resolve"),
        None,
        Some(&cust_a_tok),
        None,
        Some(json!({ "status": "resolved", "resolution_note": "hijack" })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, resolved_exc) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/c17-store/ops/exceptions/{exc_id}/resolve"),
        None,
        Some(&owner_tok),
        None,
        Some(
            json!({ "status": "resolved", "resolution_note": "Confirmed signed POD with carrier" }),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(resolved_exc["status"], "resolved");

    // -------------------------------------------------------------------------
    // SCENARIO 10: Recovery After Outage (Cold restart from durable disk)
    // -------------------------------------------------------------------------
    let restarted_fabric = build_production_fabric("c17-master-secret", Some(&dir), true).unwrap();
    restarted_fabric
        .ledger
        .register_tenant_token("tenant_c17", "tok_c17");
    let restarted_router = build_router(restarted_fabric.clone());
    let (st, sess) = send_json(
        &restarted_router,
        Method::POST,
        "/v1/cms/sites/c17-store/auth/login",
        None,
        None,
        None,
        Some(json!({
            "email": "alice.c17@example.com",
            "password": "StrongPassword#2026"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(sess["user"]["email"], "alice.c17@example.com");

    // Guest checkout + expire-reservations sweep after restart
    let (st, _) = send_json(
        &restarted_router,
        Method::POST,
        "/v1/cms/sites/c17-store/ops/cart/items",
        None,
        None,
        Some("guest_tok_recovery"),
        Some(json!({ "product_id": p_bulk_id, "quantity": 1 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, guest_ord) = send_json(
        &restarted_router,
        Method::POST,
        "/v1/cms/sites/c17-store/ops/cart/checkout",
        None,
        None,
        Some("guest_tok_recovery"),
        Some(json!({ "tax_bps": 0, "idempotency_key": "idem_guest_1" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(guest_ord["total_cents"], 10000);

    // Owner expires reservations cleanly after restart
    let (st, owner2) = send_json(
        &restarted_router,
        Method::POST,
        "/v1/cms/sites/c17-store/auth/owner-sso",
        Some("tok_c17"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let owner2_tok = owner2["token"].as_str().unwrap().to_string();
    let (st, _) = send_json(
        &restarted_router,
        Method::POST,
        "/v1/cms/sites/c17-store/ops/inventory/expire-reservations",
        None,
        Some(&owner2_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Verify damaged unit and warehouse transfer persisted across outage restart
    let (st, final_snap) = send_json(
        &restarted_router,
        Method::GET,
        "/v1/cms/sites/c17-store/ops/overview",
        None,
        Some(&owner2_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let inv = final_snap["inventory"].as_array().unwrap();
    let primary_bulk = inv
        .iter()
        .find(|l| l["product_id"] == p_bulk_id && l["warehouse_id"] == "wh_primary")
        .unwrap();
    let east_bulk = inv
        .iter()
        .find(|l| l["product_id"] == p_bulk_id && l["warehouse_id"] == "wh_east")
        .unwrap();
    assert_eq!(primary_bulk["damaged"], 1);
    assert_eq!(east_bulk["on_hand"], 3);
    assert_eq!(final_snap["orders"].as_array().unwrap().len(), 3);

    // -------------------------------------------------------------------------
    // SCENARIO 11: Stripe & Adyen HMAC Payment Webhook Signature Verification
    // -------------------------------------------------------------------------
    let guest_order_id = guest_ord["order_id"].as_str().unwrap().to_string();
    let stripe_secret = "whsec_c17_test_secret";
    let adyen_key_hex = hex::encode(b"adyen_c17_hmac_key_32bytes_00001");
    std::env::set_var("GALXAI_STRIPE_WEBHOOK_SECRET", stripe_secret);
    std::env::set_var("GALXAI_ADYEN_HMAC_KEY", &adyen_key_hex);

    let wh_body = serde_json::to_vec(&json!({
        "event_id": "evt_c17_stripe_sig_1",
        "order_id": guest_order_id,
        "provider_ref": "ch_stripe_1",
        "outcome": "captured"
    }))
    .unwrap();
    let now_ts = chrono::Utc::now().timestamp();
    let mut stripe_signed_payload = format!("{now_ts}.").into_bytes();
    stripe_signed_payload.extend_from_slice(&wh_body);
    let stripe_sig = format!(
        "t={now_ts},v1={}",
        hex::encode(galxai::plumbing::crypto::hmac_sha256(
            stripe_secret.as_bytes(),
            &stripe_signed_payload
        ))
    );

    // Unsigned webhook rejected (401) when secret is configured
    let unsigned_req = Request::builder()
        .method(Method::POST)
        .uri("/v1/cms/sites/c17-store/ops/payments/webhook")
        .header("content-type", "application/json")
        .body(Body::from(wh_body.clone()))
        .unwrap();
    let unsigned_resp = restarted_router
        .clone()
        .oneshot(unsigned_req)
        .await
        .unwrap();
    assert_eq!(unsigned_resp.status(), StatusCode::UNAUTHORIZED);

    // Invalid Stripe signature rejected (401)
    let bad_stripe_req = Request::builder()
        .method(Method::POST)
        .uri("/v1/cms/sites/c17-store/ops/payments/webhook")
        .header("content-type", "application/json")
        .header("stripe-signature", format!("t={now_ts},v1=deadbeef"))
        .body(Body::from(wh_body.clone()))
        .unwrap();
    let bad_stripe_resp = restarted_router
        .clone()
        .oneshot(bad_stripe_req)
        .await
        .unwrap();
    assert_eq!(bad_stripe_resp.status(), StatusCode::UNAUTHORIZED);

    // Valid Stripe HMAC signature accepted (200)
    let good_stripe_req = Request::builder()
        .method(Method::POST)
        .uri("/v1/cms/sites/c17-store/ops/payments/webhook")
        .header("content-type", "application/json")
        .header("stripe-signature", stripe_sig)
        .body(Body::from(wh_body))
        .unwrap();
    let good_stripe_resp = restarted_router
        .clone()
        .oneshot(good_stripe_req)
        .await
        .unwrap();
    assert_eq!(good_stripe_resp.status(), StatusCode::OK);

    // Valid Adyen HMAC signature accepted (200)
    let adyen_body = serde_json::to_vec(&json!({
        "event_id": "evt_c17_adyen_sig_1",
        "order_id": guest_order_id,
        "provider_ref": "psp_adyen_1",
        "outcome": "captured"
    }))
    .unwrap();
    let adyen_key_bytes = hex::decode(&adyen_key_hex).unwrap();
    let adyen_sig = galxai::plumbing::crypto::base64_encode(
        &galxai::plumbing::crypto::hmac_sha256(&adyen_key_bytes, &adyen_body),
    );
    let good_adyen_req = Request::builder()
        .method(Method::POST)
        .uri("/v1/cms/sites/c17-store/ops/payments/webhook")
        .header("content-type", "application/json")
        .header("x-adyen-signature", adyen_sig)
        .body(Body::from(adyen_body))
        .unwrap();
    let good_adyen_resp = restarted_router
        .clone()
        .oneshot(good_adyen_req)
        .await
        .unwrap();
    assert_eq!(good_adyen_resp.status(), StatusCode::OK);

    std::env::remove_var("GALXAI_STRIPE_WEBHOOK_SECRET");
    std::env::remove_var("GALXAI_ADYEN_HMAC_KEY");

    // -------------------------------------------------------------------------
    // SCENARIO 12: Internal Cron Reservation Sweeper & Secret Guard
    // -------------------------------------------------------------------------
    std::env::set_var("GALXAI_INTERNAL_SECRET", "c17_cron_internal_secret");
    let bad_cron_req = Request::builder()
        .method(Method::POST)
        .uri("/internal/cms/ops/expire-reservations")
        .header("x-galxai-internal-secret", "wrong_secret")
        .body(Body::empty())
        .unwrap();
    let bad_cron_resp = restarted_router
        .clone()
        .oneshot(bad_cron_req)
        .await
        .unwrap();
    assert_eq!(bad_cron_resp.status(), StatusCode::UNAUTHORIZED);

    let good_cron_req = Request::builder()
        .method(Method::POST)
        .uri("/internal/cms/ops/expire-reservations")
        .header("x-galxai-internal-secret", "c17_cron_internal_secret")
        .body(Body::empty())
        .unwrap();
    let good_cron_resp = restarted_router
        .clone()
        .oneshot(good_cron_req)
        .await
        .unwrap();
    assert_eq!(good_cron_resp.status(), StatusCode::OK);
    let cron_bytes = axum::body::to_bytes(good_cron_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let cron_json: Value = serde_json::from_slice(&cron_bytes).unwrap();
    assert!(cron_json["sites_swept"].as_u64().unwrap() >= 1);
    std::env::remove_var("GALXAI_INTERNAL_SECRET");

    // Unset GALXAI_INTERNAL_SECRET must fail CLOSED (401 Unauthorized)
    let closed_cron_req = Request::builder()
        .method(Method::POST)
        .uri("/internal/cms/ops/expire-reservations")
        .body(Body::empty())
        .unwrap();
    let closed_cron_resp = restarted_router
        .clone()
        .oneshot(closed_cron_req)
        .await
        .unwrap();
    assert_eq!(closed_cron_resp.status(), StatusCode::UNAUTHORIZED);

    // Low-entropy guest cart token (< 12 chars) rejected (401)
    let weak_cart_req = Request::builder()
        .method(Method::GET)
        .uri("/v1/cms/sites/c17-store/ops/cart")
        .header("x-cart-token", "short")
        .body(Body::empty())
        .unwrap();
    let weak_cart_resp = restarted_router
        .clone()
        .oneshot(weak_cart_req)
        .await
        .unwrap();
    assert_eq!(weak_cart_resp.status(), StatusCode::UNAUTHORIZED);

    // Oversized webhook body (> 256 KiB) rejected (413)
    let huge_wh_req = Request::builder()
        .method(Method::POST)
        .uri("/v1/cms/sites/c17-store/ops/payments/webhook")
        .header("content-type", "application/json")
        .body(Body::from(vec![b' '; 260 * 1024]))
        .unwrap();
    let huge_wh_resp = restarted_router.clone().oneshot(huge_wh_req).await.unwrap();
    assert_eq!(huge_wh_resp.status(), StatusCode::PAYLOAD_TOO_LARGE);

    // Double-resolving already-resolved exception rejected (409 Conflict)
    let (st_dup_exc, _) = send_json(
        &restarted_router,
        Method::POST,
        &format!("/v1/cms/sites/c17-store/ops/exceptions/{exc_id}/resolve"),
        None,
        Some(&owner2_tok),
        None,
        Some(json!({ "status": "resolved", "resolution_note": "overwrite" })),
    )
    .await;
    assert_eq!(st_dup_exc, StatusCode::CONFLICT);

    // Concurrent cart checkout without idempotency_key must not double-order (TOCTOU guard)
    let race_tok = "guest_race_token_999";
    let (st_add, _) = send_json(
        &restarted_router,
        Method::POST,
        "/v1/cms/sites/c17-store/ops/cart/items",
        None,
        None,
        Some(race_tok),
        Some(json!({ "product_id": p_bulk_id, "quantity": 1 })),
    )
    .await;
    assert_eq!(st_add, StatusCode::OK);
    let (r1, r2) = tokio::join!(
        send_json(
            &restarted_router,
            Method::POST,
            "/v1/cms/sites/c17-store/ops/cart/checkout",
            None,
            None,
            Some(race_tok),
            Some(json!({ "tax_bps": 0 })),
        ),
        send_json(
            &restarted_router,
            Method::POST,
            "/v1/cms/sites/c17-store/ops/cart/checkout",
            None,
            None,
            Some(race_tok),
            Some(json!({ "tax_bps": 0 })),
        )
    );
    let statuses = [r1.0, r2.0];
    assert!(
        statuses.contains(&StatusCode::CREATED) && statuses.contains(&StatusCode::BAD_REQUEST),
        "expected exactly one 201 and one 400 from concurrent cart checkout, got {:?}",
        statuses
    );

    // Customer cannot inject arbitrary manual discount_cents on POST /ops/orders (403 Forbidden)
    let (st_cust_disc, _) = send_json(
        &restarted_router,
        Method::POST,
        "/v1/cms/sites/c17-store/ops/orders",
        None,
        Some(&cust_a_tok),
        None,
        Some(json!({
            "items": [{ "product_id": p_bulk_id, "quantity": 1 }],
            "discount_cents": 5000
        })),
    )
    .await;
    assert_eq!(st_cust_disc, StatusCode::FORBIDDEN);

    // Same-warehouse self-transfer rejected (400 Bad Request)
    let (st_self_xfer, _) = send_json(
        &restarted_router,
        Method::POST,
        "/v1/cms/sites/c17-store/ops/inventory/transfer",
        None,
        Some(&owner2_tok),
        None,
        Some(json!({
            "product_id": p_bulk_id,
            "from_warehouse_id": "wh_primary",
            "to_warehouse_id": "wh_primary",
            "quantity": 1,
            "reason": "no-op"
        })),
    )
    .await;
    assert_eq!(st_self_xfer, StatusCode::BAD_REQUEST);
}
