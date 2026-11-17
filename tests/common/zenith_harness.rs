// [LAYER: UI]
#![allow(dead_code)]
//! Zenith Commission regression, concurrency stress, security hardening, and performance benchmarks.

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::path::PathBuf;
use tower::ServiceExt;
use uuid::Uuid;

use galxai::{build_default_fabric, build_router};

pub struct TempDirGuard(pub PathBuf);

impl TempDirGuard {
    pub fn new(prefix: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("{prefix}_{}", Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub async fn send_req(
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

pub async fn setup_site(slug: &str) -> (axum::Router, String) {
    let fabric = build_default_fabric("zenith-hardening-secret");
    fabric.ledger.register_tenant_token("tenant_Z", "tok_Z");
    let app = build_router(fabric);
    let (_, created) = send_req(
        &app,
        Method::POST,
        "/v1/cms/apps",
        Some("tok_Z"),
        Some(json!({
            "name": "Zenith Hardened Store",
            "description": "Zenith verification storefront",
            "model": "claude-sonnet-4-5",
            "files": [],
            "pages": [{
                "slug": "home",
                "title": "Home",
                "badge": "v1",
                "summary": "Home",
                "body": ["Welcome"]
            }]
        })),
    )
    .await;
    let app_id = created["app_id"].as_str().unwrap().to_string();
    let (pub_st, _) = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/apps/{app_id}/publish"),
        Some("tok_Z"),
        Some(json!({ "publish_target": "heav3ns-press", "slug": slug, "visibility": "public" })),
    )
    .await;
    assert_eq!(pub_st, StatusCode::OK);
    let (sso_st, owner) = send_req(
        &app,
        Method::POST,
        &format!("/v1/cms/sites/{slug}/auth/owner-sso"),
        Some("tok_Z"),
        None,
    )
    .await;
    assert_eq!(sso_st, StatusCode::OK);
    (app, owner["token"].as_str().unwrap().to_string())
}
