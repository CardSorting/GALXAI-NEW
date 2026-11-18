// [LAYER: UI]
//! Multi-tenant CMS HTTP endpoints bridging GALXAI API to `HEAV3NS-PRESS` & `HEAV3NS-MICRO`.

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;

use crate::api::map_error;
use crate::domain::cms::{CreateCmsAppRequest, MicroUpdateRequest, PublishCmsRequest};
use crate::domain::FabricError;
use crate::execution::HeavensFabric;
use crate::ui::auth_api::extract_principal_with_permission;
use crate::ui::cms_bio_renderer::{
    render_admin_analytics_html, render_bio_vcard, render_link_in_bio_html_with_locale,
};
use crate::ui::cms_host::{handle_site_discovery, ssr_html_response, DiscoveryAssetKind};
pub use crate::ui::cms_host::{serve_published_host_handler, SitePageQuery};
use crate::ui::cms_renderer::render_published_site_html_with_locale;
use crate::ui::cms_site_resolver::{
    get_published_live_from_headers, optional_viewer_tenant, resolve_live_site_by_host,
    verify_published_slug_from_headers,
};

#[derive(Debug, Default, Deserialize)]
pub struct BioQrQuery {
    pub link: Option<String>,
    pub mode: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ViaQuery {
    pub via: Option<String>,
    pub lang: Option<String>,
}

fn discovery_route(kind: DiscoveryAssetKind) -> axum::routing::MethodRouter<HeavensFabric> {
    get(
        move |State(fabric): State<HeavensFabric>, headers: HeaderMap, Path(slug): Path<String>| async move {
            handle_site_discovery(&fabric, &headers, &slug, kind).await
        },
    )
}

pub fn cms_router() -> Router<HeavensFabric> {
    Router::new()
        .route(
            "/v1/cms/apps",
            post(create_cms_app_handler).get(list_cms_apps_handler),
        )
        .route(
            "/v1/cms/apps/:app_id",
            get(get_cms_app_handler).delete(delete_cms_app_handler),
        )
        .route(
            "/v1/cms/apps/:app_id/micro",
            post(apply_micro_update_handler),
        )
        .route(
            "/v1/cms/apps/:app_id/publish",
            post(publish_to_press_handler).delete(unpublish_from_press_handler),
        )
        .route(
            "/v1/cms/apps/:app_id/analytics",
            get(get_app_analytics_handler),
        )
        .route("/v1/cms/sites/:slug", get(get_published_site_handler))
        .route(
            "/v1/cms/sites/:slug/preview",
            get(get_site_preview_html_handler),
        )
        .route("/v1/cms/sites/:slug/bio", get(get_site_bio_html_handler))
        .route(
            "/v1/cms/sites/:slug/qr.svg",
            get(get_site_bio_qr_svg_handler),
        )
        .route(
            "/v1/cms/sites/:slug/contact.vcf",
            get(get_site_bio_vcard_handler),
        )
        .route(
            "/v1/cms/sites/:slug/go/:link_id",
            get(track_bio_link_redirect_handler),
        )
        .route(
            "/v1/cms/sites/:slug/admin",
            get(get_site_admin_analytics_html_handler),
        )
        .route(
            "/v1/cms/sites/:slug/pages/:page_slug",
            get(get_site_page_preview_html_handler),
        )
        .route("/v1/cms/sites/:slug/feed.json", get(get_site_feed_handler))
        .route(
            "/v1/cms/sites/:slug/sitemap.xml",
            discovery_route(DiscoveryAssetKind::SitemapXml),
        )
        .route(
            "/v1/cms/sites/:slug/robots.txt",
            discovery_route(DiscoveryAssetKind::RobotsTxt),
        )
        .route(
            "/v1/cms/sites/:slug/atom.xml",
            discovery_route(DiscoveryAssetKind::AtomXml),
        )
        .route(
            "/v1/cms/sites/:slug/rss.xml",
            discovery_route(DiscoveryAssetKind::RssXml),
        )
        .route(
            "/v1/cms/sites/:slug/llms.txt",
            discovery_route(DiscoveryAssetKind::LlmsTxt),
        )
        .route("/v1/cms/resolve/:host", get(resolve_site_by_host_handler))
        .merge(crate::ui::cms_chat_api::cms_chat_router())
        .merge(crate::ui::cms_theme_api::cms_theme_router())
}

async fn create_cms_app_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(req): Json<CreateCmsAppRequest>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    if let Ok(app_def) = fabric
        .isolation
        .get_application(crate::domain::types::APP_ID_CMS_PRESS)
    {
        if !app_def.status.is_executable() {
            return map_error(FabricError::BoundaryUnavailable {
                boundary: "application".to_string(),
                entity_id: crate::domain::types::APP_ID_CMS_PRESS.to_string(),
                state: app_def.status.as_str().to_string(),
                detail: format!(
                    "application '{}' is {}",
                    crate::domain::types::APP_ID_CMS_PRESS,
                    app_def.status.as_str()
                ),
            });
        }
    }
    let existing_count = fabric.cms_bridge.list_apps(&tenant_id).len();
    let max_apps = fabric
        .ledger
        .get_tenant_tier(&tenant_id)
        .tier
        .max_cms_apps();
    if existing_count >= max_apps {
        return map_error(FabricError::QuotaExceeded {
            scope: "cms_apps".to_string(),
            detail: format!("tenant '{tenant_id}' reached tier limit of {max_apps} CMS apps"),
        });
    }
    match fabric.cms_bridge.create_app(&tenant_id, req) {
        Ok(app) => {
            crate::ui::cms_site_resolver::ensure_linked_cms_installation(&fabric, &app);
            (StatusCode::CREATED, Json(app)).into_response()
        }
        Err(e) => map_error(e),
    }
}

