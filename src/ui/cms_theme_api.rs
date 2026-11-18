// [LAYER: UI]
//! HTTP endpoints for microsite theme discovery, clustering, ML recommendation,
//! non-destructive live preview, application, token overrides, and rollback.

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;

use crate::api::map_error;
use crate::domain::cms::{
    ApplySiteThemeRequest, PreviewSiteThemeRequest, RollbackSiteThemeRequest, ThemeCatalogQuery,
    ThemeManifest, ThemeRecommendationRequest, ThemeUserOverrides,
};
use crate::domain::FabricError;
use crate::execution::HeavensFabric;
use crate::ui::auth_api::extract_principal_with_permission;
use crate::ui::cms_host::ssr_html_response;
use crate::ui::cms_renderer::render_published_site_html_with_locale;
use crate::ui::cms_site_resolver::{check_cms_app_mutable, optional_viewer_tenant};
use crate::ui::cms_theme_community_api::{
    create_theme_review_handler, delete_theme_comment_handler, get_favorites_handler,
    get_theme_community_handler, mark_comment_helpful_handler, set_theme_favorite_handler,
    set_theme_vote_handler,
};

#[derive(Debug, Default, Deserialize)]
pub struct ThemePreviewQuery {
    pub version: Option<String>,
    pub page: Option<String>,
    pub lang: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ThemeVersionQuery {
    pub version: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ThemeClusterQuery {
    pub k: Option<usize>,
}

pub fn cms_theme_router() -> Router<HeavensFabric> {
    Router::new()
        .route(
            "/v1/cms/themes",
            get(list_themes_handler).post(register_tenant_theme_handler),
        )
        .route("/v1/cms/themes/clusters", get(get_theme_clusters_handler))
        .route(
            "/v1/cms/themes/marketplace",
            get(get_theme_marketplace_handler),
        )
        .route("/v1/cms/themes/favorites", get(get_favorites_handler))
        .route("/v1/cms/themes/recommend", post(recommend_themes_handler))
        .route("/v1/cms/themes/:theme_id", get(get_theme_handler))
        .route(
            "/v1/cms/themes/:theme_id/community",
            get(get_theme_community_handler),
        )
        .route(
            "/v1/cms/themes/:theme_id/reaction",
            post(set_theme_vote_handler),
        )
        .route(
            "/v1/cms/themes/:theme_id/favorite",
            post(set_theme_favorite_handler),
        )
        .route(
            "/v1/cms/themes/:theme_id/comments",
            post(create_theme_review_handler),
        )
        .route(
            "/v1/cms/themes/:theme_id/comments/:comment_id/helpful",
            post(mark_comment_helpful_handler),
        )
        .route(
            "/v1/cms/themes/:theme_id/comments/:comment_id",
            delete(delete_theme_comment_handler),
        )
        .route(
            "/v1/cms/themes/:theme_id/preview",
            get(preview_standalone_theme_handler),
        )
        .route("/v1/cms/apps/:app_id/theme", get(get_app_theme_handler))
        .route(
            "/v1/cms/apps/:app_id/theme/preview",
            post(preview_app_theme_handler),
        )
        .route(
            "/v1/cms/apps/:app_id/theme/apply",
            post(apply_app_theme_handler),
        )
        .route(
            "/v1/cms/apps/:app_id/theme/overrides",
            patch(patch_app_theme_overrides_handler),
        )
        .route(
            "/v1/cms/apps/:app_id/theme/rollback",
            post(rollback_app_theme_handler),
        )
}

async fn list_themes_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Query(query): Query<ThemeCatalogQuery>,
) -> Response {
    let viewer = optional_viewer_tenant(&headers, &fabric);
    let (themes, pagination, community_summaries) =
        fabric.list_cms_themes_paginated(viewer.as_deref(), &query);
    (
        StatusCode::OK,
        Json(json!({
            "themes": themes,
            "pagination": pagination,
            "community_summaries": community_summaries
        })),
    )
        .into_response()
}

async fn register_tenant_theme_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(manifest): Json<ThemeManifest>,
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
    match fabric
        .cms_themes
        .register_tenant_theme(&tenant_id, manifest)
    {
        Ok(saved) => (StatusCode::CREATED, Json(saved)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn get_theme_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(theme_id): Path<String>,
    Query(query): Query<ThemeVersionQuery>,
) -> Response {
    let viewer = optional_viewer_tenant(&headers, &fabric);
    match fabric
        .cms_themes
        .get_theme(viewer.as_deref(), &theme_id, query.version.as_deref())
    {
        Ok(manifest) => {
            let versions: Vec<String> = fabric
                .cms_themes
                .list_theme_versions(viewer.as_deref(), &theme_id)
                .into_iter()
                .map(|m| m.version)
                .collect();
            (
                StatusCode::OK,
                Json(json!({ "theme": manifest, "versions": versions })),
            )
                .into_response()
        }
        Err(e) => map_error(e),
    }
}

async fn preview_standalone_theme_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(theme_id): Path<String>,
    Query(query): Query<ThemePreviewQuery>,
) -> Response {
    let viewer = optional_viewer_tenant(&headers, &fabric);
    let accept_lang = headers
        .get(axum::http::header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok());
    match fabric.preview_standalone_theme_app(
        viewer.as_deref(),
        &theme_id,
        query.version.as_deref(),
    ) {
        Ok(app) => {
            let base_href = format!("/v1/cms/themes/{theme_id}/preview");
            let html = render_published_site_html_with_locale(
                &app,
                query.page.as_deref(),
                Some(&base_href),
                query.lang.as_deref(),
                accept_lang,
            );
            ssr_html_response(StatusCode::OK, html, Some("no-store"))
        }
        Err(e) => map_error(e),
    }
}

async fn get_theme_clusters_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Query(query): Query<ThemeClusterQuery>,
) -> Response {
    let viewer = optional_viewer_tenant(&headers, &fabric);
    let k = query.k.unwrap_or(3);
    let (clusters, silhouette_score) = fabric.get_theme_clusters(viewer.as_deref(), k);
    (
        StatusCode::OK,
        Json(json!({
            "k": clusters.len(),
            "silhouette_score": silhouette_score,
            "clusters": clusters,
        })),
    )
        .into_response()
}

