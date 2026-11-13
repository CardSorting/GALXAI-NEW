// [LAYER: UI]
//! Multi-tenant CMS HTTP endpoints bridging GALXAI API to `HEAV3NS-PRESS` & `HEAV3NS-MICRO`.

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde_json::json;

use crate::api::{extract_tenant, map_error};
use crate::domain::cms::{CreateCmsAppRequest, MicroUpdateRequest, PublishCmsRequest};
use crate::domain::FabricError;
use crate::execution::HeavensFabric;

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
        .route("/v1/cms/sites/:slug", get(get_published_site_handler))
        .route("/v1/cms/sites/:slug/feed.json", get(get_site_feed_handler))
        .route("/v1/cms/resolve/:host", get(resolve_site_by_host_handler))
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

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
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

    let wants_json = headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|a| a.contains("application/json"));
    if wants_json {
        return (StatusCode::OK, Json(app)).into_response();
    }

    let canonical_url = app
        .published
        .as_ref()
        .map(|p| p.published_url.as_str())
        .unwrap_or("");
    let pages_html: String = app
        .pages
        .iter()
        .map(|p| {
            let body = p
                .body
                .iter()
                .map(|para| format!("<p>{}</p>", escape_html(para)))
                .collect::<Vec<_>>()
                .join("\n");
            format!(
                "<article data-slug=\"{}\"><h2>{}</h2><p>{}</p>{}</article>",
                escape_html(&p.slug),
                escape_html(&p.title),
                escape_html(&p.summary),
                body
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    let html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"/><title>{}</title><link rel=\"canonical\" href=\"{}\"/><meta name=\"generator\" content=\"HEAV3NS-PRESS + HEAV3NS-MICRO\"/></head><body><main><h1>{}</h1><p>{}</p>{}</main></body></html>",
        escape_html(&app.name),
        escape_html(canonical_url),
        escape_html(&app.name),
        escape_html(&app.description),
        pages_html
    );

    (StatusCode::OK, Html(html)).into_response()
}