async fn list_cms_apps_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:read") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    let apps = fabric.cms_bridge.list_apps(&tenant_id);
    (StatusCode::OK, Json(apps)).into_response()
}

async fn get_cms_app_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(app_id): Path<String>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:read") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    match fabric.cms_bridge.get_app(&tenant_id, &app_id) {
        Ok(app) => (StatusCode::OK, Json(app)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn delete_cms_app_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(app_id): Path<String>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    match fabric.cms_bridge.delete_app(&tenant_id, &app_id) {
        Ok(()) => {
            let _ = fabric
                .cms_ops
                .delete_site_state_for_tenant(&app_id, &tenant_id);
            let inst_id = crate::ui::cms_site_resolver::linked_cms_installation_id(&app_id);
            let _ = fabric.isolation.transition_installation(
                &tenant_id,
                &inst_id,
                crate::domain::types::InstallationLifecycleAction::Uninstall,
                None,
                None,
            );
            StatusCode::NO_CONTENT.into_response()
        }
        Err(e) => map_error(e),
    }
}

async fn apply_micro_update_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(app_id): Path<String>,
    Json(req): Json<MicroUpdateRequest>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    if let Err(e) = crate::ui::cms_site_resolver::check_cms_app_mutable(
        &fabric,
        &tenant_id,
        &app_id,
        "cms.app.mutate",
    ) {
        return map_error(e);
    }
    match fabric
        .cms_bridge
        .apply_micro_update(&tenant_id, &app_id, req)
    {
        Ok(app) => (StatusCode::OK, Json(app)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn publish_to_press_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(app_id): Path<String>,
    Json(req): Json<PublishCmsRequest>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    if let Err(e) = crate::ui::cms_site_resolver::check_cms_app_mutable(
        &fabric,
        &tenant_id,
        &app_id,
        "cms.app.publish",
    ) {
        return map_error(e);
    }
    match fabric.cms_bridge.publish_to_press(&tenant_id, &app_id, req) {
        Ok(app) => (StatusCode::OK, Json(app)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn unpublish_from_press_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(app_id): Path<String>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    if let Err(e) = crate::ui::cms_site_resolver::check_cms_app_mutable(
        &fabric,
        &tenant_id,
        &app_id,
        "cms.app.unpublish",
    ) {
        return map_error(e);
    }
    match fabric.cms_bridge.unpublish_from_press(&tenant_id, &app_id) {
        Ok(app) => (StatusCode::OK, Json(app)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn get_published_site_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    match get_published_live_from_headers(&fabric, &headers, &slug, "cms.site.serve") {
        Ok((_, app)) => (StatusCode::OK, Json(app)).into_response(),
        Err(e) => map_error(e),
    }
}

fn visitor_fingerprint(headers: &HeaderMap) -> String {
    let ip = headers
        .get("x-forwarded-for")
        .or_else(|| headers.get("cf-connecting-ip"))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("local");
    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown");
    format!("{ip}|{ua}")
}

fn referrer_header(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::REFERER).and_then(|v| v.to_str().ok())
}

async fn get_site_preview_html_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Query(query): Query<SitePageQuery>,
) -> Response {
    let viewer_tenant = extract_principal_with_permission(&headers, &fabric, "accounts:read")
        .ok()
        .map(|p| p.tenant_id);
    match crate::ui::cms_site_resolver::get_published_live_by_slug(
        &fabric,
        &slug,
        viewer_tenant.as_deref(),
        "cms.site.preview",
    ) {
        Ok(app) => {
            let base_href = format!("/v1/cms/sites/{slug}/preview");
            let page_req = query
                .page
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let status = match page_req {
                Some(s) if !app.pages.iter().any(|p| p.slug == s) => StatusCode::NOT_FOUND,
                _ => {
                    let _ = fabric.cms_bridge.record_site_visit(
                        &slug,
                        page_req.unwrap_or("overview"),
                        &visitor_fingerprint(&headers),
                        referrer_header(&headers),
                        None,
                        viewer_tenant.as_deref(),
                    );
                    StatusCode::OK
                }
            };
            let accept_lang = headers
                .get(header::ACCEPT_LANGUAGE)
                .and_then(|v| v.to_str().ok());
            ssr_html_response(
                status,
                render_published_site_html_with_locale(
                    &app,
                    page_req,
                    Some(&base_href),
                    query.lang.as_deref(),
                    accept_lang,
                ),
                None,
            )
        }
        Err(e) => map_error(e),
    }
}

async fn get_site_page_preview_html_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((slug, page_slug)): Path<(String, String)>,
    Query(query): Query<SitePageQuery>,
) -> Response {
    let viewer_tenant = extract_principal_with_permission(&headers, &fabric, "accounts:read")
        .ok()
        .map(|p| p.tenant_id);
    match crate::ui::cms_site_resolver::get_published_live_by_slug(
        &fabric,
        &slug,
        viewer_tenant.as_deref(),
        "cms.site.preview",
    ) {
        Ok(app) => {
            let base_href = format!("/v1/cms/sites/{slug}/preview");
            let status = if app.pages.iter().any(|p| p.slug == page_slug) {
                let _ = fabric.cms_bridge.record_site_visit(
                    &slug,
                    &page_slug,
                    &visitor_fingerprint(&headers),
                    referrer_header(&headers),
                    None,
                    viewer_tenant.as_deref(),
                );
                StatusCode::OK
            } else {
                StatusCode::NOT_FOUND
            };
            let accept_lang = headers
                .get(header::ACCEPT_LANGUAGE)
                .and_then(|v| v.to_str().ok());
            ssr_html_response(
                status,
                render_published_site_html_with_locale(
                    &app,
                    Some(&page_slug),
                    Some(&base_href),
                    query.lang.as_deref(),
                    accept_lang,
                ),
                None,
            )
        }
        Err(e) => map_error(e),
    }
}

async fn get_site_bio_html_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Query(via_q): Query<ViaQuery>,
) -> Response {
    let viewer_tenant = extract_principal_with_permission(&headers, &fabric, "accounts:read")
        .ok()
        .map(|p| p.tenant_id);
    match crate::ui::cms_site_resolver::get_published_live_by_slug(
        &fabric,
        &slug,
        viewer_tenant.as_deref(),
        "cms.site.bio",
    ) {
        Ok(app) => {
            let _ = fabric.cms_bridge.record_site_visit(
                &slug,
                "bio",
                &visitor_fingerprint(&headers),
                referrer_header(&headers),
                via_q.via.as_deref(),
                viewer_tenant.as_deref(),
            );
            let base_href = format!("/v1/cms/sites/{slug}/preview");
            let accept_lang = headers
                .get(header::ACCEPT_LANGUAGE)
                .and_then(|v| v.to_str().ok());
            ssr_html_response(
                StatusCode::OK,
                render_link_in_bio_html_with_locale(
                    &app,
                    &slug,
                    Some(&base_href),
                    via_q.lang.as_deref(),
                    accept_lang,
                ),
                Some("no-store"),
            )
        }
        Err(e) => map_error(e),
    }
}

async fn track_bio_link_redirect_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((slug, link_id)): Path<(String, String)>,
    Query(via_q): Query<ViaQuery>,
) -> Response {
    let viewer_tenant = extract_principal_with_permission(&headers, &fabric, "accounts:read")
        .ok()
        .map(|p| p.tenant_id);
    if let Err(e) = crate::ui::cms_site_resolver::verify_published_slug_liveness(
        &fabric,
        &slug,
        viewer_tenant.as_deref(),
        "cms.site.link_redirect",
    ) {
        return map_error(e);
    }
    match fabric.cms_bridge.record_bio_link_click(
        &slug,
        &link_id,
        &visitor_fingerprint(&headers),
        via_q.via.as_deref(),
        viewer_tenant.as_deref(),
    ) {
        Ok(target_url) => (
            StatusCode::FOUND,
            [
                (header::LOCATION, target_url),
                (header::CACHE_CONTROL, "no-store".to_string()),
            ],
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn get_site_admin_analytics_html_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    let viewer_tenant =
        extract_principal_with_permission(&headers, &fabric, "accounts:read").map(|p| p.tenant_id);
    let portal_tok = headers
        .get("x-portal-token")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let viewer_tid_ref = viewer_tenant.as_ref().ok().map(String::as_str);
    if viewer_tid_ref.is_none() && portal_tok.is_none() {
        return map_error(viewer_tenant.err().unwrap_or(FabricError::Unauthorized));
    }
    let app = match crate::ui::cms_site_resolver::get_published_live_by_slug(
        &fabric,
        &slug,
        viewer_tid_ref,
        "cms.site.admin_analytics",
    ) {
        Ok(a) => a,
        Err(e) => return map_error(e),
    };
    let is_owning_tenant = viewer_tid_ref.is_some_and(|tid| tid == app.tenant_id);
    if !is_owning_tenant {
        let Some(ref ptok) = portal_tok else {
            return map_error(FabricError::Forbidden(
                "admin analytics require owning tenant or authorized staff".to_string(),
            ));
        };
        let me = match fabric.cms_ops.get_auth_me(&app.app_id, ptok) {
            Ok(u) => u,
            Err(e) => return map_error(e),
        };
        let staff_ok = crate::domain::cms::authorize_staff(
            &me.user,
            crate::domain::cms::CmsPermission::CatalogRead,
        )
        .or_else(|_| {
            crate::domain::cms::authorize_staff(
                &me.user,
                crate::domain::cms::CmsPermission::AuditRead,
            )
        });
        if let Err(e) = staff_ok {
            return map_error(e);
        }
    }
    match fabric
        .cms_bridge
        .get_site_analytics_by_slug(&slug, Some(app.tenant_id.as_str()))
    {
        Ok(analytics) => ssr_html_response(
            StatusCode::OK,
            render_admin_analytics_html(&app, &analytics),
            Some("private, no-store"),
        ),
        Err(e) => map_error(e),
    }
}

async fn get_app_analytics_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(app_id): Path<String>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:read") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    match fabric.cms_bridge.get_site_analytics(&tenant_id, &app_id) {
        Ok(analytics) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(analytics),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

pub(crate) fn is_valid_host_header(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && !host.contains("..")
        && !host.starts_with(['.', '-', ':'])
        && host.bytes().any(|b| b.is_ascii_alphanumeric())
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':' | b'[' | b']'))
}

