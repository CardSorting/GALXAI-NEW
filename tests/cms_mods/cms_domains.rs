// [LAYER: UI]
use axum::{body::Body, http::Request, http::StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use galxai::api::build_router;
use galxai::{build_default_fabric, build_production_fabric};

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
async fn cms_unique_galx_ai_domain_allocation_and_host_resolution() {
    let fabric = build_default_fabric("secret");
    fabric.ledger.register_tenant_token("tenant_x", "tok_x");
    fabric.ledger.register_tenant_token("tenant_y", "tok_y");
    let router = build_router(fabric);

    let (st, app_x) = send_json(
        router.clone(),
        "POST",
        "/v1/cms/apps",
        Some("tok_x"),
        Some(json!({
            "name": "Studio Journal",
            "description": "Tenant X Studio Journal",
            "model": "gpt-4o",
            "files": [{"path": "src/App.tsx", "language": "tsx", "read_only": false, "layer": "react-client", "content": "export function App() { return null; }"}],
            "pages": [{"slug": "home", "title": "Home", "badge": "Live", "summary": "Studio X", "body": ["Hello X"]}]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let app_x_id = app_x["app_id"].as_str().unwrap().to_string();

    let (st, app_y) = send_json(
        router.clone(),
        "POST",
        "/v1/cms/apps",
        Some("tok_y"),
        Some(json!({
            "name": "Studio Journal",
            "description": "Tenant Y Studio Journal",
            "model": "gpt-4o",
            "files": [{"path": "src/App.tsx", "language": "tsx", "read_only": false, "layer": "react-client", "content": "export function App() { return null; }"}],
            "pages": [{"slug": "home", "title": "Home", "badge": "Live", "summary": "Studio Y", "body": ["Hello Y"]}]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let app_y_id = app_y["app_id"].as_str().unwrap().to_string();

    let (st, pub_x) = send_json(
        router.clone(),
        "POST",
        &format!("/v1/cms/apps/{app_x_id}/publish"),
        Some("tok_x"),
        Some(json!({
            "slug": "",
            "visibility": "public"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let domain_x = pub_x["published"]["domain"].as_str().unwrap().to_string();
    assert_eq!(domain_x, "studio-journal.galx.ai");
    assert_eq!(
        pub_x["published"]["published_url"],
        "https://studio-journal.galx.ai"
    );

    let (st, pub_y) = send_json(
        router.clone(),
        "POST",
        &format!("/v1/cms/apps/{app_y_id}/publish"),
        Some("tok_y"),
        Some(json!({
            "slug": "",
            "visibility": "public"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let domain_y = pub_y["published"]["domain"].as_str().unwrap().to_string();
    assert_ne!(domain_y, domain_x);
    assert!(domain_y.ends_with(".galx.ai"));
    assert_eq!(
        pub_y["published"]["published_url"],
        format!("https://{domain_y}")
    );

    let (st, resolved_x) = send_json(
        router.clone(),
        "GET",
        "/v1/cms/resolve/studio-journal.galx.ai",
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(resolved_x["app_id"], app_x_id);

    let (st, resolved_y) = send_json(
        router.clone(),
        "GET",
        &format!("/v1/cms/resolve/{domain_y}"),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(resolved_y["app_id"], app_y_id);

    let (st, pub_y_custom) = send_json(
        router.clone(),
        "POST",
        &format!("/v1/cms/apps/{app_y_id}/publish"),
        Some("tok_y"),
        Some(json!({
            "slug": pub_y["published"]["slug"].as_str().unwrap(),
            "visibility": "public",
            "custom_domain": "docs.acme.io"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(pub_y_custom["published"]["domain"], domain_y);
    assert_eq!(
        pub_y_custom["published"]["published_url"],
        "https://docs.acme.io"
    );

    let (st, resolved_custom) =
        send_json(router, "GET", "/v1/cms/resolve/docs.acme.io", None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(resolved_custom["app_id"], app_y_id);
}

#[tokio::test]
async fn cms_custom_domain_security_cold_restart_and_host_serving() {
    let dir = std::env::temp_dir().join(format!("galxai_cms_dom_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();

    let (app_a_id, app_b_id) = {
        let fabric = build_production_fabric("secret", Some(&dir), true).unwrap();
        fabric.ledger.register_tenant_token("tenant_a", "tok_a");
        fabric.ledger.register_tenant_token("tenant_b", "tok_b");
        let router = build_router(fabric);

        let (st, app_a) = send_json(
            router.clone(),
            "POST",
            "/v1/cms/apps",
            Some("tok_a"),
            Some(json!({
                "name": "Alpha Docs",
                "description": "Alpha <script>alert(1)</script> Portal",
                "model": "gpt-4o",
                "files": [{"path": "src/App.tsx", "language": "tsx", "read_only": false, "layer": "react-client", "content": "export function App() { return null; }"}],
                "pages": [{"slug": "home", "title": "Welcome", "badge": "Live", "summary": "Alpha Home", "body": ["Published via HEAV3NS-PRESS."]}]
            })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        let app_a_id = app_a["app_id"].as_str().unwrap().to_string();

        let (st, app_b) = send_json(
            router.clone(),
            "POST",
            "/v1/cms/apps",
            Some("tok_b"),
            Some(json!({
                "name": "Beta Docs",
                "description": "Beta Portal",
                "model": "gpt-4o",
                "files": [{"path": "src/App.tsx", "language": "tsx", "read_only": false, "layer": "react-client", "content": "export function App() { return null; }"}],
                "pages": [{"slug": "home", "title": "Beta", "badge": "Live", "summary": "Beta Home", "body": ["Hello Beta"]}]
            })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        let app_b_id = app_b["app_id"].as_str().unwrap().to_string();

        for bad_domain in [
            "https://evil.com",
            "spoof.galx.ai",
            "localhost",
            "127.0.0.1",
        ] {
            let (st, _) = send_json(
                router.clone(),
                "POST",
                &format!("/v1/cms/apps/{app_a_id}/publish"),
                Some("tok_a"),
                Some(json!({
                    "slug": "alpha-docs",
                    "visibility": "public",
                    "custom_domain": bad_domain
                })),
            )
            .await;
            assert_eq!(st, StatusCode::BAD_REQUEST, "expected 400 for {bad_domain}");
        }

        let (st, _) = send_json(
            router.clone(),
            "POST",
            &format!("/v1/cms/apps/{app_a_id}/publish"),
            Some("tok_a"),
            Some(json!({
                "slug": "alpha-docs",
                "visibility": "public",
                "custom_domain": "docs.alpha.io"
            })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);

        let (st, _) = send_json(
            router.clone(),
            "POST",
            &format!("/v1/cms/apps/{app_b_id}/publish"),
            Some("tok_b"),
            Some(json!({
                "slug": "beta-docs",
                "visibility": "public",
                "custom_domain": "docs.alpha.io"
            })),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST);

        let req_sub = Request::builder()
            .method("GET")
            .uri("/")
            .header("host", "alpha-docs.galx.ai")
            .body(Body::empty())
            .unwrap();
        let resp_sub = router.clone().oneshot(req_sub).await.unwrap();
        assert_eq!(resp_sub.status(), StatusCode::OK);
        let body_sub = String::from_utf8(
            resp_sub
                .into_body()
                .collect()
                .await
                .unwrap()
                .to_bytes()
                .to_vec(),
        )
        .unwrap();
        assert!(body_sub.contains("https://docs.alpha.io"));
        assert!(body_sub.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!body_sub.contains("<script>"));

        let req_ctrl = Request::builder()
            .method("GET")
            .uri("/")
            .header("host", "galx.ai")
            .body(Body::empty())
            .unwrap();
        let resp_ctrl = router.oneshot(req_ctrl).await.unwrap();
        assert_eq!(resp_ctrl.status(), StatusCode::NOT_FOUND);

        (app_a_id, app_b_id)
    };

    {
        let fabric2 = build_production_fabric("secret", Some(&dir), true).unwrap();
        fabric2.ledger.register_tenant_token("tenant_a", "tok_a");
        fabric2.ledger.register_tenant_token("tenant_b", "tok_b");
        let router2 = build_router(fabric2);

        let (st, resolved) = send_json(
            router2.clone(),
            "GET",
            "/v1/cms/resolve/docs.alpha.io",
            None,
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(resolved["app_id"], app_a_id);

        let (st, _) = send_json(
            router2.clone(),
            "POST",
            &format!("/v1/cms/apps/{app_b_id}/publish"),
            Some("tok_b"),
            Some(json!({
                "slug": "beta-docs",
                "visibility": "public",
                "custom_domain": "docs.alpha.io"
            })),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST);

        let (st, _) = send_json(
            router2.clone(),
            "DELETE",
            &format!("/v1/cms/apps/{app_a_id}/publish"),
            Some("tok_a"),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);

        let (st, _) = send_json(
            router2,
            "POST",
            &format!("/v1/cms/apps/{app_b_id}/publish"),
            Some("tok_b"),
            Some(json!({
                "slug": "beta-docs",
                "visibility": "public",
                "custom_domain": "docs.alpha.io"
            })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }

    let _ = std::fs::remove_dir_all(&dir);
}
