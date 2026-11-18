// [LAYER: UI]
//! GALXAI platform self-service sign-up, login, scoped API token management,
//! RBAC route enforcement middleware, and local-safe CORS middleware.

use axum::{
    extract::{Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde_json::json;

use crate::api::{map_error, verify_internal_secret};
use crate::domain::{
    is_public_cms_request, CreateScopedTokenRequest, FabricError, PlatformAuthPrincipal,
    PlatformLoginRequest, PlatformSignupRequest, RevokeTokenRequest,
};
use crate::execution::HeavensFabric;

pub fn auth_router() -> Router<HeavensFabric> {
    Router::new()
        .route("/v1/auth/signup", post(signup_handler))
        .route("/v1/auth/login", post(login_handler))
        .route("/v1/auth/logout", post(logout_handler))
        .route("/v1/auth/me", get(me_handler))
        .route("/v1/auth/roles", get(roles_handler))
        .route(
            "/v1/auth/tokens",
            get(list_tokens_handler).post(issue_token_handler),
        )
        .route("/v1/auth/tokens/revoke", post(revoke_token_handler))
        .route("/v1/auth/audit", get(audit_handler))
}

fn is_loopback_http_origin(origin: &str) -> bool {
    for prefix in ["http://127.0.0.1", "http://localhost"] {
        if let Some(rest) = origin.strip_prefix(prefix) {
            if rest.is_empty() {
                return true;
            }
            if let Some(port) = rest.strip_prefix(':') {
                return !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit());
            }
        }
    }
    false
}

fn resolve_allowed_cors_origin(origin: &str) -> Option<HeaderValue> {
    let is_local = std::env::var("GALXAI_LOCAL")
        .map(|v| matches!(v.trim(), "1" | "true" | "TRUE" | "yes"))
        .unwrap_or(false);
    if is_local && is_loopback_http_origin(origin) {
        return HeaderValue::from_str(origin).ok();
    }
    let is_cf = std::env::var("GALXAI_CLOUDFLARE")
        .map(|v| matches!(v.trim(), "1" | "true" | "TRUE"))
        .unwrap_or(false);
    let configured = std::env::var("GALXAI_CORS_ORIGINS").unwrap_or_else(|_| {
        if is_cf {
            String::new()
        } else {
            "http://localhost:5173,http://127.0.0.1:5173".to_string()
        }
    });
    let entries: Vec<&str> = configured
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if entries.contains(&"*") {
        return Some(HeaderValue::from_static("*"));
    }
    if entries.contains(&origin) {
        return HeaderValue::from_str(origin).ok();
    }
    None
}

pub(crate) async fn cors_middleware(req: Request, next: Next) -> Response {
    let origin = req
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let allowed = origin.as_deref().and_then(resolve_allowed_cors_origin);

    if req.method() == Method::OPTIONS && origin.is_some() {
        let mut resp = StatusCode::NO_CONTENT.into_response();
        if let Some(allow_origin) = allowed {
            let headers = resp.headers_mut();
            headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, allow_origin);
            headers.insert(
                header::ACCESS_CONTROL_ALLOW_METHODS,
                HeaderValue::from_static("GET, POST, PUT, PATCH, DELETE, HEAD, OPTIONS"),
            );
            headers.insert(
                header::ACCESS_CONTROL_ALLOW_HEADERS,
                HeaderValue::from_static(
                    "Authorization, Content-Type, Idempotency-Key, Last-Event-ID, X-GALXAI-Internal-Secret, X-GALXAI-Bypass, X-GALXAI-Single-Flight, X-Portal-Token, X-Cart-Token, X-Visitor-Token, X-Content-Sha256, X-Sha256, Digest",
                ),
            );
            headers.insert(
                header::ACCESS_CONTROL_MAX_AGE,
                HeaderValue::from_static("86400"),
            );
            headers.insert(header::VARY, HeaderValue::from_static("Origin"));
        }
        return resp;
    }

    let mut resp = next.run(req).await;
    if let Some(allow_origin) = allowed {
        let headers = resp.headers_mut();
        headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, allow_origin);
        headers.insert(header::VARY, HeaderValue::from_static("Origin"));
    }
    resp
}

pub(crate) fn extract_bearer_token(headers: &HeaderMap) -> Option<&str> {
    let auth = headers.get("authorization")?.to_str().ok()?;
    auth.strip_prefix("Bearer ")
        .or_else(|| auth.strip_prefix("bearer "))
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

pub(crate) fn extract_principal(
    headers: &HeaderMap,
    fabric: &HeavensFabric,
) -> Result<PlatformAuthPrincipal, FabricError> {
    if verify_internal_secret(headers) {
        if let Some(edge_tenant) = headers
            .get("x-galxai-tenant-id")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.contains(['\r', '\n', ':']))
        {
            let role_id = headers
                .get("x-galxai-role-id")
                .and_then(|v| v.to_str().ok());
            let account_id = headers
                .get("x-galxai-account-id")
                .and_then(|v| v.to_str().ok());
            let permissions_hdr = headers
                .get("x-galxai-permissions")
                .and_then(|v| v.to_str().ok());
            return fabric.principal_for_trusted_edge(
                edge_tenant,
                role_id,
                account_id,
                permissions_hdr,
            );
        }
    }
    let token = extract_bearer_token(headers).ok_or(FabricError::Unauthorized)?;
    fabric.authenticate_principal(token)
}