async fn get_theme_marketplace_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
) -> Response {
    let viewer = optional_viewer_tenant(&headers, &fabric);
    let overview = fabric.get_theme_marketplace_overview(viewer.as_deref());
    (StatusCode::OK, Json(overview)).into_response()
}

async fn recommend_themes_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(req): Json<ThemeRecommendationRequest>,
) -> Response {
    let viewer = optional_viewer_tenant(&headers, &fabric);
    match fabric.recommend_themes_for_request(viewer.as_deref(), req) {
        Ok(recommendations) => (
            StatusCode::OK,
            Json(json!({ "recommendations": recommendations })),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn get_app_theme_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(app_id): Path<String>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:read") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    match fabric.resolve_app_theme_state(&tenant_id, &app_id) {
        Ok(state) => (StatusCode::OK, Json(state)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn preview_app_theme_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(app_id): Path<String>,
    Json(req): Json<PreviewSiteThemeRequest>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:read") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    let accept_lang = headers
        .get(axum::http::header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok());
    let page_slug = req.page_slug.clone();
    let lang = req.lang.clone();
    match fabric.preview_theme_on_existing_app(&tenant_id, &app_id, req) {
        Ok((preview_app, compatibility)) => {
            let html = render_published_site_html_with_locale(
                &preview_app,
                page_slug.as_deref(),
                None,
                lang.as_deref(),
                accept_lang,
            );
            let binding = preview_app.theme_binding.as_ref();
            (
                StatusCode::OK,
                Json(json!({
                    "app_id": preview_app.app_id,
                    "theme_id": binding.map(|b| b.theme_id.as_str()).unwrap_or(""),
                    "theme_version": binding.map(|b| b.theme_version.as_str()).unwrap_or(""),
                    "compatibility": compatibility,
                    "page_count": preview_app.pages.len(),
                    "html": html.0,
                })),
            )
                .into_response()
        }
        Err(e) => map_error(e),
    }
}

async fn apply_app_theme_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(app_id): Path<String>,
    Json(req): Json<ApplySiteThemeRequest>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    if let Err(e) = check_cms_app_mutable(&fabric, &tenant_id, &app_id, "cms.app.theme.apply") {
        return map_error(e);
    }
    match fabric.apply_theme_to_app(&tenant_id, &app_id, req) {
        Ok(app) => (StatusCode::OK, Json(app)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn patch_app_theme_overrides_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(app_id): Path<String>,
    Json(patch): Json<ThemeUserOverrides>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    if let Err(e) = check_cms_app_mutable(&fabric, &tenant_id, &app_id, "cms.app.theme.override") {
        return map_error(e);
    }
    match fabric.update_app_theme_overrides(&tenant_id, &app_id, patch) {
        Ok(app) => (StatusCode::OK, Json(app)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn rollback_app_theme_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(app_id): Path<String>,
    Json(req): Json<RollbackSiteThemeRequest>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    if let Err(e) = check_cms_app_mutable(&fabric, &tenant_id, &app_id, "cms.app.theme.rollback") {
        return map_error(e);
    }
    match fabric.rollback_app_theme(&tenant_id, &app_id, req) {
        Ok(app) => (StatusCode::OK, Json(app)).into_response(),
        Err(e) => map_error(e),
    }
}
