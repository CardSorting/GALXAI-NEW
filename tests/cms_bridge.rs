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

#[tokio::test]
async fn test_cms_link_in_bio_and_zero_maintenance_analytics() {
    let dir = std::env::temp_dir().join(format!("galxai_cms_bio_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();

    let fabric = build_production_fabric("secret", Some(&dir), true).unwrap();
    fabric.ledger.register_tenant_token("tenant_bio", "tok_bio");
    let router = build_router(fabric);

    let (st, created) = send_json(
        router.clone(),
        "POST",
        "/v1/cms/apps",
        Some("tok_bio"),
        Some(json!({
            "name": "Creator Studio",
            "description": "Zero-maintenance creator hub",
            "model": "gpt-4o",
            "pages": [{
                "slug": "bio",
                "title": "Link in Bio",
                "badge": "Link in Bio",
                "summary": "Official accounts and links.",
                "body": ["Welcome to my bio."],
                "sections": [{
                    "id": "sec-links-1",
                    "type": "links",
                    "heading": "Creator Studio",
                    "handle": "@creatorstudio",
                    "bio": "Building open tools.",
                    "items": [
                        {
                            "id": "instagram",
                            "platform": "instagram",
                            "label": "Instagram · @creatorstudio",
                            "handle": "@creatorstudio",
                            "href": "https://instagram.com/creatorstudio"
                        },
                        {
                            "id": "bad-xss",
                            "platform": "website",
                            "label": "Blocked",
                            "href": "javascript:alert(1)"
                        }
                    ]
                }]
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let app_id = created["app_id"].as_str().unwrap().to_string();

    let (pub_st, _) = send_json(
        router.clone(),
        "POST",
        &format!("/v1/cms/apps/{app_id}/publish"),
        Some("tok_bio"),
        Some(json!({ "slug": "creator-bio", "visibility": "public" })),
    )
    .await;
    assert_eq!(pub_st, StatusCode::OK);

    // 1. Visit Link-in-Bio page via QR scan (?via=qr)
    let bio_res = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method("GET")
                .uri("/v1/cms/sites/creator-bio/bio?via=qr")
                .header("user-agent", "TestBrowser/1.0")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bio_res.status(), StatusCode::OK);
    let bio_bytes = axum::body::to_bytes(bio_res.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let bio_html = String::from_utf8(bio_bytes.to_vec()).unwrap();
    assert!(bio_html.contains("Creator Studio"));
    assert!(bio_html.contains("@creatorstudio"));
    assert!(bio_html.contains("/v1/cms/sites/creator-bio/go/instagram"));
    assert!(!bio_html.contains("javascript:alert(1)"));

    // 2. Visit site preview overview with another visitor UA
    let prev_res = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method("GET")
                .uri("/v1/cms/sites/creator-bio/preview")
                .header("user-agent", "SecondVisitor/2.0")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prev_res.status(), StatusCode::OK);

    // 3. Valid outbound click redirect via NFC tap (?via=nfc) records click and issues 302
    let go_res = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method("GET")
                .uri("/v1/cms/sites/creator-bio/go/instagram?via=nfc")
                .header("user-agent", "TestBrowser/1.0")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(go_res.status(), StatusCode::FOUND);
    assert_eq!(
        go_res
            .headers()
            .get("cache-control")
            .unwrap()
            .to_str()
            .unwrap(),
        "no-store"
    );
    assert_eq!(
        go_res.headers().get("location").unwrap().to_str().unwrap(),
        "https://instagram.com/creatorstudio"
    );

    // Unknown or blocked link_id must 404 (no open redirect)
    let bad_go_res = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method("GET")
                .uri("/v1/cms/sites/creator-bio/go/bad-xss")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_go_res.status(), StatusCode::NOT_FOUND);

    // 4. Separate JSON Analytics endpoint & SSR Admin Dashboard
    let (an_st, analytics_json) = send_json(
        router.clone(),
        "GET",
        &format!("/v1/cms/apps/{app_id}/analytics"),
        Some("tok_bio"),
        None,
    )
    .await;
    assert_eq!(an_st, StatusCode::OK);
    assert_eq!(analytics_json["total_visits"].as_u64().unwrap(), 2);
    assert_eq!(analytics_json["unique_visitors"].as_u64().unwrap(), 2);
    assert_eq!(analytics_json["bio_visits"].as_u64().unwrap(), 1);
    assert_eq!(analytics_json["total_link_clicks"].as_u64().unwrap(), 1);
    assert_eq!(
        analytics_json["link_clicks"]["instagram"].as_u64().unwrap(),
        1
    );
    assert_eq!(analytics_json["channel_counts"]["qr"].as_u64().unwrap(), 1);
    assert_eq!(analytics_json["channel_counts"]["nfc"].as_u64().unwrap(), 1);
    assert_eq!(analytics_json["channel_counts"]["web"].as_u64().unwrap(), 1);

    let admin_res = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method("GET")
                .uri("/v1/cms/sites/creator-bio/admin")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(admin_res.status(), StatusCode::OK);
    let admin_bytes = axum::body::to_bytes(admin_res.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let admin_html = String::from_utf8(admin_bytes.to_vec()).unwrap();
    assert!(admin_html.contains("Admin Analytics"));
    assert!(admin_html.contains("Total Visits"));
    assert!(admin_html.contains("Instagram"));

    // 5. Dynamic QR SVG generation for Bio page and per-link external sharing
    let qr_bio_res = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method("GET")
                .uri("/v1/cms/sites/creator-bio/qr.svg")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(qr_bio_res.status(), StatusCode::OK);
    assert_eq!(
        qr_bio_res
            .headers()
            .get("content-type")
            .unwrap()
            .to_str()
            .unwrap(),
        "image/svg+xml; charset=utf-8"
    );

    let qr_link_res = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method("GET")
                .uri("/v1/cms/sites/creator-bio/qr.svg?link=instagram&mode=tracked")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(qr_link_res.status(), StatusCode::OK);
    let qr_etag = qr_link_res
        .headers()
        .get("etag")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let qr_svg_bytes = axum::body::to_bytes(qr_link_res.into_body(), 256 * 1024)
        .await
        .unwrap();
    let qr_svg = String::from_utf8(qr_svg_bytes.to_vec()).unwrap();
    assert!(qr_svg.starts_with("<svg "));
    assert!(qr_svg.contains("shape-rendering=\"crispEdges\""));
    assert!(qr_svg.contains("<path d=\"M"));

    // Conditional ETag returns 304 Not Modified
    let qr_304_res = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method("GET")
                .uri("/v1/cms/sites/creator-bio/qr.svg?link=instagram&mode=tracked")
                .header("if-none-match", &qr_etag)
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(qr_304_res.status(), StatusCode::NOT_MODIFIED);

    let qr_bad_res = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method("GET")
                .uri("/v1/cms/sites/creator-bio/qr.svg?link=nonexistent")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(qr_bad_res.status(), StatusCode::NOT_FOUND);

    // 6. vCard (.vcf) endpoint ignores spoofed X-Forwarded-Host header
    let vcf_res = router
        .oneshot(
            axum::http::Request::builder()
                .method("GET")
                .uri("/v1/cms/sites/creator-bio/contact.vcf")
                .header("x-forwarded-host", "evil.com/phish")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(vcf_res.status(), StatusCode::OK);
    assert_eq!(
        vcf_res
            .headers()
            .get("content-type")
            .unwrap()
            .to_str()
            .unwrap(),
        "text/vcard; charset=utf-8"
    );
    let vcf_bytes = axum::body::to_bytes(vcf_res.into_body(), 64 * 1024)
        .await
        .unwrap();
    let vcf_text = String::from_utf8(vcf_bytes.to_vec()).unwrap();
    assert!(vcf_text.contains("BEGIN:VCARD"));
    assert!(vcf_text.contains("FN:Creator Studio"));
    assert!(vcf_text.contains("URL;TYPE=instagram:https://instagram.com/creatorstudio"));
    assert!(!vcf_text.contains("evil.com"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn test_cms_contact_messenger_live_chat_and_thread_isolation() {
    let dir = std::env::temp_dir().join(format!("galxai_cms_chat_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();

    let fabric = build_production_fabric("secret", Some(&dir), true).unwrap();
    fabric
        .ledger
        .register_tenant_token("tenant_chat", "tok_chat");
    let router = build_router(fabric);

    let (st, created) = send_json(
        router.clone(),
        "POST",
        "/v1/cms/apps",
        Some("tok_chat"),
        Some(json!({
            "name": "Aurora Support",
            "description": "Live Messenger Contact",
            "model": "gpt-4o",
            "pages": [{
                "slug": "contact",
                "title": "Contact",
                "badge": "Support",
                "summary": "Message our team live.",
                "body": ["We reply in real time."]
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let app_id = created["app_id"].as_str().unwrap().to_string();

    let (pub_st, _) = send_json(
        router.clone(),
        "POST",
        &format!("/v1/cms/apps/{app_id}/publish"),
        Some("tok_chat"),
        Some(json!({ "slug": "aurora-chat", "visibility": "public" })),
    )
    .await;
    assert_eq!(pub_st, StatusCode::OK);

    // 1. Contact page renders Facebook Messenger-style widget
    let contact_res = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method("GET")
                .uri("/v1/cms/sites/aurora-chat/pages/contact")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(contact_res.status(), StatusCode::OK);
    let contact_bytes = axum::body::to_bytes(contact_res.into_body(), 256 * 1024)
        .await
        .unwrap();
    let contact_html = String::from_utf8(contact_bytes.to_vec()).unwrap();
    assert!(contact_html.contains("msgr-shell"));
    assert!(contact_html.contains("Live Messenger chat"));
    assert!(contact_html.contains("msgr-topics"));
    assert!(contact_html.contains("msgr-like-btn"));

    // 2. Visitor creates a new chat thread with email, topic, and page trail
    let (msg_st, msg_json) = send_json(
        router.clone(),
        "POST",
        "/v1/cms/sites/aurora-chat/chat/messages",
        None,
        Some(json!({
            "sender_name": "Alex",
            "visitor_email": "alex@example.com",
            "source_page": "/pricing",
            "topic": "Pricing",
            "visited_pages": ["/", "/features", "/pricing"],
            "body": "Hello! Do you offer enterprise plans?"
        })),
    )
    .await;
    assert_eq!(msg_st, StatusCode::CREATED);
    let thread_id = msg_json["thread"]["thread_id"]
        .as_str()
        .unwrap()
        .to_string();
    let visitor_token = msg_json["visitor_token"].as_str().unwrap().to_string();
    assert_eq!(
        msg_json["thread"]["unread_owner_count"].as_u64().unwrap(),
        1
    );
    assert_eq!(
        msg_json["thread"]["visitor_email"].as_str().unwrap(),
        "alex@example.com"
    );
    assert_eq!(
        msg_json["thread"]["source_page"].as_str().unwrap(),
        "/pricing"
    );
    assert_eq!(msg_json["thread"]["topic"].as_str().unwrap(), "Pricing");
    assert_eq!(
        msg_json["thread"]["visited_pages"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(msg_json["thread"]["status"].as_str().unwrap(), "open");

    // 3. Another visitor without matching visitor_token is rejected (401)
    let (unauth_st, _) = send_json(
        router.clone(),
        "GET",
        &format!("/v1/cms/sites/aurora-chat/chat/threads/{thread_id}?visitor_token=wrong"),
        None,
        None,
    )
    .await;
    assert_eq!(unauth_st, StatusCode::UNAUTHORIZED);

    // 4. Owner presence, seen receipt, typing signal, list, reply, and resolve workflow
    let (pres_st, _) = send_json(
        router.clone(),
        "POST",
        &format!("/v1/cms/apps/{app_id}/chat/presence"),
        Some("tok_chat"),
        Some(json!({ "online": true })),
    )
    .await;
    assert_eq!(pres_st, StatusCode::OK);

    let (pub_pres_st, pub_pres_val) = send_json(
        router.clone(),
        "GET",
        "/v1/cms/sites/aurora-chat/chat/presence",
        None,
        None,
    )
    .await;
    assert_eq!(pub_pres_st, StatusCode::OK);
    assert!(pub_pres_val["online"].as_bool().unwrap());

    let (seen_st, seen_val) = send_json(
        router.clone(),
        "POST",
        &format!("/v1/cms/apps/{app_id}/chat/threads/{thread_id}/seen"),
        Some("tok_chat"),
        None,
    )
    .await;
    assert_eq!(seen_st, StatusCode::OK);
    assert_eq!(seen_val["unread_owner_count"].as_u64().unwrap(), 0);

    let (typ_st, _) = send_json(
        router.clone(),
        "POST",
        &format!("/v1/cms/apps/{app_id}/chat/threads/{thread_id}/typing"),
        Some("tok_chat"),
        Some(json!({ "is_typing": true })),
    )
    .await;
    assert_eq!(typ_st, StatusCode::NO_CONTENT);

    let (list_st, threads_val) = send_json(
        router.clone(),
        "GET",
        &format!("/v1/cms/apps/{app_id}/chat/threads"),
        Some("tok_chat"),
        None,
    )
    .await;
    assert_eq!(list_st, StatusCode::OK);
    assert_eq!(threads_val.as_array().unwrap().len(), 1);

    let (rep_st, rep_val) = send_json(
        router.clone(),
        "POST",
        &format!("/v1/cms/apps/{app_id}/chat/threads/{thread_id}/reply"),
        Some("tok_chat"),
        Some(json!({ "sender_name": "Owner", "body": "Yes! Happy to share details." })),
    )
    .await;
    assert_eq!(rep_st, StatusCode::OK);
    assert_eq!(rep_val["thread"]["unread_owner_count"].as_u64().unwrap(), 0);
    assert_eq!(
        rep_val["thread"]["unread_visitor_count"].as_u64().unwrap(),
        1
    );

    // Owner requests AI suggested draft grounded in published site context
    let (sug_st, sug_val) = send_json(
        router.clone(),
        "POST",
        &format!("/v1/cms/apps/{app_id}/chat/threads/{thread_id}/suggest"),
        Some("tok_chat"),
        None,
    )
    .await;
    assert_eq!(sug_st, StatusCode::OK);
    assert!(!sug_val["suggested_reply"]
        .as_str()
        .unwrap()
        .trim()
        .is_empty());

    // Owner adds tags and a private internal whisper note (never exposed to visitor)
    let (tag_st, tag_val) = send_json(
        router.clone(),
        "POST",
        &format!("/v1/cms/apps/{app_id}/chat/threads/{thread_id}/tags"),
        Some("tok_chat"),
        Some(json!({ "tags": ["VIP Lead", "Enterprise"] })),
    )
    .await;
    assert_eq!(tag_st, StatusCode::OK);
    assert_eq!(
        tag_val["tags"].as_array().unwrap(),
        &vec![json!("vip-lead"), json!("enterprise")]
    );

    let (note_st, note_val) = send_json(
        router.clone(),
        "POST",
        &format!("/v1/cms/apps/{app_id}/chat/threads/{thread_id}/reply"),
        Some("tok_chat"),
        Some(json!({
            "sender_name": "Owner",
            "is_internal": true,
            "body": "Internal note: verify annual billing discount before quoting."
        })),
    )
    .await;
    assert_eq!(note_st, StatusCode::OK);
    assert!(note_val["message"]["is_internal"].as_bool().unwrap());
    // Private notes must NOT increment unread_visitor_count or overwrite last public preview
    assert_eq!(
        note_val["thread"]["unread_visitor_count"].as_u64().unwrap(),
        1
    );
    assert_eq!(
        note_val["thread"]["last_message_preview"].as_str().unwrap(),
        "Yes! Happy to share details."
    );

    let (res_st, res_val) = send_json(
        router.clone(),
        "POST",
        &format!("/v1/cms/apps/{app_id}/chat/threads/{thread_id}/status"),
        Some("tok_chat"),
        Some(json!({ "status": "resolved" })),
    )
    .await;
    assert_eq!(res_st, StatusCode::OK);
    assert_eq!(res_val["status"].as_str().unwrap(), "resolved");

    // Visitor submits CSAT rating + comment on resolved thread
    let (csat_st, csat_val) = send_json(
        router.clone(),
        "POST",
        &format!("/v1/cms/sites/aurora-chat/chat/threads/{thread_id}/csat"),
        None,
        Some(json!({
            "visitor_token": visitor_token,
            "rating": 5,
            "comment": "Super fast help!"
        })),
    )
    .await;
    assert_eq!(csat_st, StatusCode::OK);
    assert_eq!(csat_val["csat_rating"].as_u64().unwrap(), 5);
    assert_eq!(
        csat_val["csat_comment"].as_str().unwrap(),
        "Super fast help!"
    );

    // Non-contact preview includes interactive floating Messenger drawer + proactive teaser
    let prev_res = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method("GET")
                .uri("/v1/cms/sites/aurora-chat/preview")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let prev_bytes = axum::body::to_bytes(prev_res.into_body(), 256 * 1024)
        .await
        .unwrap();
    let prev_html = String::from_utf8(prev_bytes.to_vec()).unwrap();
    assert!(prev_html.contains("msgr-float-drawer"));
    assert!(prev_html.contains("msgr-float-tease"));

    // 5. Visitor reads full conversation (internal note MUST be redacted from visitor view)
    let (get_st, thr_val) = send_json(
        router.clone(),
        "GET",
        &format!(
            "/v1/cms/sites/aurora-chat/chat/threads/{thread_id}?visitor_token={visitor_token}"
        ),
        None,
        None,
    )
    .await;
    assert_eq!(get_st, StatusCode::OK);
    let msgs = thr_val["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 2);
    assert_eq!(msgs[0]["sender_role"].as_str().unwrap(), "visitor");
    assert_eq!(msgs[1]["sender_role"].as_str().unwrap(), "owner");

    // 6. Owner sets Away -> new visitor thread triggers automatic away receipt confirmation
    let (away_st, _) = send_json(
        router.clone(),
        "POST",
        &format!("/v1/cms/apps/{app_id}/chat/presence"),
        Some("tok_chat"),
        Some(json!({ "online": false })),
    )
    .await;
    assert_eq!(away_st, StatusCode::OK);

    let (away_msg_st, away_msg_val) = send_json(
        router,
        "POST",
        "/v1/cms/sites/aurora-chat/chat/messages",
        None,
        Some(json!({ "sender_name": "Sam", "body": "Anyone around on weekend?" })),
    )
    .await;
    assert_eq!(away_msg_st, StatusCode::CREATED);
    assert!(away_msg_val["auto_reply"]["body"]
        .as_str()
        .unwrap()
        .contains("currently away"));

    let _ = std::fs::remove_dir_all(&dir);
}