pub(crate) fn extract_principal_with_permission(
    headers: &HeaderMap,
    fabric: &HeavensFabric,
    required_perm: &str,
) -> Result<PlatformAuthPrincipal, FabricError> {
    let principal = extract_principal(headers, fabric)?;
    if principal.permissions.iter().any(|p| p == required_perm) {
        Ok(principal)
    } else {
        Err(FabricError::Forbidden(format!(
            "role '{}' lacks permission '{required_perm}'",
            principal.role_id
        )))
    }
}

pub(crate) async fn rbac_middleware(
    State(fabric): State<HeavensFabric>,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path();
    let method = req.method().as_str();
    if !path.starts_with("/v1/")
        || path == "/v1/auth/signup"
        || path == "/v1/auth/login"
        || is_public_cms_request(method, path)
    {
        return next.run(req).await;
    }

    if path.starts_with("/v1/cms/sites/")
        && path.ends_with("/admin")
        && req.headers().contains_key("x-portal-token")
        && !req.headers().contains_key(header::AUTHORIZATION)
        && !verify_internal_secret(req.headers())
    {
        return next.run(req).await;
    }

    if path.starts_with("/v1/isolation/")
        && verify_internal_secret(req.headers())
        && !req.headers().contains_key("x-galxai-tenant-id")
    {
        return next.run(req).await;
    }

    let principal = match extract_principal(req.headers(), &fabric) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    if let Err(e) = fabric.authorize_principal_route(&principal, method, path) {
        return map_error(e);
    }
    next.run(req).await
}

async fn signup_handler(
    State(fabric): State<HeavensFabric>,
    Json(req): Json<PlatformSignupRequest>,
) -> Response {
    let fabric_c = fabric.clone();
    match tokio::task::spawn_blocking(move || fabric_c.auth_signup(req)).await {
        Ok(Ok(session)) => (
            StatusCode::CREATED,
            [(header::CACHE_CONTROL, "no-store")],
            Json(session),
        )
            .into_response(),
        Ok(Err(e)) => map_error(e),
        Err(e) => map_error(FabricError::Internal(format!("signup task failed: {e}"))),
    }
}

async fn login_handler(
    State(fabric): State<HeavensFabric>,
    Json(req): Json<PlatformLoginRequest>,
) -> Response {
    let fabric_c = fabric.clone();
    match tokio::task::spawn_blocking(move || fabric_c.auth_login(req)).await {
        Ok(Ok(session)) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(session),
        )
            .into_response(),
        Ok(Err(e)) => map_error(e),
        Err(e) => map_error(FabricError::Internal(format!("login task failed: {e}"))),
    }
}

async fn logout_handler(State(fabric): State<HeavensFabric>, headers: HeaderMap) -> Response {
    if let Some(token) = extract_bearer_token(&headers) {
        let _ = fabric.auth_logout(token);
    }
    StatusCode::NO_CONTENT.into_response()
}

async fn me_handler(State(fabric): State<HeavensFabric>, headers: HeaderMap) -> Response {
    match extract_principal(&headers, &fabric) {
        Ok(principal) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(principal),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn roles_handler(State(fabric): State<HeavensFabric>, headers: HeaderMap) -> Response {
    if let Err(e) = extract_principal(&headers, &fabric) {
        return map_error(e);
    }
    (StatusCode::OK, Json(fabric.auth_list_roles())).into_response()
}

async fn list_tokens_handler(State(fabric): State<HeavensFabric>, headers: HeaderMap) -> Response {
    let principal = match extract_principal(&headers, &fabric) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    (
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(fabric.auth_list_tokens(&principal.tenant_id)),
    )
        .into_response()
}

async fn issue_token_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(req): Json<CreateScopedTokenRequest>,
) -> Response {
    let principal = match extract_principal(&headers, &fabric) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match fabric.auth_issue_token(&principal, req) {
        Ok(tok) => (
            StatusCode::CREATED,
            [(header::CACHE_CONTROL, "no-store")],
            Json(tok),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn revoke_token_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(req): Json<RevokeTokenRequest>,
) -> Response {
    let principal = match extract_principal(&headers, &fabric) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match fabric.auth_revoke_token(&principal, &req.token_id) {
        Ok(()) => (
            StatusCode::OK,
            Json(json!({ "status": "revoked", "token_id": req.token_id })),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn audit_handler(State(fabric): State<HeavensFabric>, headers: HeaderMap) -> Response {
    let principal = match extract_principal(&headers, &fabric) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    (
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(fabric.auth_list_audit(&principal.tenant_id)),
    )
        .into_response()
}
