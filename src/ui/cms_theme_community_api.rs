// [LAYER: UI]
//! HTTP endpoints for marketplace theme favorites, like/dislike reactions,
//! star ratings, threaded reviews/comments, and helpful votes.

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

use crate::api::map_error;
use crate::domain::cms::{
    CreateThemeReviewRequest, SetThemeFavoriteRequest, SetThemeReactionRequest,
};
use crate::execution::HeavensFabric;
use crate::ui::auth_api::extract_principal_with_permission;
use crate::ui::cms_site_resolver::optional_viewer_tenant;

pub(crate) async fn get_favorites_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
) -> Response {
    let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:read") {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match fabric.list_cms_favorite_themes(&principal.tenant_id) {
        Ok(resp) => (StatusCode::OK, Json(resp)).into_response(),
        Err(e) => map_error(e),
    }
}

pub(crate) async fn get_theme_community_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(theme_id): Path<String>,
) -> Response {
    let viewer = optional_viewer_tenant(&headers, &fabric);
    match fabric.get_cms_theme_community(viewer.as_deref(), &theme_id) {
        Ok(detail) => (StatusCode::OK, Json(detail)).into_response(),
        Err(e) => map_error(e),
    }
}

pub(crate) async fn set_theme_vote_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(theme_id): Path<String>,
    Json(req): Json<SetThemeReactionRequest>,
) -> Response {
    let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match fabric.set_cms_theme_vote(&principal.tenant_id, &theme_id, req.vote) {
        Ok(summary) => (StatusCode::OK, Json(json!({ "summary": summary }))).into_response(),
        Err(e) => map_error(e),
    }
}

pub(crate) async fn set_theme_favorite_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(theme_id): Path<String>,
    Json(req): Json<SetThemeFavoriteRequest>,
) -> Response {
    let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match fabric.set_cms_theme_favorite(&principal.tenant_id, &theme_id, req.favorited) {
        Ok(summary) => (StatusCode::OK, Json(json!({ "summary": summary }))).into_response(),
        Err(e) => map_error(e),
    }
}

pub(crate) async fn create_theme_review_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(theme_id): Path<String>,
    Json(req): Json<CreateThemeReviewRequest>,
) -> Response {
    let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match fabric.add_cms_theme_review(&principal.tenant_id, &theme_id, &principal.role_id, req) {
        Ok(review) => (StatusCode::CREATED, Json(json!({ "review": review }))).into_response(),
        Err(e) => map_error(e),
    }
}

pub(crate) async fn mark_comment_helpful_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((theme_id, comment_id)): Path<(String, String)>,
) -> Response {
    let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match fabric.mark_cms_comment_helpful(&principal.tenant_id, &theme_id, &comment_id) {
        Ok(review) => (StatusCode::OK, Json(json!({ "review": review }))).into_response(),
        Err(e) => map_error(e),
    }
}

pub(crate) async fn delete_theme_comment_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((theme_id, comment_id)): Path<(String, String)>,
) -> Response {
    let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match fabric.delete_cms_theme_comment(&principal.tenant_id, &theme_id, &comment_id) {
        Ok(()) => (StatusCode::OK, Json(json!({ "deleted": true }))).into_response(),
        Err(e) => map_error(e),
    }
}
