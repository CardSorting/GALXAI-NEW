// [LAYER: UI]
//! Multi-tenant discovery asset & custom-host HTTP dispatch for published CMS sites.

use axum::{
    extract::{OriginalUri, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::json;

use crate::api::map_error;
use crate::execution::HeavensFabric;
use crate::ui::auth_api::extract_principal_with_permission;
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

#[derive(Clone, Copy)]
pub(crate) enum DiscoveryAssetKind {
    SitemapXml,
    RobotsTxt,
    AtomXml,
    RssXml,
    LlmsTxt,
}

pub(crate) fn ssr_html_response(
    status: StatusCode,
    html: axum::response::Html<String>,
    cache_control: Option<&'static str>,
) -> Response {
    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header("X-Content-Type-Options", "nosniff")
        .header("X-Frame-Options", "SAMEORIGIN")
        .header("Referrer-Policy", "strict-origin-when-cross-origin")
        .header(
            header::CONTENT_SECURITY_POLICY,
            "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: https:; script-src 'self' 'unsafe-inline'; frame-ancestors 'self'; object-src 'none'; base-uri 'self'",
        );
    if let Some(cc) = cache_control {
        builder = builder.header(header::CACHE_CONTROL, cc);
    }
    builder
        .body(axum::body::Body::from(html.0))
        .unwrap_or_else(|_| status.into_response())
}

pub(crate) fn render_discovery_asset(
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

pub(crate) async fn handle_site_discovery(
    fabric: &HeavensFabric,
    headers: &HeaderMap,
    slug: &str,
    kind: DiscoveryAssetKind,
) -> Response {
    let viewer_tenant = extract_principal_with_permission(headers, fabric, "accounts:read")
        .ok()
        .map(|p| p.tenant_id);
    match fabric
        .cms_bridge
        .get_published_by_slug(slug, viewer_tenant.as_deref())
    {
        Ok(app) => {
            if let Err(e) = crate::ui::cms_site_resolver::verify_cms_boundary_liveness(
                fabric,
                &app,
                "cms.site.discovery",
            ) {
                return map_error(e);
            }
            let prefix = format!("/v1/cms/sites/{slug}");
            render_discovery_asset(kind, &app, Some(&prefix))
        }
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
    let forwarded_host = if std::env::var("GALXAI_TRUST_FORWARDED_HOST")
        .map(|v| matches!(v.trim(), "1" | "true" | "TRUE"))
        .unwrap_or(false)
    {
        headers.get("x-forwarded-host")
    } else {
        None
    };
    let raw_host = forwarded_host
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

    let viewer_tenant = extract_principal_with_permission(&headers, &fabric, "accounts:read")
        .ok()
        .map(|p| p.tenant_id);
    let app = match fabric
        .cms_bridge
        .resolve_site_by_host(raw_host, viewer_tenant.as_deref())
    {
        Ok(app) => app,
        Err(e) => return map_error(e),
    };
    if let Err(e) = crate::ui::cms_site_resolver::verify_cms_boundary_liveness(
        &fabric,
        &app,
        "cms.site.host_serve",
    ) {
        return map_error(e);
    }

    let req_path = uri.path();
    let accept_lang = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok());
    if req_path == "/portal" {
        let slug = app
            .published
            .as_ref()
            .map(|p| p.slug.as_str())
            .unwrap_or(&app.app_id);
        return ssr_html_response(
            StatusCode::OK,
            crate::ui::cms_portal_renderer::render_cms_portal_html(
                &app,
                slug,
                query.lang.as_deref(),
                accept_lang,
            ),
            Some("private, no-store"),
        );
    }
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
    ssr_html_response(
        status,
        render_published_site_html_with_locale(
            &app,
            page_req,
            None,
            query.lang.as_deref(),
            accept_lang,
        ),
        None,
    )
}