pub(crate) fn trust_forwarded_host() -> bool {
    std::env::var("GALXAI_TRUST_FORWARDED_HOST")
        .map(|v| matches!(v.trim(), "1" | "true" | "TRUE"))
        .unwrap_or(false)
}

fn request_origin(headers: &HeaderMap, app: &crate::domain::cms::CmsAppRecord) -> String {
    let forwarded_host = if trust_forwarded_host() {
        headers.get("x-forwarded-host")
    } else {
        None
    };
    if let Some(host) = forwarded_host
        .or_else(|| headers.get(header::HOST))
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|h| is_valid_host_header(h))
    {
        let forwarded_proto = if trust_forwarded_host() {
            headers
                .get("x-forwarded-proto")
                .and_then(|v| v.to_str().ok())
                .filter(|p| *p == "http" || *p == "https")
        } else {
            None
        };
        let proto = forwarded_proto.unwrap_or_else(|| {
            if host.starts_with("localhost") || host.starts_with("127.0.0.1") {
                "http"
            } else {
                "https"
            }
        });
        return format!("{proto}://{host}");
    }
    app.published
        .as_ref()
        .map(|p| p.published_url.trim_end_matches('/').to_string())
        .unwrap_or_else(|| "https://heav3ns.dev".to_string())
}

