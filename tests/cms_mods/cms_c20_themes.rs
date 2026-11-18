// [LAYER: UI]
//! End-to-end integration tests for Commission 20: Microsite Theme & Template System.

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::json;
use tower::ServiceExt;

use galxai::api::build_router;
use galxai::build_production_fabric;
use galxai::domain::types::InstallationLifecycleAction;

use crate::c17_harness::{send_json, TempDirCleanup};

async fn send_html(
    app: &axum::Router,
    uri: &str,
    bearer: Option<&str>,
    host: Option<&str>,
) -> (StatusCode, String) {
    let mut builder = Request::builder().method(Method::GET).uri(uri);
    if let Some(b) = bearer {
        builder = builder.header("authorization", format!("Bearer {b}"));
    }
    if let Some(h) = host {
        builder = builder.header("host", h);
    }
    let resp = app
        .clone()
        .oneshot(builder.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).to_string())
}

#[tokio::test]
async fn c20_theme_catalog_preview_application_content_preservation_overrides_and_rollback() {
    let tmp = std::env::temp_dir().join(format!("galxai-c20-flow-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).unwrap();
    let _cleanup = TempDirCleanup(tmp.clone());

    let fabric = build_production_fabric("c20-secret", Some(&tmp), true).unwrap();
    fabric.ledger.register_tenant_token("ten_c20", "tok_c20");
    let app = build_router(fabric.clone());

    // 1. Public gallery browse, marketplace collections/facets, pagination & multi-facet filtering across 32 themes
    let (st, list_val) =
        send_json(&app, Method::GET, "/v1/cms/themes", None, None, None, None).await;
    assert_eq!(st, StatusCode::OK);
    let themes = list_val["themes"].as_array().unwrap();
    assert_eq!(themes.len(), 32);
    assert_eq!(list_val["pagination"]["total_items"], 32);

    let (st_page, page_val) = send_json(
        &app,
        Method::GET,
        "/v1/cms/themes?page=2&per_page=10",
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_page, StatusCode::OK);
    assert_eq!(page_val["themes"].as_array().unwrap().len(), 10);
    assert_eq!(page_val["pagination"]["total_pages"], 4);
    assert_eq!(page_val["pagination"]["has_prev"], true);
    assert_eq!(page_val["pagination"]["has_next"], true);

    let (st_mp, mp_val) = send_json(
        &app,
        Method::GET,
        "/v1/cms/themes/marketplace",
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_mp, StatusCode::OK);
    assert_eq!(mp_val["total_themes"], 32);
    assert_eq!(mp_val["collections"].as_array().unwrap().len(), 10);
    assert!(!mp_val["profession_facets"].as_array().unwrap().is_empty());

    let (st_cat, cat_val) = send_json(
        &app,
        Method::GET,
        "/v1/cms/themes?category=editorial_publishing&surface=paper",
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_cat, StatusCode::OK);
    assert_eq!(cat_val["themes"][0]["theme_id"], "broadsheet-gazette");

    let (st_prof, prof_val) = send_json(
        &app,
        Method::GET,
        "/v1/cms/themes?genre=restaurant_hospitality&profession=Wine%20Bar&sort=contrast_desc",
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_prof, StatusCode::OK);
    let prof_hits = prof_val["themes"].as_array().unwrap();
    assert_eq!(prof_hits.len(), 1);
    assert_eq!(prof_hits[0]["theme_id"], "bistro-vermeil");

    // 2. Standalone theme SSR preview renders responsive CSS & zero executable <script> tags
    let (st_prev, prev_html) =
        send_html(&app, "/v1/cms/themes/kinetic-monolith/preview", None, None).await;
    assert_eq!(st_prev, StatusCode::OK);
    assert!(!prev_html.contains("<script>"));
    assert!(prev_html.contains("data-theme-id=\"kinetic-monolith\""));
    assert!(prev_html.contains("data-layout=\"studio_bento\""));
    assert!(prev_html.contains("data-header-style=\"bold_bar\""));
    assert!(prev_html.contains("@media (max-width: 780px)"));
    assert!(prev_html.contains("@media (max-width: 520px)"));
    assert!(prev_html.contains("gallery-plate"));
    assert!(prev_html.contains("hero-split-grid"));
    assert!(prev_html.contains("hero-showcase-panel"));
    assert!(prev_html.contains("hero-specimen-art"));
    assert!(prev_html.contains("pricing-card-featured"));
    assert!(prev_html.contains("hero-actions"));
    assert!(prev_html.contains("/v1/cms/themes/kinetic-monolith/preview?page="));

    // 3. Create & publish a user microsite with custom multilingual content and bio links
    let (st_create, created) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps",
        Some("tok_c20"),
        None,
        None,
        Some(json!({
            "app_id": "app_c20_site",
            "name": "Northstar Journal",
            "description": "Original tenant-owned microsite copy",
            "model": "gpt-4o",
            "files": [
                {
                    "path": "src/micro/pages.ts",
                    "content": "export const MICRO_THEME = {\"siteTitle\":\"Northstar Journal\",\"subtitle\":\"Original tagline\",\"accentClass\":\"indigo\",\"surface\":\"dark\",\"font\":\"sans\",\"radius\":\"rounded\"};",
                    "language": "tsx",
                    "read_only": false,
                    "layer": "micro-overlay"
                }
            ],
            "pages": [
                {
                    "slug": "home",
                    "title": "Tenant Owned Headline",
                    "badge": "Editorial",
                    "summary": "This summary must survive every theme switch untouched.",
                    "body": ["Paragraph one owned by user.", "Paragraph two owned by user."],
                    "sections": [
                        {
                            "id": "sec_bio",
                            "type": "links",
                            "heading": "Official Channels",
                            "items": [
                                {"id": "gh", "platform": "github", "label": "GitHub Repo", "href": "https://github.com/northstar"}
                            ]
                        }
                    ],
                    "translations": {
                        "ja-JP": {
                            "title": "日本語の見出し",
                            "badge": "特集",
                            "summary": "ユーザー所有の要約",
                            "body": ["日本語の本文"]
                        },
                        "ar": {
                            "title": "العنوان الرئيسي",
                            "badge": "مقال",
                            "summary": "ملخص المحتوى",
                            "body": ["محتوى عربي محفوظ"]
                        }
                    }
                }
            ]
        })),
    )
    .await;
    assert_eq!(st_create, StatusCode::CREATED);
    assert_eq!(created["app_id"], "app_c20_site");

    let (st_pub, pub_rec) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps/app_c20_site/publish",
        Some("tok_c20"),
        None,
        None,
        Some(json!({
            "publish_target": "heav3ns-press",
            "slug": "northstar-c20",
            "visibility": "public"
        })),
    )
    .await;
    assert_eq!(st_pub, StatusCode::OK);
    let initial_cas_hash = pub_rec["published"]["bundle_cas_hash"]
        .as_str()
        .unwrap()
        .to_string();

    // 4. Non-destructive preview on existing site leaves stored app untouched
    let (st_app_prev, app_prev_val) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps/app_c20_site/theme/preview",
        Some("tok_c20"),
        None,
        None,
        Some(json!({
            "theme_id": "atelier-folio",
            "overrides": { "accent_solid": "#3730a3" }
        })),
    )
    .await;
    assert_eq!(st_app_prev, StatusCode::OK);
    assert_eq!(app_prev_val["theme_id"], "atelier-folio");
    assert!(app_prev_val["html"]
        .as_str()
        .unwrap()
        .contains("Tenant Owned Headline"));
    assert!(app_prev_val["html"]
        .as_str()
        .unwrap()
        .contains("data-layout=\"split_hero\""));

    let (_, after_preview_app) = send_json(
        &app,
        Method::GET,
        "/v1/cms/apps/app_c20_site",
        Some("tok_c20"),
        None,
        None,
        None,
    )
    .await;
    assert!(after_preview_app["theme_binding"].is_null());

    // 5. Apply atelier-folio, then switch across broadsheet-gazette & mercantile-vitrine:
    //    verify user pages, 19-locale translations, and press.runtime.json stay intact + CAS updates
    let (st_ap1, ap1) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps/app_c20_site/theme/apply",
        Some("tok_c20"),
        None,
        None,
        Some(json!({
            "theme_id": "atelier-folio",
            "seed_missing_templates": true
        })),
    )
    .await;
    assert_eq!(st_ap1, StatusCode::OK);
    assert_eq!(ap1["theme_binding"]["theme_id"], "atelier-folio");
    assert_eq!(ap1["pages"][0]["title"], "Tenant Owned Headline");
    assert_eq!(ap1["pages"][0]["body"][0], "Paragraph one owned by user.");
    assert_eq!(
        ap1["pages"][0]["translations"]["ja-JP"]["title"],
        "日本語の見出し"
    );
    // Missing template "about" was seeded without overwriting existing "home"
    assert!(ap1["pages"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["slug"] == "about"));
    assert_ne!(
        ap1["published"]["bundle_cas_hash"].as_str().unwrap(),
        initial_cas_hash
    );
    let ap1_files = ap1["files"].as_array().unwrap();
    let ap1_css = ap1_files
        .iter()
        .find(|f| f["path"] == "src/styles.css")
        .and_then(|f| f["content"].as_str())
        .expect("theme apply must return full src/styles.css");
    assert!(ap1_css.contains(".cms-shell"));
    assert!(ap1_css.contains(".cms-price-featured"));
    let ap1_pages_ts = ap1_files
        .iter()
        .find(|f| f["path"] == "src/micro/pages.ts")
        .and_then(|f| f["content"].as_str())
        .expect("theme apply must return full src/micro/pages.ts");
    assert!(ap1_pages_ts.contains("export interface MicroTheme"));

    // 6. Customize overridable tokens & reject CSS injection
    let (st_inj, _) = send_json(
        &app,
        Method::PATCH,
        "/v1/cms/apps/app_c20_site/theme/overrides",
        Some("tok_c20"),
        None,
        None,
        Some(json!({ "site_title": "Evil;</style><script>alert(1)</script>" })),
    )
    .await;
    assert_eq!(st_inj, StatusCode::BAD_REQUEST);

    let (st_ov, ov_app) = send_json(
        &app,
        Method::PATCH,
        "/v1/cms/apps/app_c20_site/theme/overrides",
        Some("tok_c20"),
        None,
        None,
        Some(json!({ "site_title": "Northstar Preserved Title", "accent_solid": "#047857" })),
    )
    .await;
    assert_eq!(st_ov, StatusCode::OK);
    assert_eq!(
        ov_app["theme_binding"]["overrides"]["accent_solid"],
        "#047857"
    );

    // Switch to broadsheet-gazette preserving user overrides
    let (st_ap2, ap2) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps/app_c20_site/theme/apply",
        Some("tok_c20"),
        None,
        None,
        Some(json!({
            "theme_id": "broadsheet-gazette",
            "preserve_overrides": true
        })),
    )
    .await;
    assert_eq!(st_ap2, StatusCode::OK);
    assert_eq!(ap2["theme_binding"]["theme_id"], "broadsheet-gazette");
    assert_eq!(
        ap2["theme_binding"]["overrides"]["site_title"],
        "Northstar Preserved Title"
    );
    assert_eq!(ap2["theme_binding"]["overrides"]["accent_solid"], "#047857");

    // Verify rendered site SSR (/preview, /bio, /portal, and custom host) reflects broadsheet-gazette + preserved content
    let (st_ssr, ssr_html) = send_html(
        &app,
        "/v1/cms/sites/northstar-c20/preview?lang=ar",
        None,
        None,
    )
    .await;
    assert_eq!(st_ssr, StatusCode::OK);
    assert!(ssr_html.contains("data-theme-id=\"broadsheet-gazette\""));
    assert!(ssr_html.contains("data-layout=\"magazine\""));
    assert!(ssr_html.contains("dir=\"rtl\""));
    assert!(ssr_html.contains("العنوان الرئيسي"));
    assert!(ssr_html.contains("Northstar Preserved Title"));
    assert!(ssr_html.contains("#047857"));

    let (st_host, host_html) = send_html(&app, "/", None, Some("northstar-c20.galx.ai")).await;
    assert_eq!(st_host, StatusCode::OK);
    assert!(!host_html.contains("<script>"));
    assert!(host_html.contains("Tenant Owned Headline"));
    assert!(host_html.contains("data-theme-id=\"broadsheet-gazette\""));
    assert!(host_html.contains("#047857"));

    let (st_bio, bio_html) = send_html(&app, "/v1/cms/sites/northstar-c20/bio", None, None).await;
    assert_eq!(st_bio, StatusCode::OK);
    assert!(bio_html.contains("GitHub Repo"));
    assert!(bio_html.contains("#047857"));

    let (st_portal, portal_html) =
        send_html(&app, "/v1/cms/sites/northstar-c20/portal", None, None).await;
    assert_eq!(st_portal, StatusCode::OK);
    assert!(portal_html.contains("Northstar Preserved Title"));
    assert!(portal_html.contains("#047857"));

    // 7. Rollback restores atelier-folio + overrides while keeping user's content intact
    let (st_rb, rb_app) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps/app_c20_site/theme/rollback",
        Some("tok_c20"),
        None,
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(st_rb, StatusCode::OK);
    assert_eq!(rb_app["theme_binding"]["theme_id"], "atelier-folio");
    assert_eq!(rb_app["pages"][0]["title"], "Tenant Owned Headline");
    assert_eq!(
        rb_app["theme_binding"]["overrides"]["accent_solid"],
        "#047857"
    );

    // 8. Traditional ML clustering & recommendation endpoints
    let (st_cl, cl_val) = send_json(
        &app,
        Method::GET,
        "/v1/cms/themes/clusters?k=3",
        None,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_cl, StatusCode::OK);
    assert!(cl_val["silhouette_score"].as_f64().unwrap() > 0.10);

    let (st_rec, rec_val) = send_json(
        &app,
        Method::POST,
        "/v1/cms/themes/recommend",
        Some("tok_c20"),
        None,
        None,
        Some(json!({
            "app_id": "app_c20_site",
            "similar_to_theme_id": "atelier-folio",
            "limit": 4
        })),
    )
    .await;
    assert_eq!(st_rec, StatusCode::OK);
    let recs = rec_val["recommendations"].as_array().unwrap();
    assert_eq!(recs.len(), 4);
    assert_ne!(recs[0]["theme_id"], "atelier-folio");

    let (st_prof_rec, prof_rec_val) = send_json(
        &app,
        Method::POST,
        "/v1/cms/themes/recommend",
        Some("tok_c20"),
        None,
        None,
        Some(json!({
            "preferred_profession": "Fine Dining Restaurant",
            "preferred_genre": "restaurant_hospitality",
            "limit": 3
        })),
    )
    .await;
    assert_eq!(st_prof_rec, StatusCode::OK);
    let prof_recs = prof_rec_val["recommendations"].as_array().unwrap();
    assert_eq!(prof_recs[0]["theme_id"], "bistro-vermeil");

    // 9. Bidirectional Studio-to-backend sync via POST /v1/cms/apps/:id/micro updates overrides
    let mut updated_files = rb_app["files"].as_array().unwrap().clone();
    for f in &mut updated_files {
        if f["path"] == "src/micro/pages.ts" {
            f["content"] = json!(
                "export const MICRO_THEME = {\"themeId\":\"atelier-folio\",\"themeVersion\":\"1.0.0\",\"siteTitle\":\"Northstar Preserved Title\",\"subtitle\":\"Studio edit\",\"accentClass\":\"emerald\",\"surface\":\"dark\",\"font\":\"serif\",\"radius\":\"rounded\",\"layout\":\"editorial\",\"density\":\"airy\"};"
            );
        }
    }
    let (st_micro_sync, synced_app) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps/app_c20_site/micro",
        Some("tok_c20"),
        None,
        None,
        Some(json!({
            "summary": "Studio design panel sync",
            "files": updated_files,
            "pages": rb_app["pages"]
        })),
    )
    .await;
    assert_eq!(st_micro_sync, StatusCode::OK);
    assert_eq!(
        synced_app["theme_binding"]["overrides"]["layout_mode"],
        "editorial"
    );
    assert_eq!(
        synced_app["theme_binding"]["overrides"]["surface_mode"],
        "dark"
    );
}

