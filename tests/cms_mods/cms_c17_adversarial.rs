// [LAYER: UI]
//! Commission 17 Adversarial Engineering Scenarios (Scenarios 1–10) verifying
//! commercial, financial, inventory, fulfillment, event-replay, exception, and
//! outage-recovery invariants across HTTP & `CmsOpsStore` boundaries.

use axum::http::{Method, StatusCode};
use galxai::{build_production_fabric, build_router};
use serde_json::json;
use std::sync::Arc;

use crate::c17_harness;
use c17_harness::{send_json, setup_published_app, TempDirCleanup};

#[tokio::test]
async fn test_commission17_all_10_adversarial_scenarios() {
    let dir = std::env::temp_dir().join(format!("galxai-c17-{}", uuid::Uuid::new_v4()));
    let _cleanup = TempDirCleanup(dir.clone());
    let (_fabric, router) = setup_published_app(&dir, "c17-store");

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
    let _wh_guard = crate::env_guard::WebhookSecretGuard::cleared().await;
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
    drop(_wh_guard);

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
}
