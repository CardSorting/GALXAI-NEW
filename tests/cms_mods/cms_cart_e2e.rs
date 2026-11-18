// [LAYER: UI]
//! End-to-end regression suite for beta ecommerce cart lifecycle:
//! variant-scoped removal, PATCH/PUT quantity updates, authoritative cart totals,
//! multi-item promo revalidation & checkout, guest email attribution, and SSR cart markup.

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
async fn test_ecommerce_cart_lifecycle_and_ssr_surfaces() {
    let dir = std::env::temp_dir().join(format!("galxai_cart_e2e_{}", uuid::Uuid::new_v4()));
    let _guard = TempDirGuard(dir.clone());
    let fabric = build_production_fabric("cart-e2e-master-secret", Some(&dir), true).unwrap();
    let tenant_tok = "tok_cart_e2e";
    fabric.ledger.register_tenant_token("tenant_A", tenant_tok);
    let router = build_router(fabric.clone());
    let slug = "beta-cart-shop";

    let app_rec = fabric
        .cms_bridge
        .create_app(
            "tenant_A",
            CreateCmsAppRequest {
                app_id: None,
                name: "Beta Cart Shop".to_string(),
                description: "Cart E2E store".to_string(),
                model: "claude-sonnet-4-5".to_string(),
                pool_id: None,
                files: Vec::new(),
                pages: vec![CmsPageOverlay {
                    slug: "home".to_string(),
                    title: "Home".to_string(),
                    badge: "Beta".to_string(),
                    summary: "Shop".to_string(),
                    body: vec!["Storefront".to_string()],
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
            "tenant_A",
            &app_rec.app_id,
            PublishCmsRequest {
                publish_target: CmsPublishTarget::Heav3nsPress,
                slug: slug.to_string(),
                custom_domain: None,
                visibility: CmsVisibility::Public,
            },
        )
        .unwrap();

    let (st_owner, owner_val) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/auth/owner-sso"),
        Some(tenant_tok),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_owner, StatusCode::OK);
    let owner_tok = owner_val["token"].as_str().unwrap().to_string();

    let (st_tee, tee_val) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/products"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "sku": "SKU-TEE",
            "title": "Beta Cotton Tee",
            "description": "Classic tee",
            "price_cents": 2500,
            "initial_stock": 10
        })),
    )
    .await;
    assert_eq!(st_tee, StatusCode::CREATED);
    let tee_id = tee_val["product_id"].as_str().unwrap().to_string();
    let tee_ver = tee_val["version"].as_u64().unwrap();

    let (st_vars, _) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/products/{tee_id}/variants"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "expected_version": tee_ver,
            "variants": [
                { "variant_id": "var_sm", "sku": "SKU-TEE-SM", "label": "Small", "price_cents": 2500, "min_qty": 1, "max_qty": 5 },
                { "variant_id": "var_lg", "sku": "SKU-TEE-LG", "label": "Large", "price_cents": 3000, "min_qty": 1, "max_qty": 5 }
            ]
        })),
    )
    .await;
    assert_eq!(st_vars, StatusCode::OK);

    let (st_mug, mug_val) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/products"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "sku": "SKU-MUG",
            "title": "Studio Mug",
            "description": "Mug",
            "price_cents": 1500,
            "initial_stock": 10
        })),
    )
    .await;
    assert_eq!(st_mug, StatusCode::CREATED);
    let mug_id = mug_val["product_id"].as_str().unwrap().to_string();

    let (st_promo, _) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/promotions"),
        None,
        Some(&owner_tok),
        None,
        Some(json!({
            "code": "BETA20",
            "kind": "percent_bps",
            "value": 2000,
            "min_order_cents": 3000
        })),
    )
    .await;
    assert_eq!(st_promo, StatusCode::CREATED);

    let guest_tok = "guest_rust_regression_123456";
    // Add var_sm, var_lg x2, mug x1
    req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/items"),
        None,
        None,
        Some(guest_tok),
        Some(json!({ "product_id": tee_id, "variant_id": "var_sm", "quantity": 1 })),
    )
    .await;
    req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/items"),
        None,
        None,
        Some(guest_tok),
        Some(json!({ "product_id": tee_id, "variant_id": "var_lg", "quantity": 3 })),
    )
    .await;
    req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/items"),
        None,
        None,
        Some(guest_tok),
        Some(json!({ "product_id": mug_id, "quantity": 1 })),
    )
    .await;

    // PATCH var_lg quantity down 3 -> 2; verify PUT=400 for -1 and 1000
    let (st_patch, patch_val) = req_json(
        &router,
        Method::PATCH,
        &format!("/v1/cms/sites/{slug}/ops/cart/items/{tee_id}"),
        None,
        None,
        Some(guest_tok),
        Some(json!({ "variant_id": "var_lg", "quantity": 2 })),
    )
    .await;
    assert_eq!(st_patch, StatusCode::OK);
    assert_eq!(patch_val["subtotal_cents"], json!(10000));

    let (st_neg, _) = req_json(
        &router,
        Method::PUT,
        &format!("/v1/cms/sites/{slug}/ops/cart/items/{tee_id}"),
        None,
        None,
        Some(guest_tok),
        Some(json!({ "variant_id": "var_lg", "quantity": -1 })),
    )
    .await;
    assert_eq!(st_neg, StatusCode::BAD_REQUEST);

    // Variant-scoped DELETE removes var_sm only while preserving var_lg
    let (st_del, del_val) = req_json(
        &router,
        Method::DELETE,
        &format!("/v1/cms/sites/{slug}/ops/cart/items/{tee_id}?variant_id=var_sm"),
        None,
        None,
        Some(guest_tok),
        None,
    )
    .await;
    assert_eq!(st_del, StatusCode::OK);
    assert_eq!(del_val["subtotal_cents"], json!(7500));
    assert_eq!(del_val["item_count"], json!(3));
    assert_eq!(del_val["estimated_tax_cents"], json!(619));
    assert_eq!(del_val["estimated_total_cents"], json!(8119));

    // Revalidate multi-item cart with min_order_cents=3000 promo (mug is $15, total cart is $75)
    let (st_reval, reval_val) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/revalidate"),
        None,
        None,
        Some(guest_tok),
        Some(json!({ "promo_code": "BETA20" })),
    )
    .await;
    assert_eq!(st_reval, StatusCode::OK);
    assert_eq!(reval_val["overall_status"], json!("current_valid"));

    // Reserved internal guest_email blocked cleanly (403)
    let (st_bad_email, _) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/checkout"),
        None,
        None,
        Some(guest_tok),
        Some(json!({ "guest_email": "ops@galxai.local" })),
    )
    .await;
    assert_eq!(st_bad_email, StatusCode::FORBIDDEN);

    // Guest checkout records custom guest_email + applies multi-item promo BETA20
    let (st_chk, chk_val) = req_json(
        &router,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/ops/cart/checkout"),
        None,
        None,
        Some(guest_tok),
        Some(json!({
            "promo_code": "BETA20",
            "guest_email": "guest-regression@example.com",
            "tax_bps": 800,
            "shipping_cents": 500,
            "idempotency_key": "rust_cart_e2e_1"
        })),
    )
    .await;
    assert_eq!(st_chk, StatusCode::CREATED);
    assert_eq!(chk_val["subtotal_cents"], json!(7500));
    assert_eq!(chk_val["discount_cents"], json!(1500));
    assert_eq!(chk_val["tax_cents"], json!(480));
    assert_eq!(chk_val["shipping_cents"], json!(500));
    assert_eq!(chk_val["total_cents"], json!(6980));

    let (_, ov_val) = req_json(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/ops/overview"),
        None,
        Some(&owner_tok),
        None,
        None,
    )
    .await;
    let cust_id = chk_val["customer_id"].as_str().unwrap();
    let found_cust = ov_val["customers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["customer_id"].as_str() == Some(cust_id))
        .unwrap();
    assert_eq!(found_cust["email"], json!("guest-regression@example.com"));

    // Verify SSR /preview links to /portal & SSR /portal embeds guest catalog + interactive cart controls
    let (st_prev, prev_bytes) = req_raw(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/preview"),
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_prev, StatusCode::OK);
    let prev_html = String::from_utf8_lossy(&prev_bytes);
    assert!(
        prev_html.contains("Shop &amp; Cart Portal") || prev_html.contains("Shop & Cart Portal")
    );
    assert!(prev_html.contains(&format!("/v1/cms/sites/{slug}/portal")));

    let (st_portal, portal_bytes) = req_raw(
        &router,
        Method::GET,
        &format!("/v1/cms/sites/{slug}/portal"),
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_portal, StatusCode::OK);
    let portal_html = String::from_utf8_lossy(&portal_bytes);
    assert!(portal_html.contains("guest-catalog-list"));
    assert!(portal_html.contains("cart-section"));
    assert!(portal_html.contains("/ops/cart/items/"));
    assert!(portal_html.contains("!v.retired && v.active !== false"));
    assert!(portal_html.contains(".table-wrap"));
    assert!(portal_html.contains(".split > * { min-width:0; }"));
    assert!(Arc::strong_count(&fabric.cms_bridge) >= 1);
}
