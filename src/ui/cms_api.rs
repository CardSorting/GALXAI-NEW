// [LAYER: UI]
//! Multi-tenant CMS HTTP endpoints bridging GALXAI API to `HEAV3NS-PRESS` & `HEAV3NS-MICRO`.

use axum::{
    extract::{OriginalUri, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;

use crate::api::{extract_tenant, map_error};
use crate::domain::cms::{CreateCmsAppRequest, MicroUpdateRequest, PublishCmsRequest};
use crate::domain::FabricError;
use crate::execution::HeavensFabric;
use crate::ui::cms_bio_renderer::{
    render_admin_analytics_html, render_bio_vcard, render_link_in_bio_html_with_locale,
};
use crate::ui::cms_feeds::{
    render_atom_xml, render_llms_txt, render_robots_txt, render_rss_xml, render_sitemap_xml,
};
use crate::ui::cms_renderer::{
    extract_site_title_and_subtitle, render_published_site_html_with_locale,
};

#[derive(Debug, Default, Deserialize)]
pub struct SitePageQuery {
    pub page: Option<String>,
    pub lang: Option<String>,
}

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
            get(get_site_sitemap_handler),
        )
        .route(
            "/v1/cms/sites/:slug/robots.txt",
            get(get_site_robots_handler),
        )
        .route("/v1/cms/sites/:slug/atom.xml", get(get_site_atom_handler))
        .route("/v1/cms/sites/:slug/rss.xml", get(get_site_rss_handler))
        .route("/v1/cms/sites/:slug/llms.txt", get(get_site_llms_handler))
        .route("/v1/cms/resolve/:host", get(resolve_site_by_host_handler))
        .merge(crate::ui::cms_chat_api::cms_chat_router())
}

async fn create_cms_app_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(req): Json<CreateCmsAppRequest>,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };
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
        Ok(app) => (StatusCode::CREATED, Json(app)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn list_cms_apps_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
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
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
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
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };
    match fabric.cms_bridge.delete_app(&tenant_id, &app_id) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => map_error(e),
    }
}

