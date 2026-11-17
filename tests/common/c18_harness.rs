// [LAYER: UI]
#![allow(dead_code)]
//! Commission 18 Adversarial Product Domain Integrity Scenarios (Scenarios A–L):
//! A. Product rename + slug change + HTTP 301 redirect + collision conflict
//! B. Concurrent draft version conflict (409), draft/publish isolation & rollback
//! C. Variant/SKU change & retirement invalidates cart before checkout
//! D. Promotion expiration & redemption exhaustion block stale cart checkout
//! E. Concurrent checkout race for last unit (zero oversell)
//! F. Relationship & recommendation filtering (unverified/retired/incompatible excluded + provenance)
//! G. Authoritative search & checkout visibility guard after unpublish
//! H. Multi-storefront/market pricing, currency, visibility & configuration rules
//! I. Resumable staged import recovery + zero duplicates + field_owners preservation
//! J. Historical order line snapshot immutability across post-order catalog changes
//! K. Deterministic projection rebuild & reconcile idempotency across restart
//! L. Adversarial stored XSS (`<script>`, `onerror=`) & unsafe media URL rejection/quarantine

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use galxai::api::build_router;
use galxai::build_production_fabric;
use galxai::domain::types::{
    CmsPageOverlay, CmsPublishTarget, CmsVisibility, CreateCmsAppRequest, PublishCmsRequest,
};

pub struct TempDirCleanup(pub std::path::PathBuf);
impl Drop for TempDirCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub async fn send_json_raw(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    portal_tok: Option<&str>,
    cart_tok: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Option<String>, Value) {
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
    let location = resp
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, location, val)
}

pub async fn send_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    portal_tok: Option<&str>,
    cart_tok: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let (st, _loc, val) = send_json_raw(app, method, uri, bearer, portal_tok, cart_tok, body).await;
    (st, val)
}

pub fn setup_store(
    data_dir: &std::path::Path,
    init: bool,
) -> (galxai::execution::HeavensFabric, axum::Router) {
    let fabric = build_production_fabric("c18-master-secret", Some(data_dir), true).unwrap();
    fabric.ledger.register_tenant_token("tenant_c18", "tok_c18");
    if init {
        let app = fabric
            .cms_bridge
            .create_app(
                "tenant_c18",
                CreateCmsAppRequest {
                    app_id: Some("app_c18".to_string()),
                    name: "C18 Catalog Integrity Store".to_string(),
                    description: "Commission 18 storefront".to_string(),
                    model: "claude-sonnet-4-5".to_string(),
                    pool_id: None,
                    files: vec![],
                    pages: vec![CmsPageOverlay {
                        slug: "home".to_string(),
                        title: "Home".to_string(),
                        badge: "Catalog".to_string(),
                        summary: "Domain Integrity Store".to_string(),
                        body: vec!["Authoritative Commerce".to_string()],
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
                "tenant_c18",
                &app.app_id,
                PublishCmsRequest {
                    publish_target: CmsPublishTarget::Heav3nsPress,
                    slug: "c18-store".to_string(),
                    visibility: CmsVisibility::Public,
                    custom_domain: None,
                },
            )
            .unwrap();
    }
    let router = build_router(fabric.clone());
    (fabric, router)
}
