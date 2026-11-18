// [LAYER: UI]
#![allow(dead_code)]
//! Shared test harness for Commission 19 multi-boundary isolation & fault-containment suites.

use std::collections::{BTreeSet, HashMap};

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

#[path = "env_guard.rs"]
mod env_guard;
pub use env_guard::InternalSecretGuard;

use galxai::domain::types::{
    Capability, CmsPageOverlay, ModelEvidence, ProviderKind, SelectionPolicy, WorkloadPool,
};
use galxai::execution::HeavensFabric;

pub struct TempDirGuard(pub std::path::PathBuf);
impl TempDirGuard {
    pub fn new(prefix: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("{prefix}_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn default_cms_page() -> CmsPageOverlay {
    CmsPageOverlay {
        slug: "home".to_string(),
        title: "Home".to_string(),
        badge: "C19".to_string(),
        summary: "Summary".to_string(),
        body: vec!["Hello".to_string()],
        sections: vec![],
        nav_placement: None,
        nav_group: None,
        translations: Default::default(),
        version: 1,
        sha256_hash: String::new(),
        updated_at: None,
    }
}

pub async fn send_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    extra_headers: &[(&str, &str)],
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        b = b.header("authorization", format!("Bearer {tok}"));
    }
    for (k, v) in extra_headers {
        b = b.header(*k, *v);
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
    let parsed = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, parsed)
}

pub async fn signup_tenant(
    app: &axum::Router,
    email: &str,
    workspace: &str,
) -> (String, String, String) {
    let (st, v) = send_json(
        app,
        Method::POST,
        "/v1/auth/signup",
        None,
        &[],
        Some(json!({
            "email": email,
            "display_name": workspace,
            "workspace_name": workspace,
            "password": "C19StrongPassword!99"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "signup failed: {v}");
    (
        v["tenant_id"].as_str().unwrap().to_string(),
        v["bearer_token"].as_str().unwrap().to_string(),
        v["account_id"].as_str().unwrap().to_string(),
    )
}

pub fn register_shard_pool(
    fabric: &HeavensFabric,
    tenant_id: &str,
    shard_id: &str,
    pool_id: &str,
    api_key: &str,
    max_concurrency: usize,
) {
    register_multi_shard_pool(
        fabric,
        tenant_id,
        &[(shard_id, api_key)],
        pool_id,
        max_concurrency,
        max_concurrency,
    );
}

pub fn register_multi_shard_pool(
    fabric: &HeavensFabric,
    tenant_id: &str,
    shards: &[(&str, &str)],
    pool_id: &str,
    per_shard_concurrency: usize,
    max_pool_concurrency: usize,
) {
    for (shard_id, api_key) in shards {
        fabric
            .shard_registry
            .register_shard(
                tenant_id,
                shard_id,
                ProviderKind::OpenAI,
                api_key,
                per_shard_concurrency,
                vec![ModelEvidence {
                    model_id: "gpt-4o".to_string(),
                    capabilities: [Capability::Reasoning, Capability::Streaming]
                        .into_iter()
                        .collect(),
                    verified_at: chrono::Utc::now(),
                    expires_at: None,
                }],
                HashMap::new(),
            )
            .unwrap();
    }
    fabric
        .router
        .register_pool(WorkloadPool {
            pool_id: pool_id.to_string(),
            tenant_id: tenant_id.to_string(),
            name: format!("Pool {pool_id}"),
            required_capabilities: BTreeSet::new(),
            supported_models: ["gpt-4o".to_string()].into_iter().collect(),
            shard_ids: shards.iter().map(|(s, _)| (*s).to_string()).collect(),
            policy: SelectionPolicy::LeastLoaded,
            max_pool_concurrency,
        })
        .unwrap();
}
