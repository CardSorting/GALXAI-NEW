// [LAYER: UI]
//! End-to-end integration test for Cloudflare Email Service transactional delivery & inbound routing,
//! D1 order tracking cache mirroring (`cms_order_tracking_cache` / `cms_email_messages` / `x-galxai-d1-synced`),
//! anti-enumeration magic tracking link dispatch (`POST .../request-link`), and `POST .../ops/cart/sync`.

use std::sync::Arc;

use axum::{
    body::Body,
    extract::State,
    http::{HeaderMap, Method, Request, StatusCode},
    routing::post,
    Json, Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tokio::sync::Mutex;
use tower::ServiceExt;

use galxai::{
    api::build_router,
    build_production_fabric_with_cloudflare,
    domain::types::{
        CmsPageOverlay, CmsPublishTarget, CmsVisibility, CreateCmsAppRequest, PublishCmsRequest,
    },
    CloudflareBackendConfig,
};

struct TempDirGuard(std::path::PathBuf);
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        std::env::remove_var("GALXAI_INTERNAL_SECRET");
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone, Default)]
struct MockCloudflareState {
    d1_queries: Arc<Mutex<Vec<Value>>>,
    emails_sent: Arc<Mutex<Vec<Value>>>,
}

async fn mock_d1_handler(
    State(st): State<MockCloudflareState>,
    Json(body): Json<Value>,
) -> Json<Value> {
    st.d1_queries.lock().await.push(body);
    Json(json!({
        "success": true,
        "errors": [],
        "result": [{ "results": [] }]
    }))
}

async fn mock_email_handler(
    State(st): State<MockCloudflareState>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let mut guard = st.emails_sent.lock().await;
    let id = format!("cf_rest_msg_{}", guard.len() + 1);
    guard.push(body);
    Json(json!({
        "success": true,
        "errors": [],
        "result": { "id": id }
    }))
}

#[derive(Default)]
struct ReqAuth<'a> {
    bearer: Option<&'a str>,
    portal: Option<&'a str>,
    cart: Option<&'a str>,
    internal_secret: Option<&'a str>,
}

async fn req_full(
    app: &Router,
    method: Method,
    uri: &str,
    auth: ReqAuth<'_>,
    body: Option<Value>,
) -> (StatusCode, HeaderMap, Value) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(tok) = auth.bearer {
        b = b.header("authorization", format!("Bearer {tok}"));
    }
    if let Some(tok) = auth.portal {
        b = b.header("x-portal-token", tok);
    }
    if let Some(tok) = auth.cart {
        b = b.header("x-cart-token", tok);
    }
    if let Some(sec) = auth.internal_secret {
        b = b.header("x-galxai-internal-secret", sec);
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
    let headers = resp.headers().clone();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, headers, val)
}

