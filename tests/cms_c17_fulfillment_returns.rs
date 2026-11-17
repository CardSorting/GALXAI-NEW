// [LAYER: UI]
//! Commission 17 Adversarial Scenarios 11–12 & Settlement Hardening:
//! Stripe/Adyen HMAC webhooks, internal reservation sweeper cron guard,
//! double-resolved exception 409, concurrent cart checkout TOCTOU, customer
//! discount injection guard, and same-warehouse self-transfer rejection.

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

#[path = "common/c17_harness.rs"]
mod c17_harness;
use c17_harness::{send_json, setup_published_app, TempDirCleanup};

#[tokio::test]
async fn test_commission17_webhooks_sweeper_and_hardening() {
    let dir = std::env::temp_dir().join(format!("galxai-c17-ret-{}", uuid::Uuid::new_v4()));
    let _cleanup = TempDirCleanup(dir.clone());
    let slug = "c17-ret-store";
    let (_fabric, router) = setup_published_app(&dir, slug);

    let (st, owner) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/auth/owner-sso"),
        Some("tok_c17"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let owner_tok = owner["token"].as_str().unwrap().to_string();

    let (st, cust) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/auth/register"),
        None,
        None,
        None,
        Some(json!({
            "email": "alice.c17ret@example.com",
            "display_name": "Alice Ret",
            "password": "StrongPassword#2026"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let cust_tok = cust["token"].as_str().unwrap().to_string();

    let (st, prod) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/products"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "sku": "C17-RET-BULK",
            "title": "Enterprise Reserve SKU",
            "category": "infra",
            "price_cents": 10000,
            "currency": "USD",
            "initial_stock": 2
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let p_bulk_id = prod["product_id"].as_str().unwrap().to_string();

    // Seed an order and a contradictory shipment exception, then resolve it once.
    let (st, ord_a) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/orders"),
        None,
        Some(&cust_tok),
        None,
        Some(json!({ "items": [{ "product_id": p_bulk_id, "quantity": 1 }] })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let ord_a_id = ord_a["order_id"].as_str().unwrap().to_string();

    let (st, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/orders/{ord_a_id}/capture"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "provider_ref": "ch_seed_1" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, ship) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/orders/{ord_a_id}/fulfill"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "carrier": "UPS", "tracking_number": "1Z999AA101" })),
    )
    .await;
    assert!(st.is_success());
    let ship_id = ship["shipment_id"].as_str().unwrap().to_string();

    for (eid, status, detail) in [
        ("ev_ex_1", "exception", "Address hold"),
        ("ev_dl_1", "delivered", "Conflicting delivery scan"),
    ] {
        let (st, _) = send_json(
            &router,
            Method::POST,
            &format!("/v1/cms/sites/{slug}/ops/shipments/{ship_id}/events"),
            None,
            Some(&owner_tok),
            None,
            Some(json!({ "event_id": eid, "status": status, "detail": detail, "source": "ups" })),
        )
        .await;
        assert!(st.is_success());
    }

    let (st, snap) = send_json(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/overview"),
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

    let (st, resolved_exc) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/exceptions/{exc_id}/resolve"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "status": "resolved", "resolution_note": "Confirmed signed POD" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(resolved_exc["status"], "resolved");

    // Restock +1 before guest checkout + TOCTOU race (so 2 units remain: 1 guest + 1 race)
    let (st, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/inventory/adjust"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "product_id": p_bulk_id, "delta": 1, "reason": "replenish" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Guest checkout -> order for webhook signature verification
    let (st, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/items"),
        None,
        None,
        Some("guest_tok_recovery"),
        Some(json!({ "product_id": p_bulk_id, "quantity": 1 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, guest_ord) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/checkout"),
        None,
        None,
        Some("guest_tok_recovery"),
        Some(json!({ "tax_bps": 0, "idempotency_key": "idem_guest_ret_1" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let guest_order_id = guest_ord["order_id"].as_str().unwrap().to_string();

    // SCENARIO 11: Stripe & Adyen HMAC Payment Webhook Signature Verification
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

    let unsigned_req = Request::builder()
        .method(Method::POST)
        .uri(format!("/v1/cms/sites/{slug}/ops/payments/webhook"))
        .header("content-type", "application/json")
        .body(Body::from(wh_body.clone()))
        .unwrap();
    assert_eq!(
        router.clone().oneshot(unsigned_req).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );

    let bad_stripe_req = Request::builder()
        .method(Method::POST)
        .uri(format!("/v1/cms/sites/{slug}/ops/payments/webhook"))
        .header("content-type", "application/json")
        .header("stripe-signature", format!("t={now_ts},v1=deadbeef"))
        .body(Body::from(wh_body.clone()))
        .unwrap();
    assert_eq!(
        router
            .clone()
            .oneshot(bad_stripe_req)
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );

    let good_stripe_req = Request::builder()
        .method(Method::POST)
        .uri(format!("/v1/cms/sites/{slug}/ops/payments/webhook"))
        .header("content-type", "application/json")
        .header("stripe-signature", stripe_sig)
        .body(Body::from(wh_body))
        .unwrap();
    assert_eq!(
        router
            .clone()
            .oneshot(good_stripe_req)
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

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
        .uri(format!("/v1/cms/sites/{slug}/ops/payments/webhook"))
        .header("content-type", "application/json")
        .header("x-adyen-signature", adyen_sig)
        .body(Body::from(adyen_body))
        .unwrap();
    assert_eq!(
        router
            .clone()
            .oneshot(good_adyen_req)
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    std::env::remove_var("GALXAI_STRIPE_WEBHOOK_SECRET");
    std::env::remove_var("GALXAI_ADYEN_HMAC_KEY");

    // SCENARIO 12: Internal Cron Reservation Sweeper & Secret Guard
    std::env::set_var("GALXAI_INTERNAL_SECRET", "c17_cron_internal_secret");
    let bad_cron_req = Request::builder()
        .method(Method::POST)
        .uri("/internal/cms/ops/expire-reservations")
        .header("x-galxai-internal-secret", "wrong_secret")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        router.clone().oneshot(bad_cron_req).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );

    let good_cron_req = Request::builder()
        .method(Method::POST)
        .uri("/internal/cms/ops/expire-reservations")
        .header("x-galxai-internal-secret", "c17_cron_internal_secret")
        .body(Body::empty())
        .unwrap();
    let good_cron_resp = router.clone().oneshot(good_cron_req).await.unwrap();
    assert_eq!(good_cron_resp.status(), StatusCode::OK);
    let cron_bytes = axum::body::to_bytes(good_cron_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let cron_json: Value = serde_json::from_slice(&cron_bytes).unwrap();
    assert!(cron_json["sites_swept"].as_u64().unwrap() >= 1);
    std::env::remove_var("GALXAI_INTERNAL_SECRET");

    let closed_cron_req = Request::builder()
        .method(Method::POST)
        .uri("/internal/cms/ops/expire-reservations")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        router
            .clone()
            .oneshot(closed_cron_req)
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );

    // Low-entropy guest cart token (< 12 chars) rejected (401)
    let weak_cart_req = Request::builder()
        .method(Method::GET)
        .uri(format!("/v1/cms/sites/{slug}/ops/cart"))
        .header("x-cart-token", "short")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        router
            .clone()
            .oneshot(weak_cart_req)
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );

    // Oversized webhook body (> 256 KiB) rejected (413)
    let huge_wh_req = Request::builder()
        .method(Method::POST)
        .uri(format!("/v1/cms/sites/{slug}/ops/payments/webhook"))
        .header("content-type", "application/json")
        .body(Body::from(vec![b' '; 260 * 1024]))
        .unwrap();
    assert_eq!(
        router.clone().oneshot(huge_wh_req).await.unwrap().status(),
        StatusCode::PAYLOAD_TOO_LARGE
    );

    // Double-resolving already-resolved exception rejected (409 Conflict)
    let (st_dup_exc, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/exceptions/{exc_id}/resolve"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "status": "resolved", "resolution_note": "overwrite" })),
    )
    .await;
    assert_eq!(st_dup_exc, StatusCode::CONFLICT);

    // Concurrent cart checkout without idempotency_key must not double-order (TOCTOU guard)
    let race_tok = "guest_race_token_999";
    let (st_add, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/items"),
        None,
        None,
        Some(race_tok),
        Some(json!({ "product_id": p_bulk_id, "quantity": 1 })),
    )
    .await;
    assert_eq!(st_add, StatusCode::OK);
    let checkout_uri = format!("/v1/cms/sites/{slug}/ops/cart/checkout");
    let (r1, r2) = tokio::join!(
        send_json(
            &router,
            Method::POST,
            &checkout_uri,
            None,
            None,
            Some(race_tok),
            Some(json!({ "tax_bps": 0 })),
        ),
        send_json(
            &router,
            Method::POST,
            &checkout_uri,
            None,
            None,
            Some(race_tok),
            Some(json!({ "tax_bps": 0 })),
        )
    );
    let statuses = [r1.0, r2.0];
    assert!(
        statuses.contains(&StatusCode::CREATED) && statuses.contains(&StatusCode::BAD_REQUEST),
        "expected exactly one 201 and one 400 from concurrent cart checkout, got {statuses:?}",
    );

    // Replenish 1 unit so stock check does not mask the customer discount RBAC check (403)
    let (st_restock, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/inventory/adjust"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({ "product_id": p_bulk_id, "delta": 1, "reason": "restock before rbac test" })),
    )
    .await;
    assert_eq!(st_restock, StatusCode::OK);

    // Customer cannot inject arbitrary manual discount_cents on POST /ops/orders (403 Forbidden)
    let (st_cust_disc, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/orders"),
        None,
        Some(&cust_tok),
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
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/inventory/transfer"),
        None,
        Some(&owner_tok),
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
