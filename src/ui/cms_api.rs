// [LAYER: UI]
//! Multi-tenant CMS HTTP endpoints bridging GALXAI API to `HEAV3NS-PRESS` & `HEAV3NS-MICRO`.

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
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