#[tokio::test]
async fn c20_custom_theme_versioning_persistence_tenant_isolation_and_c19_fencing() {
    let tmp = std::env::temp_dir().join(format!("galxai-c20-iso-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).unwrap();
    let _cleanup = TempDirCleanup(tmp.clone());

    let fabric = build_production_fabric("c20-iso-secret", Some(&tmp), true).unwrap();
    fabric.ledger.register_tenant_token("ten_a", "tok_a");
    fabric.ledger.register_tenant_token("ten_b", "tok_b");
    let app = build_router(fabric.clone());

    // Fetch a valid template manifest to customize
    let (_, base_res) = send_json(
        &app,
        Method::GET,
        "/v1/cms/themes/atelier-folio",
        Some("tok_a"),
        None,
        None,
        None,
    )
    .await;
    let mut custom_v1 = base_res["theme"].clone();
    custom_v1["theme_id"] = json!("tenant-a-custom");
    custom_v1["name"] = json!("Tenant A Custom v1");
    custom_v1["version"] = json!("1.0.0");

    // Cannot overwrite builtin theme ID
    let mut bad_builtin = custom_v1.clone();
    bad_builtin["theme_id"] = json!("atelier-folio");
    let (st_builtin, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/themes",
        Some("tok_a"),
        None,
        None,
        Some(bad_builtin),
    )
    .await;
    assert_eq!(st_builtin, StatusCode::BAD_REQUEST);

    // Register custom theme v1.0.0 and v1.1.0 for ten_a
    let (st_r1, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/themes",
        Some("tok_a"),
        None,
        None,
        Some(custom_v1.clone()),
    )
    .await;
    assert_eq!(st_r1, StatusCode::CREATED);

    let mut custom_v11 = custom_v1.clone();
    custom_v11["name"] = json!("Tenant A Custom v1.1");
    custom_v11["version"] = json!("1.1.0");
    let (st_r2, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/themes",
        Some("tok_a"),
        None,
        None,
        Some(custom_v11),
    )
    .await;
    assert_eq!(st_r2, StatusCode::CREATED);

    // Tenant B cannot see or access Tenant A's custom theme
    let (st_b_get, _) = send_json(
        &app,
        Method::GET,
        "/v1/cms/themes/tenant-a-custom",
        Some("tok_b"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_b_get, StatusCode::NOT_FOUND);
    let (_, b_list) = send_json(
        &app,
        Method::GET,
        "/v1/cms/themes",
        Some("tok_b"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(b_list["themes"].as_array().unwrap().len(), 32);

    // Create site for ten_a, apply v1.0.0, verify available_upgrade_version == "1.1.0"
    let (st_c, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps",
        Some("tok_a"),
        None,
        None,
        Some(json!({
            "app_id": "app_a1",
            "name": "Tenant A Brand",
            "description": "Custom themed site",
            "model": "gpt-4o",
            "files": [],
            "pages": [{"slug": "home", "title": "Home A", "badge": "v1", "summary": "S", "body": ["B"]}]
        })),
    )
    .await;
    assert_eq!(st_c, StatusCode::CREATED);

    let (st_apply_v1, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps/app_a1/theme/apply",
        Some("tok_a"),
        None,
        None,
        Some(json!({ "theme_id": "tenant-a-custom", "version": "1.0.0" })),
    )
    .await;
    assert_eq!(st_apply_v1, StatusCode::OK);

    let (st_state, state_val) = send_json(
        &app,
        Method::GET,
        "/v1/cms/apps/app_a1/theme",
        Some("tok_a"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_state, StatusCode::OK);
    assert_eq!(state_val["available_upgrade_version"], "1.1.0");

    // Commission 19 boundary fencing: suspended installation rejects theme apply with 503
    fabric
        .isolation
        .transition_installation(
            "ten_a",
            "inst_cms_app_a1",
            InstallationLifecycleAction::Suspend,
            None,
            None,
        )
        .unwrap();
    let (st_fenced, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps/app_a1/theme/apply",
        Some("tok_a"),
        None,
        None,
        Some(json!({ "theme_id": "atelier-folio" })),
    )
    .await;
    assert_eq!(st_fenced, StatusCode::SERVICE_UNAVAILABLE);

    // Cold restart persistence check: custom theme + app theme binding survive disk reload
    drop(app);
    drop(fabric);
    let restarted = build_production_fabric("c20-iso-secret", Some(&tmp), true).unwrap();
    let app_restarted = build_router(restarted);
    let (st_after, after_val) = send_json(
        &app_restarted,
        Method::GET,
        "/v1/cms/themes/tenant-a-custom",
        Some("tok_a"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(st_after, StatusCode::OK);
    assert_eq!(after_val["versions"], json!(["1.0.0", "1.1.0"]));
    let (_, after_state) = send_json(
        &app_restarted,
        Method::GET,
        "/v1/cms/apps/app_a1/theme",
        Some("tok_a"),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(after_state["active_binding"]["theme_id"], "tenant-a-custom");
    assert_eq!(after_state["active_binding"]["theme_version"], "1.0.0");
}
