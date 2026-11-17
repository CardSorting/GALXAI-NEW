// [LAYER: UI]
use axum::{body::Body, http::Request, http::StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use galxai::api::build_router;
use galxai::build_default_fabric;
use galxai::build_production_fabric;
use galxai::domain::cms::{CmsAppRecord, CmsSyndicationFeed, PRESS_RUNTIME_PATH};
use galxai::domain::{AccountTierQuota, InferenceTierKind};

async fn send_json(
    app: axum::Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = token {
        builder = builder.header("authorization", format!("Bearer {tok}"));
    }
    let req = if let Some(b) = body {
        builder
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&b).unwrap()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };
    let resp = app.oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| json!({ "raw": String::from_utf8_lossy(&bytes) }))
    };
    (status, val)
}

#[tokio::test]
async fn test_cms_bridge_multitenant_create_micro_update_and_publish_to_press() {
    let fabric = build_default_fabric("test-master-secret");
    fabric
        .ledger
        .register_tenant_token("tenant_alpha", "tok_alpha");
    let app = build_router(fabric);

    // 1. Create a CMS app for tenant_alpha
    let (status, created) = send_json(
        app.clone(),
        "POST",
        "/v1/cms/apps",
        Some("tok_alpha"),
        Some(json!({
            "name": "Alpha Editorial",
            "description": "Tenant Alpha's React + TypeScript CMS",
            "model": "claude-3-7-sonnet",
            "files": [
                {
                    "path": "src/App.tsx",
                    "content": "export function App() { return <div>Alpha</div>; }",
                    "language": "tsx",
                    "read_only": false,
                    "layer": "react-client"
                }
            ],
            "pages": [
                {
                    "slug": "hello-world",
                    "title": "Hello Sovereign Press",
                    "badge": "Essay",
                    "summary": "First essay",
                    "body": ["HEAV3NS-PRESS stores this in CAS."]
                }
            ]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let record: CmsAppRecord = serde_json::from_value(created).unwrap();
    assert_eq!(record.tenant_id, "tenant_alpha");
    assert_eq!(record.runtime_manifest.runtime, "HEAV3NS-PRESS");
    assert_eq!(
        record.runtime_manifest.customization_engine,
        "HEAV3NS-MICRO"
    );
    assert!(record
        .files
        .iter()
        .any(|f| f.path == PRESS_RUNTIME_PATH && f.read_only));

    // 2. Apply HEAV3NS-MICRO update
    let (status, updated) = send_json(
        app.clone(),
        "POST",
        &format!("/v1/cms/apps/{}/micro", record.app_id),
        Some("tok_alpha"),
        Some(json!({
            "summary": "Updated via HEAV3NS-MICRO",
            "pages": [
                {
                    "slug": "hello-world",
                    "title": "Hello Sovereign Press (Updated)",
                    "badge": "Essay",
                    "summary": "Updated summary",
                    "body": ["Updated body via HEAV3NS-MICRO."]
                },
                {
                    "slug": "second-page",
                    "title": "Second Page",
                    "badge": "Update",
                    "summary": "Added page",
                    "body": ["New page without touching HEAV3NS-PRESS core."]
                }
            ]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let updated_rec: CmsAppRecord = serde_json::from_value(updated).unwrap();
    assert_eq!(updated_rec.micro_revision, 2);
    assert_eq!(updated_rec.pages.len(), 2);

    // 3. Publish exclusively to HEAV3NS-PRESS
    let (status, published) = send_json(
        app.clone(),
        "POST",
        &format!("/v1/cms/apps/{}/publish", record.app_id),
        Some("tok_alpha"),
        Some(json!({
            "publish_target": "heav3ns-press",
            "slug": "alpha-editorial",
            "visibility": "public"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let pub_rec: CmsAppRecord = serde_json::from_value(published).unwrap();
    let pub_state = pub_rec.published.expect("published state missing");
    assert!(pub_state.is_published);
    assert_eq!(pub_state.slug, "alpha-editorial");
    assert_eq!(pub_state.bundle_cas_hash.len(), 64);
    assert!(pub_rec.pages.iter().all(|p| p.sha256_hash.len() == 64));

    // 4. Public site & syndication feed work without auth
    let (status, site_val) = send_json(
        app.clone(),
        "GET",
        "/v1/cms/sites/alpha-editorial",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(site_val["name"], "Alpha Editorial");

    let (status, feed_val) = send_json(
        app.clone(),
        "GET",
        "/v1/cms/sites/alpha-editorial/feed.json",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let feed: CmsSyndicationFeed = serde_json::from_value(feed_val).unwrap();
    assert_eq!(feed.runtime, "HEAV3NS-PRESS");
    assert_eq!(feed.items.len(), 2);

    for (path, expected_substr) in [
        ("/v1/cms/sites/alpha-editorial/sitemap.xml", "<urlset"),
        ("/v1/cms/sites/alpha-editorial/robots.txt", "Sitemap:"),
        (
            "/v1/cms/sites/alpha-editorial/atom.xml",
            "<feed xmlns=\"http://www.w3.org/2005/Atom\">",
        ),
        (
            "/v1/cms/sites/alpha-editorial/rss.xml",
            "<rss version=\"2.0\">",
        ),
        (
            "/v1/cms/sites/alpha-editorial/llms.txt",
            "# Alpha Editorial",
        ),
        (
            "/v1/cms/sites/alpha-editorial/preview",
            "application/ld+json",
        ),
        (
            "/v1/cms/sites/alpha-editorial/pages/hello-world",
            "class=\"breadcrumbs\"",
        ),
    ] {
        let (st, raw_val) = send_json(app.clone(), "GET", path, None, None).await;
        assert_eq!(st, StatusCode::OK, "Expected 200 for {path}");
        assert!(
            raw_val["raw"]
                .as_str()
                .unwrap_or("")
                .contains(expected_substr),
            "Missing {expected_substr} in {path}"
        );
    }

    let (missing_st, missing_val) = send_json(
        app,
        "GET",
        "/v1/cms/sites/alpha-editorial/pages/does-not-exist",
        None,
        None,
    )
    .await;
    assert_eq!(missing_st, StatusCode::NOT_FOUND);
    assert!(missing_val["raw"]
        .as_str()
        .unwrap_or("")
        .contains("Route Not Found"));
}

#[tokio::test]
async fn test_cms_bridge_enforces_press_core_immutability_and_path_safety() {
    let fabric = build_default_fabric("test-master-secret");
    fabric
        .ledger
        .register_tenant_token("tenant_alpha", "tok_alpha");
    let app = build_router(fabric);

    let (status, created) = send_json(
        app.clone(),
        "POST",
        "/v1/cms/apps",
        Some("tok_alpha"),
        Some(json!({
            "name": "Immutable Core Check",
            "description": "Test",
            "model": "gpt-4o"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let app_id = created["app_id"].as_str().unwrap();

    // Attempt to tamper with press.runtime.json via HEAV3NS-MICRO -> must be rejected
    let (status, err_val) = send_json(
        app.clone(),
        "POST",
        &format!("/v1/cms/apps/{app_id}/micro"),
        Some("tok_alpha"),
        Some(json!({
            "files": [
                {
                    "path": "press.runtime.json",
                    "content": "{\"runtime\":\"TAMPERED\"}",
                    "language": "json",
                    "read_only": false,
                    "layer": "press-core"
                }
            ]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(err_val["error"]["message"]
        .as_str()
        .unwrap()
        .contains("immutable"));

    // Path traversal attempt -> must be rejected
    let (status, _) = send_json(
        app,
        "POST",
        &format!("/v1/cms/apps/{app_id}/micro"),
        Some("tok_alpha"),
        Some(json!({
            "files": [
                {
                    "path": "../../etc/passwd",
                    "content": "nope",
                    "language": "tsx"
                }
            ]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_cms_bridge_prevents_cross_tenant_access_and_slug_hijacking() {
    let fabric = build_default_fabric("test-master-secret");
    fabric.ledger.register_tenant_token("tenant_a", "tok_a");
    fabric.ledger.register_tenant_token("tenant_b", "tok_b");
    let app = build_router(fabric);

    // Tenant A creates and publishes "shared-blog"
    let (_, created_a) = send_json(
        app.clone(),
        "POST",
        "/v1/cms/apps",
        Some("tok_a"),
        Some(json!({
            "name": "Tenant A Blog",
            "description": "A",
            "model": "gpt-4o",
            "pages": [{ "slug": "intro", "title": "Intro", "badge": "New", "summary": "Hi", "body": ["Body"] }]
        })),
    )
    .await;
    let id_a = created_a["app_id"].as_str().unwrap();

    let (status, _) = send_json(
        app.clone(),
        "POST",
        &format!("/v1/cms/apps/{id_a}/publish"),
        Some("tok_a"),
        Some(json!({ "slug": "shared-blog", "visibility": "workspace" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Tenant B cannot read or mutate Tenant A's app
    let (status, _) = send_json(
        app.clone(),
        "GET",
        &format!("/v1/cms/apps/{id_a}"),
        Some("tok_b"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = send_json(
        app.clone(),
        "POST",
        &format!("/v1/cms/apps/{id_a}/micro"),
        Some("tok_b"),
        Some(json!({ "summary": "hijack" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Workspace-scoped site rejects unauthenticated and cross-tenant viewers, allows same-tenant
    let (status, _) = send_json(app.clone(), "GET", "/v1/cms/sites/shared-blog", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = send_json(
        app.clone(),
        "GET",
        "/v1/cms/sites/shared-blog",
        Some("tok_b"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = send_json(
        app.clone(),
        "GET",
        "/v1/cms/sites/shared-blog",
        Some("tok_a"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Tenant B cannot hijack "shared-blog" slug
    let (_, created_b) = send_json(
        app.clone(),
        "POST",
        "/v1/cms/apps",
        Some("tok_b"),
        Some(json!({
            "name": "Tenant B Blog",
            "description": "B",
            "model": "gpt-4o",
            "pages": [{ "slug": "b-intro", "title": "B Intro", "badge": "New", "summary": "Hi", "body": ["Body"] }]
        })),
    )
    .await;
    let id_b = created_b["app_id"].as_str().unwrap();

    let (status, err) = send_json(
        app,
        "POST",
        &format!("/v1/cms/apps/{id_b}/publish"),
        Some("tok_b"),
        Some(json!({ "slug": "shared-blog", "visibility": "public" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(err["error"]["message"]
        .as_str()
        .unwrap()
        .contains("already claimed"));
}

#[tokio::test]
async fn test_cms_bridge_redacts_secrets_and_enforces_tier_quotas() {
    let fabric = build_default_fabric("test-master-secret");
    fabric
        .ledger
        .register_tenant_token("tenant_free", "tok_free");
    fabric.ledger.set_tenant_tier(AccountTierQuota {
        tenant_id: "tenant_free".to_string(),
        account_id: None,
        tier: InferenceTierKind::Free,
        custom_max_shards: None,
        custom_daily_run_limit: None,
        custom_daily_token_limit: None,
    });
    let app = build_router(fabric);

    // Secret in React+TS client file must be redacted by HEAV3NS-MICRO DeterministicSecretRedactor
    let (status, created) = send_json(
        app.clone(),
        "POST",
        "/v1/cms/apps",
        Some("tok_free"),
        Some(json!({
            "name": "Secret Check",
            "description": "Test",
            "model": "gpt-4o",
            "files": [{
                "path": "src/App.tsx",
                "content": "const key = \"sk-proj-1234567890abcdefghijklmnop\";",
                "language": "tsx"
            }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let files = created["files"].as_array().unwrap();
    let app_tsx = files.iter().find(|f| f["path"] == "src/App.tsx").unwrap();
    assert!(!app_tsx["content"].as_str().unwrap().contains("1234567890"));

    // Free tier allows 5 CMS apps; 6th must hit QuotaExceeded (429 / 400 depending on map_error)
    for i in 2..=5 {
        let (st, _) = send_json(
            app.clone(),
            "POST",
            "/v1/cms/apps",
            Some("tok_free"),
            Some(json!({ "name": format!("App {i}"), "description": "d", "model": "gpt-4o" })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
    }
    let (st6, _) = send_json(
        app,
        "POST",
        "/v1/cms/apps",
        Some("tok_free"),
        Some(json!({ "name": "App 6", "description": "d", "model": "gpt-4o" })),
    )
    .await;
    assert_eq!(st6, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn test_cms_bridge_cold_restart_persistence_and_deletion_tombstones() {
    let dir = std::env::temp_dir().join(format!("galxai_cms_restart_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();

    let app_id: String;
    {
        let fabric = build_production_fabric("secret", Some(&dir), true).unwrap();
        fabric
            .ledger
            .register_tenant_token("tenant_persist", "tok_persist");
        let router = build_router(fabric);

        let (st, created) = send_json(
            router.clone(),
            "POST",
            "/v1/cms/apps",
            Some("tok_persist"),
            Some(json!({
                "name": "Durable Press",
                "description": "Survives restart",
                "model": "claude-3-7-sonnet",
                "pages": [{ "slug": "home", "title": "Home", "badge": "Live", "summary": "S", "body": ["Durable"] }]
            })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        app_id = created["app_id"].as_str().unwrap().to_string();

        let (st, _) = send_json(
            router,
            "POST",
            &format!("/v1/cms/apps/{app_id}/publish"),
            Some("tok_persist"),
            Some(json!({ "slug": "durable-press", "visibility": "public" })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }

    // Cold restart with fresh HeavensFabric pointing at the same data_dir
    {
        let fabric2 = build_production_fabric("secret", Some(&dir), true).unwrap();
        fabric2
            .ledger
            .register_tenant_token("tenant_persist", "tok_persist");
        let router2 = build_router(fabric2);

        let (st, list_val) = send_json(
            router2.clone(),
            "GET",
            "/v1/cms/apps",
            Some("tok_persist"),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(list_val.as_array().unwrap().len(), 1);

        let (st, site_val) = send_json(
            router2.clone(),
            "GET",
            "/v1/cms/sites/durable-press",
            None,
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(site_val["app_id"], app_id);

        // Delete app -> must not resurrect on a third restart
        let (st, _) = send_json(
            router2,
            "DELETE",
            &format!("/v1/cms/apps/{app_id}"),
            Some("tok_persist"),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::NO_CONTENT);
    }

    {
        let fabric3 = build_production_fabric("secret", Some(&dir), true).unwrap();
        fabric3
            .ledger
            .register_tenant_token("tenant_persist", "tok_persist");
        let router3 = build_router(fabric3);

        let (st, list_val) = send_json(
            router3.clone(),
            "GET",
            "/v1/cms/apps",
            Some("tok_persist"),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(list_val.as_array().unwrap().len(), 0);

        let (st, _) = send_json(router3, "GET", "/v1/cms/sites/durable-press", None, None).await;
        assert_eq!(st, StatusCode::NOT_FOUND);
    }

    let _ = std::fs::remove_dir_all(&dir);
}