async fn get_site_bio_qr_svg_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Query(query): Query<BioQrQuery>,
) -> Response {
    let viewer_tenant = extract_principal_with_permission(&headers, &fabric, "accounts:read")
        .ok()
        .map(|p| p.tenant_id);
    let app = match crate::ui::cms_site_resolver::get_published_live_by_slug(
        &fabric,
        &slug,
        viewer_tenant.as_deref(),
        "cms.site.qr",
    ) {
        Ok(a) => a,
        Err(e) => return map_error(e),
    };

    let origin = request_origin(&headers, &app);
    let target_url = if let Some(link_id) = query
        .link
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let links = crate::domain::cms::extract_bio_links_from_pages(&app.pages);
        let Some(found) = links.into_iter().find(|l| l.id == link_id) else {
            return map_error(FabricError::ArtifactNotFound(format!(
                "bio link '{link_id}'"
            )));
        };
        if query.mode.as_deref() == Some("tracked") && !found.url.starts_with("mailto:") {
            format!("{origin}/v1/cms/sites/{slug}/go/{link_id}?via=qr")
        } else {
            found.url
        }
    } else if query.mode.as_deref() == Some("tracked") {
        format!("{origin}/v1/cms/sites/{slug}/bio?via=qr")
    } else {
        format!("{origin}/v1/cms/sites/{slug}/bio")
    };

    let etag = format!(
        "\"{}\"",
        &crate::plumbing::crypto::sha256_hex(target_url.as_bytes())[..16]
    );
    if headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|m| m.trim() == etag)
    {
        return (
            StatusCode::NOT_MODIFIED,
            [
                (header::ETAG, etag),
                (header::CACHE_CONTROL, "private, no-store".to_string()),
                (header::VARY, "Host, X-Forwarded-Host".to_string()),
            ],
        )
            .into_response();
    }

    let svg = crate::plumbing::render_qr_svg(&target_url, 240);
    (
        StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                "image/svg+xml; charset=utf-8".to_string(),
            ),
            (header::CACHE_CONTROL, "private, no-store".to_string()),
            (header::VARY, "Host, X-Forwarded-Host".to_string()),
            (header::ETAG, etag),
        ],
        svg,
    )
        .into_response()
}