#[tokio::test]
async fn test_cloudflare_email_service_d1_mirror_and_cart_sync_e2e() {
    let cf_state = MockCloudflareState::default();
    let mock_cf_router = Router::new()
        .route(
            "/accounts/:acct/d1/database/:db/query",
            post(mock_d1_handler),
        )
        .route(
            "/accounts/:acct/email/sending/send",
            post(mock_email_handler),
        )
        .with_state(cf_state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let cf_addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, mock_cf_router).await.unwrap();
    });
    let cf_base = format!("http://{cf_addr}");

    let dir = std::env::temp_dir().join(format!("galxai_cf_email_e2e_{}", uuid::Uuid::new_v4()));
    std::env::set_var("GALXAI_INTERNAL_SECRET", "email-sync-internal-secret");
    let _guard = TempDirGuard(dir.clone());

    let cf_cfg = CloudflareBackendConfig {
        account_id: "acct_email_test".to_string(),
        api_token: "cf_tok_email".to_string(),
        d1_database_id: Some("db_email_test".to_string()),
        d1_base_url: Some(cf_base.clone()),
        email_base_url: Some(cf_base.clone()),
        email_from: Some("orders@galx.ai".to_string()),
        email_from_name: Some("GALXAI Storefront".to_string()),
        internal_secret: Some("email-sync-internal-secret".to_string()),
        ..Default::default()
    };
    let fabric =
        build_production_fabric_with_cloudflare("cf-email-secret", Some(&dir), true, &cf_cfg)
            .unwrap();
    let tenant_tok = "tok_cf_email_tenant";
    fabric
        .ledger
        .register_tenant_token("tenant_email", tenant_tok);
    let router = build_router(fabric.clone());
    let slug = "cf-email-shop";

    let app_rec = fabric
        .cms_bridge
        .create_app(
            "tenant_email",
            CreateCmsAppRequest {
                app_id: None,
                name: "Cloudflare Email Commerce Shop".to_string(),
                description: "Transactional email & D1 sync storefront".to_string(),
                model: "claude-sonnet-4-5".to_string(),
                pool_id: None,
                files: Vec::new(),
                pages: vec![CmsPageOverlay {
                    slug: "home".to_string(),
                    title: "Home".to_string(),
                    badge: "Live".to_string(),
                    summary: "Home".to_string(),
                    body: vec!["Storefront home".to_string()],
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
            "tenant_email",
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
    let (st_sso, _, sso_val) = req_full(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/auth/owner-sso"),
        ReqAuth {
            bearer: Some(tenant_tok),
            ..Default::default()
        },
        None,
    )
    .await;
    assert_eq!(st_sso, StatusCode::OK);
    let staff_tok = sso_val["token"].as_str().unwrap().to_string();

    let (st_prod, _, prod_val) = req_full(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/products"),
        ReqAuth {
            portal: Some(&staff_tok),
            ..Default::default()
        },
        Some(json!({
            "sku": "CF-KIT-1",
            "title": "Edge Pass Kit",
            "description": "Cloudflare kit",
            "price_cents": 4500,
            "initial_stock": 25
        })),
    )
    .await;
    assert_eq!(st_prod, StatusCode::CREATED);
    let prod_id = prod_val["product_id"].as_str().unwrap().to_string();

    // 2. Cart Sync (`if_empty` restores once without clobbering active cart, `merge` increments)
    let guest_cart_tok = "guest_sync_tok_123456";
    let (st_sync1, hdr_sync1, val_sync1) = req_full(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/sync"),
        ReqAuth {
            cart: Some(guest_cart_tok),
            ..Default::default()
        },
        Some(json!({
            "items": [{ "product_id": prod_id, "quantity": 2 }],
            "merge_mode": "if_empty"
        })),
    )
    .await;
    assert_eq!(st_sync1, StatusCode::OK);
    assert_eq!(
        hdr_sync1
            .get("x-galxai-d1-synced")
            .and_then(|v| v.to_str().ok()),
        Some("1")
    );
    assert_eq!(val_sync1["items"][0]["quantity"], json!(2));

    let (st_sync2, _, val_sync2) = req_full(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/sync"),
        ReqAuth {
            cart: Some(guest_cart_tok),
            ..Default::default()
        },
        Some(json!({
            "items": [{ "product_id": prod_id, "quantity": 5 }],
            "merge_mode": "if_empty"
        })),
    )
    .await;
    assert_eq!(st_sync2, StatusCode::OK);
    assert_eq!(
        val_sync2["items"][0]["quantity"],
        json!(2),
        "if_empty mode must not clobber existing non-empty cart"
    );

    let (st_sync3, _, val_sync3) = req_full(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/sync"),
        ReqAuth {
            cart: Some(guest_cart_tok),
            ..Default::default()
        },
        Some(json!({
            "items": [{ "product_id": prod_id, "quantity": 1 }],
            "merge_mode": "merge"
        })),
    )
    .await;
    assert_eq!(st_sync3, StatusCode::OK);
    assert_eq!(val_sync3["items"][0]["quantity"], json!(3));

    // 3. Checkout dispatches confirmation email + D1 mirror + `x-galxai-d1-synced: 1`
    let (st_chk, hdr_chk, val_chk) = req_full(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/checkout"),
        ReqAuth {
            cart: Some(guest_cart_tok),
            ..Default::default()
        },
        Some(json!({
            "guest_email": "alice@example.com",
            "payment_method": "card"
        })),
    )
    .await;
    assert_eq!(st_chk, StatusCode::CREATED);
    assert_eq!(
        hdr_chk
            .get("x-galxai-d1-synced")
            .and_then(|v| v.to_str().ok()),
        Some("1")
    );
    let order_id = val_chk["order_id"].as_str().unwrap().to_string();
    assert!(!cf_state.emails_sent.lock().await.is_empty());
    let first_mail = cf_state.emails_sent.lock().await[0].clone();
    assert_eq!(first_mail["to"], json!("alice@example.com"));
    assert!(first_mail["text"].as_str().unwrap().contains(&order_id));
    assert!(first_mail["text"].as_str().unwrap().contains("otk_"));

    let d1_sqls: Vec<String> = cf_state
        .d1_queries
        .lock()
        .await
        .iter()
        .filter_map(|v| v["sql"].as_str().map(ToString::to_string))
        .collect();
    assert!(
        d1_sqls
            .iter()
            .any(|s| s.contains("INTO cms_order_tracking_cache")),
        "Checkout must mirror tracking view to Cloudflare D1"
    );
    assert!(
        d1_sqls
            .iter()
            .any(|s| s.contains("INTO cms_email_messages")),
        "Outbound confirmation email must mirror audit row to Cloudflare D1"
    );

    // 4. Fulfillment + Delivered scan events trigger additional outbound emails
    let emails_before_fulfill = cf_state.emails_sent.lock().await.len();
    let (st_ful, _, val_ful) = req_full(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/orders/{order_id}/fulfill"),
        ReqAuth {
            portal: Some(&staff_tok),
            ..Default::default()
        },
        Some(json!({ "carrier": "UPS Next Day", "tracking_number": "1Z-CF-88" })),
    )
    .await;
    assert_eq!(st_ful, StatusCode::CREATED);
    let shipment_id = val_ful["shipment_id"].as_str().unwrap().to_string();

    let (st_deliv, _, _) = req_full(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/shipments/{shipment_id}/events"),
        ReqAuth {
            portal: Some(&staff_tok),
            ..Default::default()
        },
        Some(json!({ "status": "delivered", "detail": "Front desk", "source": "carrier" })),
    )
    .await;
    assert_eq!(st_deliv, StatusCode::OK);
    let emails_after_deliv = cf_state.emails_sent.lock().await.len();
    assert!(
        emails_after_deliv >= emails_before_fulfill + 2,
        "Fulfillment and delivered scan must each dispatch transactional emails"
    );

    // 5. Anti-enumeration magic tracking link request (uniform 202 for valid vs unknown)
    let (st_link_ok, _, _) = req_full(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/orders/{order_id}/request-link"),
        ReqAuth::default(),
        None,
    )
    .await;
    assert_eq!(st_link_ok, StatusCode::ACCEPTED);
    let emails_after_valid_link = cf_state.emails_sent.lock().await.len();
    assert_eq!(emails_after_valid_link, emails_after_deliv + 1);

    let (st_link_missing, _, _) = req_full(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/orders/ord_missing999999/request-link"),
        ReqAuth::default(),
        None,
    )
    .await;
    assert_eq!(st_link_missing, StatusCode::ACCEPTED);
    assert_eq!(
        cf_state.emails_sent.lock().await.len(),
        emails_after_valid_link,
        "Unknown order ID must not dispatch an email"
    );

    // 6. Staff manual resend + audit log query
    let (st_resend, _, val_resend) = req_full(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/orders/{order_id}/resend-email"),
        ReqAuth {
            portal: Some(&staff_tok),
            ..Default::default()
        },
        None,
    )
    .await;
    assert_eq!(st_resend, StatusCode::OK);
    assert_eq!(val_resend["status"], json!("sent_cloudflare"));

    let (st_list, _, val_list) = req_full(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/emails?order_id={order_id}"),
        ReqAuth {
            portal: Some(&staff_tok),
            ..Default::default()
        },
        None,
    )
    .await;
    assert_eq!(st_list, StatusCode::OK);
    assert!(val_list.as_array().unwrap().len() >= 4);

    // 7. Inbound email webhook route: 401 without secret; linked ticket + auto-status reply with secret
    let (st_in_unauth, _, _) = req_full(
        &router,
        Method::POST,
        &format!("/internal/cms/ops/inbound-email?slug={slug}"),
        ReqAuth::default(),
        Some(json!({
            "from_email": "alice@example.com",
            "to_email": "support@orders.galx.ai",
            "subject": format!("Question on {order_id}"),
            "text_body": "Status check"
        })),
    )
    .await;
    assert_eq!(st_in_unauth, StatusCode::UNAUTHORIZED);

    let emails_before_inbound = cf_state.emails_sent.lock().await.len();
    let (st_in_ok, _, val_in_ok) = req_full(
        &router,
        Method::POST,
        &format!("/internal/cms/ops/inbound-email?slug={slug}"),
        ReqAuth {
            internal_secret: Some("email-sync-internal-secret"),
            ..Default::default()
        },
        Some(json!({
            "from_email": "alice@example.com",
            "to_email": format!("support+{slug}@orders.galx.ai"),
            "subject": format!("Update for {order_id}"),
            "text_body": format!("Please share tracking for {order_id}."),
            "order_id": order_id,
            "provider_message_id": "<cf-inbound-1@example.com>"
        })),
    )
    .await;
    assert_eq!(st_in_ok, StatusCode::OK);
    assert_eq!(val_in_ok["direction"], json!("inbound"));
    assert!(
        val_in_ok["ticket_id"]
            .as_str()
            .is_some_and(|s| s.starts_with("tkt_")),
        "Verified customer inbound email must open a linked support ticket"
    );
    assert_eq!(
        cf_state.emails_sent.lock().await.len(),
        emails_before_inbound + 1,
        "Verified customer inbound email must trigger an auto_status_reply outbound email"
    );
}
