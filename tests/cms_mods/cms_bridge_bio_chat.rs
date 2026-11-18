// [LAYER: UI]
use axum::{body::Body, http::Request, http::StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use galxai::api::build_router;
use galxai::build_default_fabric;
use galxai::build_production_fabric;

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

    let anon_admin_res = router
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
    assert_eq!(anon_admin_res.status(), StatusCode::UNAUTHORIZED);

    let admin_res = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .method("GET")
                .uri("/v1/cms/sites/creator-bio/admin")
                .header("authorization", "Bearer tok_bio")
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

#[tokio::test]
async fn test_cms_scalable_nav_overflow_and_hidden_route_preview() {
    let fabric = build_default_fabric("test-nav-secret");
    fabric.ledger.register_tenant_token("tenant_nav", "tok_nav");
    let app = build_router(fabric);

    let make_page = |slug: &str, title: &str, placement: Option<&str>, group: Option<&str>| {
        json!({
            "slug": slug,
            "title": title,
            "badge": "v1",
            "summary": format!("Summary for {title}"),
            "body": [format!("Content for {title}")],
            "sections": [],
            "nav_placement": placement,
            "nav_group": group
        })
    };
    let (st, created) = send_json(
        app.clone(),
        "POST",
        "/v1/cms/apps",
        Some("tok_nav"),
        Some(json!({
            "name": "Growing CMS",
            "description": "Multi-page architecture",
            "model": "gpt-4o",
            "files": [],
            "pages": [
                make_page("home", "Home", Some("header"), Some("Product")),
                make_page("features", "Features", None, Some("Product")),
                make_page("pricing", "Pricing", None, Some("Product")),
                make_page("docs", "Docs", None, Some("Resources")),
                make_page("changelog", "Changelog", None, Some("Resources")),
                make_page("security", "Security", None, Some("Resources")),
                make_page("careers", "Careers", Some("footer"), Some("Company")),
                make_page("secret-preview", "Secret Preview", Some("hidden"), None)
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let app_id = created["app_id"].as_str().unwrap();

    let (st_pub, _) = send_json(
        app.clone(),
        "POST",
        &format!("/v1/cms/apps/{app_id}/publish"),
        Some("tok_nav"),
        Some(json!({ "publish_target": "heav3ns-press", "slug": "growing-cms", "visibility": "public" })),
    )
    .await;
    assert_eq!(st_pub, StatusCode::OK);

    let get_preview = |uri: &str| {
        let router = app.clone();
        let target = uri.to_string();
        async move {
            let resp = router
                .oneshot(
                    Request::builder()
                        .method("GET")
                        .uri(&target)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            let status = resp.status();
            let bytes = resp.into_body().collect().await.unwrap().to_bytes();
            (status, String::from_utf8(bytes.to_vec()).unwrap())
        }
    };

    let (st, html) = get_preview("/v1/cms/sites/growing-cms/preview?page=pricing").await;
    assert_eq!(st, StatusCode::OK);
    assert!(html.contains("More (2)"));
    assert!(html.contains("class=\"breadcrumbs\""));
    assert!(html.contains("Page 3 of 7"));
    assert!(html.contains("<footer>"));
    assert!(html.contains("Company"));
    assert!(!html.contains("Secret Preview"));

    let (st2, secret_html) =
        get_preview("/v1/cms/sites/growing-cms/preview?page=secret-preview").await;
    assert_eq!(st2, StatusCode::OK);
    assert!(secret_html.contains("Secret Preview"));

    let (st3, missing_html) =
        get_preview("/v1/cms/sites/growing-cms/preview?page=nonexistent").await;
    assert_eq!(st3, StatusCode::NOT_FOUND);
    assert!(missing_html.contains("Route Not Found"));
    assert!(missing_html.contains("Return to Growing CMS Overview"));
}
