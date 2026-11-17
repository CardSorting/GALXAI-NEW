// [LAYER: UI]
#![allow(dead_code)]
//! Shared test setup and HTTP harness for Commission 17 adversarial integration tests.

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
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

pub async fn send_json(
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
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

pub fn setup_published_app(
    data_dir: &std::path::Path,
    site_slug: &str,
) -> (galxai::execution::HeavensFabric, axum::Router) {
    let fabric = build_production_fabric("c17-master-secret", Some(data_dir), true).unwrap();
    fabric.ledger.register_tenant_token("tenant_c17", "tok_c17");
    let app = fabric
        .cms_bridge
        .create_app(
            "tenant_c17",
            CreateCmsAppRequest {
                app_id: Some(format!("app_{}", site_slug.replace('-', "_"))),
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
                slug: site_slug.to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
            },
        )
        .unwrap();
    let router = build_router(fabric.clone());
    (fabric, router)
}