async fn get_site_bio_vcard_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    let (_, app) = match get_published_live_from_headers(&fabric, &headers, &slug, "cms.site.qr") {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    let origin = request_origin(&headers, &app);
    let vcf = render_bio_vcard(&app, &slug, &origin);
    let disposition = format!("attachment; filename=\"{slug}.vcf\"");
    (
        StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                "text/vcard; charset=utf-8".to_string(),
            ),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        vcf,
    )
        .into_response()
}

async fn get_site_feed_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    let (viewer_tenant, _) =
        match verify_published_slug_from_headers(&fabric, &headers, &slug, "cms.site.feed") {
            Ok(v) => v,
            Err(e) => return map_error(e),
        };
    match fabric
        .cms_bridge
        .get_syndication_feed(&slug, viewer_tenant.as_deref())
    {
        Ok(feed) => (StatusCode::OK, Json(json!(feed))).into_response(),
        Err(e) => map_error(e),
    }
}

async fn resolve_site_by_host_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(host): Path<String>,
) -> Response {
    let viewer_tenant = optional_viewer_tenant(&headers, &fabric);
    match resolve_live_site_by_host(
        &fabric,
        &host,
        viewer_tenant.as_deref(),
        "cms.site.resolve_host",
    ) {
        Ok(app) => (StatusCode::OK, Json(app)).into_response(),
        Err(e) => map_error(e),
    }
}
