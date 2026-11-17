// [LAYER: UI]
//! End-to-end integration tests for GALXAI self-service platform sign-up,
//! login, logout, scoped RBAC token issuance/revocation, permission enforcement,
//! audit recording, cross-tenant isolation, and cold-restart persistence.

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use galxai::api::build_router;
use galxai::build_production_fabric;

struct TempDirCleanup(std::path::PathBuf);

impl Drop for TempDirCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn new_temp_dir(prefix: &str) -> TempDirCleanup {
    let dir = std::env::temp_dir().join(format!("{prefix}_{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).unwrap();
    TempDirCleanup(dir)
}

async fn send_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header("authorization", format!("Bearer {tok}"));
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

async fn send_bytes(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    raw_body: &'static [u8],
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header("authorization", format!("Bearer {tok}"));
    }
    let req = builder.body(Body::from(raw_body)).unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

#[tokio::test]
async fn platform_signup_login_validation_rbac_tokens_and_audit() {
    let dir = new_temp_dir("galxai_auth_rbac");
    let fabric = build_production_fabric("auth-journey-secret-01", Some(&dir.0), true).unwrap();
    let app = build_router(fabric);

    // Unauthenticated access to protected routes must fail cleanly.
    let (st, _) = send_json(&app, Method::GET, "/v1/auth/me", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, _) = send_json(&app, Method::GET, "/v1/shards", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // Invalid signup inputs must be rejected with 400.
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/v1/auth/signup",
        None,
        Some(json!({
            "email": "not-an-email",
            "display_name": "Alice",
            "password": "Password123!"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, _) = send_json(
        &app,
        Method::POST,
        "/v1/auth/signup",
        None,
        Some(json!({
            "email": "alice@galx.example",
            "display_name": "Alice",
            "password": "short"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Valid self-service signup creates account + tenant + owner session token.
    let (st, signup) = send_json(
        &app,
        Method::POST,
        "/v1/auth/signup",
        None,
        Some(json!({
            "email": "Alice.Owner@GALX.Example",
            "display_name": "Alice Owner",
            "password": "StrongPassword!99",
            "workspace_name": "Alice Inference Lab",
            "plan_tier": "pro"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "signup failed: {signup}");
    let owner_token = signup["bearer_token"].as_str().unwrap().to_string();
    let owner_tenant_id = signup["tenant_id"].as_str().unwrap().to_string();
    assert_eq!(signup["email"], "alice.owner@galx.example");
    assert_eq!(signup["role_id"], "tenant_owner");
    assert_eq!(signup["plan_tier"], "pro");
    assert!(owner_token.starts_with("gx_tok_"));

    // Duplicate email signup must return 409 Conflict.
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/v1/auth/signup",
        None,
        Some(json!({
            "email": "alice.owner@galx.example",
            "display_name": "Alice Clone",
            "password": "StrongPassword!99"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Wrong password & unknown email must return 401.
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/v1/auth/login",
        None,
        Some(json!({
            "email": "alice.owner@galx.example",
            "password": "WrongPassword!00"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    let (st, _) = send_json(
        &app,
        Method::POST,
        "/v1/auth/login",
        None,
        Some(json!({
            "email": "nobody@galx.example",
            "password": "StrongPassword!99"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // Valid login returns a fresh working session token.
    let (st, login) = send_json(
        &app,
        Method::POST,
        "/v1/auth/login",
        None,
        Some(json!({
            "email": "alice.owner@galx.example",
            "password": "StrongPassword!99"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "login failed: {login}");
    let login_token = login["bearer_token"].as_str().unwrap().to_string();
    assert_eq!(login["tenant_id"], owner_tenant_id);

    // /v1/auth/me and /v1/auth/roles work for authenticated owner.
    let (st, me) = send_json(&app, Method::GET, "/v1/auth/me", Some(&login_token), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(me["tenant_id"], owner_tenant_id);
    assert_eq!(me["role_id"], "tenant_owner");

    let (st, roles) = send_json(
        &app,
        Method::GET,
        "/v1/auth/roles",
        Some(&login_token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let role_ids: Vec<&str> = roles
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| r["role_id"].as_str())
        .collect();
    for expected in [
        "tenant_owner",
        "security_admin",
        "platform_operator",
        "inference_developer",
        "auditor_readonly",
        "service_worker",
    ] {
        assert!(role_ids.contains(&expected), "missing role {expected}");
    }

    // Issue scoped tokens for each distinct RBAC persona.
    let mut issued = std::collections::HashMap::new();
    for role in [
        "inference_developer",
        "platform_operator",
        "security_admin",
        "auditor_readonly",
        "service_worker",
    ] {
        let (st, tok) = send_json(
            &app,
            Method::POST,
            "/v1/auth/tokens",
            Some(&owner_token),
            Some(json!({
                "label": format!("ci-{role}"),
                "role_id": role,
                "expires_in_hours": 24
            })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "failed issuing {role}: {tok}");
        issued.insert(
            role,
            (
                tok["token_id"].as_str().unwrap().to_string(),
                tok["bearer_token"].as_str().unwrap().to_string(),
            ),
        );
    }

    let (_, dev_tok) = &issued["inference_developer"];
    let (_, op_tok) = &issued["platform_operator"];
    let (_, sec_tok) = &issued["security_admin"];
    let (_, aud_tok) = &issued["auditor_readonly"];
    let (_, svc_tok) = &issued["service_worker"];

    // inference_developer: can read runs & write CAS, denied shards & audit.
    let (st, _) = send_json(&app, Method::GET, "/v1/runs", Some(dev_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    let (st, cas_put) =
        send_bytes(&app, Method::POST, "/v1/cas", Some(dev_tok), b"hello-cas").await;
    assert_eq!(st, StatusCode::CREATED, "dev cas write failed: {cas_put}");
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/v1/shards",
        Some(dev_tok),
        Some(json!({
            "shard_id": "shard-dev-denied",
            "provider": "openai",
            "api_key": "sk-dev-test"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let (st, _) = send_json(&app, Method::GET, "/v1/auth/audit", Some(dev_tok), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // platform_operator: can register shards & pools, denied IAM token endpoints.
    let (st, shard_res) = send_json(
        &app,
        Method::POST,
        "/v1/shards",
        Some(op_tok),
        Some(json!({
            "shard_id": "shard-op-01",
            "provider": "openai",
            "api_key": "sk-op-test",
            "max_concurrency": 4
        })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::CREATED,
        "operator shard failed: {shard_res}"
    );
    let (st, pool_res) = send_json(
        &app,
        Method::POST,
        "/v1/pools",
        Some(op_tok),
        Some(json!({
            "pool_id": "pool-op-01",
            "name": "Operator Pool",
            "shard_ids": ["shard-op-01"]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "operator pool failed: {pool_res}");
    let (st, _) = send_json(&app, Method::GET, "/v1/auth/tokens", Some(op_tok), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // security_admin: can list tokens & audit logs, cannot escalate to tenant_owner or create shards.
    let (st, _) = send_json(&app, Method::GET, "/v1/auth/tokens", Some(sec_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/v1/auth/tokens",
        Some(sec_tok),
        Some(json!({
            "label": "escalate-owner",
            "role_id": "tenant_owner"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/v1/shards",
        Some(sec_tok),
        Some(json!({
            "shard_id": "shard-sec-denied",
            "provider": "openai",
            "api_key": "sk-sec"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // auditor_readonly: can inspect shards & audit logs, denied any mutating calls.
    let (st, _) = send_json(&app, Method::GET, "/v1/shards", Some(aud_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    let (st, audit) = send_json(&app, Method::GET, "/v1/auth/audit", Some(aud_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        audit
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["outcome"] == "denied"),
        "expected denied RBAC attempt in audit log: {audit}"
    );
    let (st, _) = send_bytes(&app, Method::POST, "/v1/cas", Some(aud_tok), b"denied").await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // service_worker: can read runs, denied shards & CAS writes.
    let (st, _) = send_json(&app, Method::GET, "/v1/runs", Some(svc_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = send_json(&app, Method::GET, "/v1/shards", Some(svc_tok), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Token revocation & session logout immediately invalidate tokens.
    let (dev_id, _) = &issued["inference_developer"];
    let (st, rev) = send_json(
        &app,
        Method::POST,
        "/v1/auth/tokens/revoke",
        Some(sec_tok),
        Some(json!({ "token_id": dev_id })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "revoke failed: {rev}");
    let (st, _) = send_json(&app, Method::GET, "/v1/runs", Some(dev_tok), None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    let (st, _) = send_json(
        &app,
        Method::POST,
        "/v1/auth/logout",
        Some(&login_token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let (st, _) = send_json(&app, Method::GET, "/v1/auth/me", Some(&login_token), None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn cross_tenant_isolation_and_cold_restart_auth_persistence() {
    let dir = new_temp_dir("galxai_auth_persist");

    let (a_token, a_app_id, a_cas_hash, b_token, op_token_id, op_token, rev_token) = {
        let fabric = build_production_fabric("persist-secret-01", Some(&dir.0), true).unwrap();
        let app = build_router(fabric);

        let (st, a_signup) = send_json(
            &app,
            Method::POST,
            "/v1/auth/signup",
            None,
            Some(json!({
                "email": "tenant-a@galx.example",
                "display_name": "Tenant A Owner",
                "password": "TenantAPassword!1",
                "workspace_name": "Alpha Studio"
            })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        let a_token = a_signup["bearer_token"].as_str().unwrap().to_string();

        let (st, b_signup) = send_json(
            &app,
            Method::POST,
            "/v1/auth/signup",
            None,
            Some(json!({
                "email": "tenant-b@galx.example",
                "display_name": "Tenant B Owner",
                "password": "TenantBPassword!2",
                "workspace_name": "Beta Studio"
            })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        let b_token = b_signup["bearer_token"].as_str().unwrap().to_string();

        // Tenant A populates shard, pool, CAS blob, and CMS app.
        let (st, _) = send_json(
            &app,
            Method::POST,
            "/v1/shards",
            Some(&a_token),
            Some(json!({
                "shard_id": "alpha-shard-1",
                "provider": "openai",
                "api_key": "sk-alpha"
            })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);

        let (st, cas_a) = send_bytes(
            &app,
            Method::POST,
            "/v1/cas",
            Some(&a_token),
            b"tenant-a-secret-blob",
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        let a_cas_hash = cas_a["hash"].as_str().unwrap().to_string();

        let (st, cms_a) = send_json(
            &app,
            Method::POST,
            "/v1/cms/apps",
            Some(&a_token),
            Some(json!({
                "name": "Alpha Flagship Store",
                "description": "Tenant A storefront",
                "model": "gpt-4o-mini",
                "pages": [{
                    "slug": "home",
                    "title": "Home",
                    "badge": "Store",
                    "summary": "Alpha Storefront",
                    "body": ["Welcome to Alpha"]
                }]
            })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "cms create failed: {cms_a}");
        let a_app_id = cms_a["app_id"].as_str().unwrap().to_string();

        // Publish Tenant A site & create a visitor chat message.
        let (st, pub_res) = send_json(
            &app,
            Method::POST,
            &format!("/v1/cms/apps/{a_app_id}/publish"),
            Some(&a_token),
            Some(json!({
                "publish_target": "heav3ns-press",
                "slug": "alpha-store-iso",
                "visibility": "public"
            })),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "publish failed: {pub_res}");

        let (st, chat_msg) = send_json(
            &app,
            Method::POST,
            "/v1/cms/sites/alpha-store-iso/chat/messages",
            None,
            Some(json!({
                "sender_name": "Guest",
                "body": "Hello Alpha team"
            })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "visitor chat failed: {chat_msg}");

        // Tenant B cannot see Tenant A's shards, CAS blobs, CMS apps, or inbox threads.
        let (st, b_shards) = send_json(&app, Method::GET, "/v1/shards", Some(&b_token), None).await;
        assert_eq!(st, StatusCode::OK);
        assert!(b_shards.as_array().unwrap().is_empty());

        let (st, _) = send_json(
            &app,
            Method::GET,
            &format!("/v1/cas/{a_cas_hash}"),
            Some(&b_token),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND);

        let (st, b_apps) = send_json(&app, Method::GET, "/v1/cms/apps", Some(&b_token), None).await;
        assert_eq!(st, StatusCode::OK);
        assert!(b_apps.as_array().unwrap().is_empty());

        let (st, _) = send_json(
            &app,
            Method::GET,
            &format!("/v1/cms/apps/{a_app_id}"),
            Some(&b_token),
            None,
        )
        .await;
        assert!(
            matches!(st, StatusCode::FORBIDDEN | StatusCode::NOT_FOUND),
            "unexpected status for cross-tenant CMS app get: {st}"
        );

        let (st, _) = send_json(
            &app,
            Method::GET,
            &format!("/v1/cms/apps/{a_app_id}/chat/threads"),
            Some(&b_token),
            None,
        )
        .await;
        assert!(
            matches!(st, StatusCode::FORBIDDEN | StatusCode::NOT_FOUND),
            "unexpected status for cross-tenant chat threads: {st}"
        );

        // Mint an active operator token and a second revoked token for cold-restart checks.
        let (st, op_res) = send_json(
            &app,
            Method::POST,
            "/v1/auth/tokens",
            Some(&a_token),
            Some(json!({ "label": "persist-op", "role_id": "platform_operator" })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        let op_token_id = op_res["token_id"].as_str().unwrap().to_string();
        let op_token = op_res["bearer_token"].as_str().unwrap().to_string();

        let (st, rev_res) = send_json(
            &app,
            Method::POST,
            "/v1/auth/tokens",
            Some(&a_token),
            Some(json!({ "label": "persist-revoked", "role_id": "service_worker" })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        let rev_id = rev_res["token_id"].as_str().unwrap().to_string();
        let rev_token = rev_res["bearer_token"].as_str().unwrap().to_string();

        let (st, _) = send_json(
            &app,
            Method::POST,
            "/v1/auth/tokens/revoke",
            Some(&a_token),
            Some(json!({ "token_id": rev_id })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);

        (
            a_token,
            a_app_id,
            a_cas_hash,
            b_token,
            op_token_id,
            op_token,
            rev_token,
        )
    };

    // Cold restart on the exact same data_dir with a fresh HeavensFabric + Router.
    let fabric2 = build_production_fabric("persist-secret-01", Some(&dir.0), true).unwrap();
    let app2 = build_router(fabric2);

    // Owner token, operator scoped token, CAS blob, CMS app, and password login survive restart.
    let (st, me2) = send_json(&app2, Method::GET, "/v1/auth/me", Some(&a_token), None).await;
    assert_eq!(
        st,
        StatusCode::OK,
        "owner token failed after restart: {me2}"
    );
    let (st, op_me) = send_json(&app2, Method::GET, "/v1/auth/me", Some(&op_token), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(op_me["token_id"], op_token_id);

    // Revoked token remains revoked across restart.
    let (st, _) = send_json(&app2, Method::GET, "/v1/runs", Some(&rev_token), None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // Fresh password login still works after restart.
    let (st, relogin) = send_json(
        &app2,
        Method::POST,
        "/v1/auth/login",
        None,
        Some(json!({
            "email": "tenant-a@galx.example",
            "password": "TenantAPassword!1"
        })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::OK,
        "relogin failed after restart: {relogin}"
    );

    // Tenant A data survives and stays isolated from Tenant B after restart.
    let (st, cas_after) = send_json(
        &app2,
        Method::GET,
        &format!("/v1/cas/{a_cas_hash}"),
        Some(&a_token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let _ = cas_after;

    let (st, app_after) = send_json(
        &app2,
        Method::GET,
        &format!("/v1/cms/apps/{a_app_id}"),
        Some(&a_token),
        None,
    )
    .await;
    assert_eq!(
        st,
        StatusCode::OK,
        "CMS app missing after restart: {app_after}"
    );

    let (st, b_shards_after) =
        send_json(&app2, Method::GET, "/v1/shards", Some(&b_token), None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(b_shards_after.as_array().unwrap().is_empty());
}