async fn apply_micro_update_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(app_id): Path<String>,
    Json(req): Json<MicroUpdateRequest>,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };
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
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };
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
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };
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
    let viewer_tenant = extract_tenant(&headers, &fabric).ok();
    match fabric
        .cms_bridge
        .get_published_by_slug(&slug, viewer_tenant.as_deref())
    {
        Ok(app) => (StatusCode::OK, Json(app)).into_response(),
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
    let viewer_tenant = extract_tenant(&headers, &fabric).ok();
    match fabric
        .cms_bridge
        .get_published_by_slug(&slug, viewer_tenant.as_deref())
    {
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
                    );
                    StatusCode::OK
                }
            };
            let accept_lang = headers
                .get(header::ACCEPT_LANGUAGE)
                .and_then(|v| v.to_str().ok());
            (
                status,
                render_published_site_html_with_locale(
                    &app,
                    page_req,
                    Some(&base_href),
                    query.lang.as_deref(),
                    accept_lang,
                ),
            )
                .into_response()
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
    let viewer_tenant = extract_tenant(&headers, &fabric).ok();
    match fabric
        .cms_bridge
        .get_published_by_slug(&slug, viewer_tenant.as_deref())
    {
        Ok(app) => {
            let base_href = format!("/v1/cms/sites/{slug}/preview");
            let status = if app.pages.iter().any(|p| p.slug == page_slug) {
                let _ = fabric.cms_bridge.record_site_visit(
                    &slug,
                    &page_slug,
                    &visitor_fingerprint(&headers),
                    referrer_header(&headers),
                    None,
                );
                StatusCode::OK
            } else {
                StatusCode::NOT_FOUND
            };
            let accept_lang = headers
                .get(header::ACCEPT_LANGUAGE)
                .and_then(|v| v.to_str().ok());
            (
                status,
                render_published_site_html_with_locale(
                    &app,
                    Some(&page_slug),
                    Some(&base_href),
                    query.lang.as_deref(),
                    accept_lang,
                ),
            )
                .into_response()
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
    let viewer_tenant = extract_tenant(&headers, &fabric).ok();
    match fabric
        .cms_bridge
        .get_published_by_slug(&slug, viewer_tenant.as_deref())
    {
        Ok(app) => {
            let _ = fabric.cms_bridge.record_site_visit(
                &slug,
                "bio",
                &visitor_fingerprint(&headers),
                referrer_header(&headers),
                via_q.via.as_deref(),
            );
            let base_href = format!("/v1/cms/sites/{slug}/preview");
            let accept_lang = headers
                .get(header::ACCEPT_LANGUAGE)
                .and_then(|v| v.to_str().ok());
            (
                StatusCode::OK,
                [(header::CACHE_CONTROL, "no-store")],
                render_link_in_bio_html_with_locale(
                    &app,
                    &slug,
                    Some(&base_href),
                    via_q.lang.as_deref(),
                    accept_lang,
                ),
            )
                .into_response()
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
    match fabric.cms_bridge.record_bio_link_click(
        &slug,
        &link_id,
        &visitor_fingerprint(&headers),
        via_q.via.as_deref(),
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
    let viewer_tenant = extract_tenant(&headers, &fabric).ok();
    let app = match fabric
        .cms_bridge
        .get_published_by_slug(&slug, viewer_tenant.as_deref())
    {
        Ok(a) => a,
        Err(e) => return map_error(e),
    };
    match fabric
        .cms_bridge
        .get_site_analytics_by_slug(&slug, viewer_tenant.as_deref())
    {
        Ok(analytics) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            render_admin_analytics_html(&app, &analytics),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn get_app_analytics_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(app_id): Path<String>,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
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

fn is_valid_host_header(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && !host.contains("..")
        && !host.starts_with(['.', '-', ':'])
        && host.bytes().any(|b| b.is_ascii_alphanumeric())
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':' | b'[' | b']'))
}

fn request_origin(headers: &HeaderMap, app: &crate::domain::cms::CmsAppRecord) -> String {
    if let Some(host) = headers
        .get("x-forwarded-host")
        .or_else(|| headers.get(header::HOST))
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|h| is_valid_host_header(h))
    {
        let proto = headers
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok())
            .filter(|p| *p == "http" || *p == "https")
            .unwrap_or_else(|| {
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
    let viewer_tenant = extract_tenant(&headers, &fabric).ok();
    let app = match fabric
        .cms_bridge
        .get_published_by_slug(&slug, viewer_tenant.as_deref())
    {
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
                (header::CACHE_CONTROL, "public, max-age=60".to_string()),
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
            (header::CACHE_CONTROL, "public, max-age=60".to_string()),
            (
                header::VARY,
                "Host, X-Forwarded-Host, X-Forwarded-Proto".to_string(),
            ),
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
    let viewer_tenant = extract_tenant(&headers, &fabric).ok();
    let app = match fabric
        .cms_bridge
        .get_published_by_slug(&slug, viewer_tenant.as_deref())
    {
        Ok(a) => a,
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
    let viewer_tenant = extract_tenant(&headers, &fabric).ok();
    match fabric
        .cms_bridge
        .get_syndication_feed(&slug, viewer_tenant.as_deref())
    {
        Ok(feed) => (StatusCode::OK, Json(json!(feed))).into_response(),
        Err(e) => map_error(e),
    }
}

#[derive(Clone, Copy)]
enum DiscoveryAssetKind {
    SitemapXml,
    RobotsTxt,
    AtomXml,
    RssXml,
    LlmsTxt,
}

fn render_discovery_asset(
    kind: DiscoveryAssetKind,
    app: &crate::domain::cms::CmsAppRecord,
    feed_prefix: Option<&str>,
) -> Response {
    let (site_title, site_subtitle) = extract_site_title_and_subtitle(app);
    let (content_type, body) = match kind {
        DiscoveryAssetKind::SitemapXml => {
            ("application/xml; charset=utf-8", render_sitemap_xml(app))
        }
        DiscoveryAssetKind::RobotsTxt => (
            "text/plain; charset=utf-8",
            render_robots_txt(app, feed_prefix),
        ),
        DiscoveryAssetKind::AtomXml => (
            "application/atom+xml; charset=utf-8",
            render_atom_xml(app, &site_title, &site_subtitle),
        ),
        DiscoveryAssetKind::RssXml => (
            "application/rss+xml; charset=utf-8",
            render_rss_xml(app, &site_title, &site_subtitle),
        ),
        DiscoveryAssetKind::LlmsTxt => (
            "text/plain; charset=utf-8",
            render_llms_txt(app, &site_title, &site_subtitle, feed_prefix),
        ),
    };
    (StatusCode::OK, [(header::CONTENT_TYPE, content_type)], body).into_response()
}

async fn handle_site_discovery(
    fabric: &HeavensFabric,
    headers: &HeaderMap,
    slug: &str,
    kind: DiscoveryAssetKind,
) -> Response {
    let viewer_tenant = extract_tenant(headers, fabric).ok();
    match fabric
        .cms_bridge
        .get_published_by_slug(slug, viewer_tenant.as_deref())
    {
        Ok(app) => {
            let prefix = format!("/v1/cms/sites/{slug}");
            render_discovery_asset(kind, &app, Some(&prefix))
        }
        Err(e) => map_error(e),
    }
}

async fn get_site_sitemap_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    handle_site_discovery(&fabric, &headers, &slug, DiscoveryAssetKind::SitemapXml).await
}

async fn get_site_robots_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    handle_site_discovery(&fabric, &headers, &slug, DiscoveryAssetKind::RobotsTxt).await
}

async fn get_site_atom_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    handle_site_discovery(&fabric, &headers, &slug, DiscoveryAssetKind::AtomXml).await
}

async fn get_site_rss_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    handle_site_discovery(&fabric, &headers, &slug, DiscoveryAssetKind::RssXml).await
}

async fn get_site_llms_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    handle_site_discovery(&fabric, &headers, &slug, DiscoveryAssetKind::LlmsTxt).await
}

async fn resolve_site_by_host_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(host): Path<String>,
) -> Response {
    let viewer_tenant = extract_tenant(&headers, &fabric).ok();
    match fabric
        .cms_bridge
        .resolve_site_by_host(&host, viewer_tenant.as_deref())
    {
        Ok(app) => (StatusCode::OK, Json(app)).into_response(),
        Err(e) => map_error(e),
    }
}

fn is_control_plane_host(host_only: &str) -> bool {
    host_only.is_empty()
        || host_only == "localhost"
        || host_only == "127.0.0.1"
        || host_only == "::1"
        || host_only == crate::domain::cms::PARENT_CMS_DOMAIN
        || host_only == format!("www.{}", crate::domain::cms::PARENT_CMS_DOMAIN)
        || host_only == format!("api.{}", crate::domain::cms::PARENT_CMS_DOMAIN)
}

/// Host-based multi-tenant site serving fallback for `<slug>.galx.ai` and registered custom domains.
pub async fn serve_published_host_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    Query(query): Query<SitePageQuery>,
) -> Response {
    let raw_host = headers
        .get("x-forwarded-host")
        .or_else(|| headers.get(header::HOST))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(',')
        .next()
        .unwrap_or("")
        .trim();

    let host_only = raw_host
        .split(':')
        .next()
        .unwrap_or("")
        .trim_end_matches('.')
        .to_ascii_lowercase();

    if is_control_plane_host(&host_only) {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "not_found", "code": "not_found" })),
        )
            .into_response();
    }

    let viewer_tenant = extract_tenant(&headers, &fabric).ok();
    let app = match fabric
        .cms_bridge
        .resolve_site_by_host(raw_host, viewer_tenant.as_deref())
    {
        Ok(app) => app,
        Err(e) => return map_error(e),
    };

    let req_path = uri.path();
    let host_asset = match req_path {
        "/sitemap.xml" => Some(DiscoveryAssetKind::SitemapXml),
        "/robots.txt" => Some(DiscoveryAssetKind::RobotsTxt),
        "/atom.xml" => Some(DiscoveryAssetKind::AtomXml),
        "/rss.xml" => Some(DiscoveryAssetKind::RssXml),
        "/llms.txt" => Some(DiscoveryAssetKind::LlmsTxt),
        _ => None,
    };
    if let Some(kind) = host_asset {
        return render_discovery_asset(kind, &app, None);
    }

    let wants_json = headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|a| a.contains("application/json"));
    if wants_json {
        return (StatusCode::OK, Json(app)).into_response();
    }

    let path_page = req_path
        .strip_prefix("/pages/")
        .map(|s| s.trim_matches('/'))
        .filter(|s| !s.is_empty());
    let page_req = path_page.or_else(|| {
        query
            .page
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    });
    let status = match page_req {
        Some(s) if !app.pages.iter().any(|p| p.slug == s) => StatusCode::NOT_FOUND,
        _ => StatusCode::OK,
    };
    let accept_lang = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok());
    (
        status,
        render_published_site_html_with_locale(
            &app,
            page_req,
            None,
            query.lang.as_deref(),
            accept_lang,
        ),
    )
        .into_response()
}
