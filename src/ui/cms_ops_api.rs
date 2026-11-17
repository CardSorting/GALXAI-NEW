// [LAYER: UI]
//! Multi-tenant HTTP router for CMS Customer/Admin Auth, RBAC, and Commission 16 Enterprise Ops.

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;

use crate::api::map_error;
use crate::domain::cms::{
    AddTicketMessageRequest, AdjustInventoryRequest, ChangePasswordRequest, CmsAppRecord,
    CreateCustomerRequest, CreateOrderRequest, CreateProductRequest, CreateReturnRequest,
    CreateSupplierRequest, CreateTaskRequest, CreateTicketRequest, FulfillOrderRequest,
    IssueRefundRequest, LoginPortalRequest, ProcessReturnRequest, RegisterPortalUserRequest,
    ResolveTaskRequest, TransitionOrderRequest, UpdateTicketRequest, UpdateUserRoleRequest,
};
use crate::domain::interfaces::ICmsOpsBridge;
use crate::domain::FabricError;
use crate::execution::HeavensFabric;
use crate::ui::auth_api::extract_principal_with_permission;
use crate::ui::cms_portal_renderer::render_cms_portal_html;

#[derive(Debug, Default, Deserialize)]
pub struct PortalQuery {
    pub lang: Option<String>,
}

pub fn cms_ops_router() -> Router<HeavensFabric> {
    Router::new()
        .route("/v1/cms/sites/:slug/portal", get(get_site_portal_handler))
        .route(
            "/v1/cms/sites/:slug/auth/register",
            post(register_portal_user_handler),
        )
        .route("/v1/cms/sites/:slug/auth/login", post(login_portal_handler))
        .route(
            "/v1/cms/sites/:slug/auth/owner-sso",
            post(owner_sso_handler),
        )
        .route(
            "/v1/cms/sites/:slug/auth/logout",
            post(logout_portal_handler),
        )
        .route("/v1/cms/sites/:slug/auth/me", get(get_auth_me_handler))
        .route(
            "/v1/cms/sites/:slug/auth/password",
            post(change_password_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/overview",
            get(get_ops_overview_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/catalog",
            get(get_public_catalog_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/users",
            get(list_ops_users_handler).post(create_ops_user_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/users/:user_id/role",
            put(update_user_role_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/users/:user_id/revoke-sessions",
            post(revoke_user_sessions_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/customers",
            post(create_customer_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/customers/:customer_id",
            get(get_customer_detail_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/suppliers",
            post(create_supplier_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/products",
            post(create_product_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/inventory/adjust",
            post(adjust_inventory_handler),
        )
        .route("/v1/cms/sites/:slug/ops/orders", post(create_order_handler))
        .route(
            "/v1/cms/sites/:slug/ops/orders/:order_id/status",
            post(transition_order_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/orders/:order_id/fulfill",
            post(fulfill_order_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/orders/:order_id/refund",
            post(issue_refund_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/tickets",
            post(create_ticket_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/tickets/:ticket_id/messages",
            post(add_ticket_message_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/tickets/:ticket_id",
            put(update_ticket_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/returns",
            post(create_return_handler),
        )
        .route(
            "/v1/cms/sites/:slug/ops/returns/:return_id/process",
            post(process_return_handler),
        )
        .route("/v1/cms/sites/:slug/ops/tasks", post(create_task_handler))
        .route(
            "/v1/cms/sites/:slug/ops/tasks/:task_id/resolve",
            post(resolve_task_handler),
        )
        .merge(crate::ui::cms_ops_c17_api::cms_ops_c17_router())
        .merge(crate::ui::cms_ops_c18_api::cms_ops_c18_router())
}

pub(crate) fn extract_portal_token(headers: &HeaderMap) -> Result<String, FabricError> {
    if let Some(val) = headers
        .get("x-portal-token")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Ok(val.to_string());
    }
    let auth = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .ok_or(FabricError::Unauthorized)?;
    let token = auth
        .strip_prefix("Bearer ")
        .or_else(|| auth.strip_prefix("bearer "))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(FabricError::Unauthorized)?;
    Ok(token.to_string())
}

/// Resolves a site by published slug or (if authenticated as owning GALXAI tenant) draft `app_id`.
/// Uses canonical `app.app_id` as the storage partition so pre-publish and post-publish state stays unified.
pub(crate) fn resolve_site_record(
    fabric: &HeavensFabric,
    headers: &HeaderMap,
    site_ref: &str,
) -> Result<(String, CmsAppRecord), FabricError> {
    let viewer_tenant = extract_principal_with_permission(headers, fabric, "accounts:read")
        .ok()
        .map(|p| p.tenant_id);
    match fabric
        .cms_bridge
        .get_published_by_slug(site_ref, viewer_tenant.as_deref())
    {
        Ok(app) => Ok((app.app_id.clone(), app)),
        Err(orig_err) => {
            if let Some(ref tid) = viewer_tenant {
                if let Ok(app) = fabric.cms_bridge.get_app(tid, site_ref) {
                    return Ok((app.app_id.clone(), app));
                }
            }
            Err(orig_err)
        }
    }
}

pub(crate) fn resolve_site_and_token(
    fabric: &HeavensFabric,
    headers: &HeaderMap,
    site_ref: &str,
) -> Result<(String, CmsAppRecord, String), Box<Response>> {
    let (site_key, app) =
        resolve_site_record(fabric, headers, site_ref).map_err(|e| Box::new(map_error(e)))?;
    let token = extract_portal_token(headers).map_err(|e| Box::new(map_error(e)))?;
    Ok((site_key, app, token))
}

pub(crate) async fn ops_json<T, F>(ok_status: StatusCode, f: F) -> Response
where
    T: serde::Serialize + Send + 'static,
    F: FnOnce() -> Result<T, FabricError> + Send + 'static,
{
    match tokio::task::spawn_blocking(f).await {
        Ok(Ok(val)) => {
            (ok_status, [(header::CACHE_CONTROL, "no-store")], Json(val)).into_response()
        }
        Ok(Err(e)) => map_error(e),
        Err(join_err) => map_error(FabricError::Internal(format!(
            "ops execution task panicked or cancelled: {join_err}"
        ))),
    }
}

pub(crate) async fn ops_json_d1<T, F>(
    ok_status: StatusCode,
    ops: std::sync::Arc<dyn ICmsOpsBridge>,
    f: F,
) -> Response
where
    T: serde::Serialize + Send + 'static,
    F: FnOnce() -> Result<T, FabricError> + Send + 'static,
{
    let has_d1 = ops.has_d1_mirror();
    match tokio::task::spawn_blocking(move || {
        ops.reset_d1_sync_tracker();
        let res = f();
        let d1_synced = has_d1 && ops.take_d1_sync_status();
        (res, d1_synced)
    })
    .await
    {
        Ok((Ok(val), d1_synced)) => {
            let mut resp =
                (ok_status, [(header::CACHE_CONTROL, "no-store")], Json(val)).into_response();
            if d1_synced {
                resp.headers_mut().insert(
                    header::HeaderName::from_static("x-galxai-d1-synced"),
                    header::HeaderValue::from_static("1"),
                );
            }
            resp
        }
        Ok((Err(e), _)) => map_error(e),
        Err(join_err) => map_error(FabricError::Internal(format!(
            "ops execution task panicked or cancelled: {join_err}"
        ))),
    }
}

async fn ops_no_content<F>(f: F) -> Response
where
    F: FnOnce() -> Result<(), FabricError> + Send + 'static,
{
    match tokio::task::spawn_blocking(f).await {
        Ok(Ok(())) => StatusCode::NO_CONTENT.into_response(),
        Ok(Err(e)) => map_error(e),
        Err(join_err) => map_error(FabricError::Internal(format!(
            "ops execution task panicked or cancelled: {join_err}"
        ))),
    }
}

async fn get_site_portal_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Query(query): Query<PortalQuery>,
) -> Response {
    let (_site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(r) => r,
        Err(e) => return map_error(e),
    };
    let display_slug = app
        .published
        .as_ref()
        .filter(|p| p.is_published && !p.slug.trim().is_empty())
        .map(|p| p.slug.as_str())
        .unwrap_or(&slug);
    let accept_lang = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok());
    crate::ui::cms_host::ssr_html_response(
        StatusCode::OK,
        render_cms_portal_html(&app, display_slug, query.lang.as_deref(), accept_lang),
        Some("private, no-store"),
    )
}

async fn register_portal_user_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(req): Json<RegisterPortalUserRequest>,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(r) => r,
        Err(e) => return map_error(e),
    };
    let is_owner = extract_principal_with_permission(&headers, &fabric, "accounts:write")
        .ok()
        .is_some_and(|p| p.tenant_id == app.tenant_id);
    let actor_token = if is_owner {
        None
    } else {
        extract_portal_token(&headers).ok()
    };
    let guest_tok = crate::ui::cms_ops_c17_api::guest_cart_token(&headers);
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::CREATED, move || {
        let session = ops.register_user(
            &site_key,
            &app.app_id,
            req,
            actor_token.as_deref(),
            is_owner,
        )?;
        if let Some(gt) = guest_tok.as_deref() {
            let _ = ops.merge_guest_cart(&site_key, &app.app_id, &session.token, gt);
        }
        Ok(session)
    })
    .await
}

async fn login_portal_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(req): Json<LoginPortalRequest>,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(r) => r,
        Err(e) => return map_error(e),
    };
    let guest_tok = crate::ui::cms_ops_c17_api::guest_cart_token(&headers);
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::OK, move || {
        let session = ops.login_user(&site_key, &app.app_id, req)?;
        if let Some(gt) = guest_tok.as_deref() {
            let _ = ops.merge_guest_cart(&site_key, &app.app_id, &session.token, gt);
        }
        Ok(session)
    })
    .await
}

async fn owner_sso_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(site_ref): Path<String>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    let app = match fabric
        .cms_bridge
        .get_app(&tenant_id, &site_ref)
        .or_else(|_| {
            fabric
                .cms_bridge
                .get_published_by_slug(&site_ref, Some(&tenant_id))
                .and_then(|a| {
                    if a.tenant_id == tenant_id {
                        Ok(a)
                    } else {
                        Err(FabricError::CrossTenantAccess {
                            expected: a.tenant_id,
                            actual: tenant_id.clone(),
                        })
                    }
                })
        }) {
        Ok(a) => a,
        Err(e) => return map_error(e),
    };
    let site_key = app.app_id.clone();
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::OK, move || {
        ops.owner_sso_login(&site_key, &app.app_id, &tenant_id, &app.name)
    })
    .await
}

async fn logout_portal_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    let (site_key, _app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(r) => r,
        Err(e) => return map_error(e),
    };
    let Ok(token) = extract_portal_token(&headers) else {
        return StatusCode::NO_CONTENT.into_response();
    };
    let ops = fabric.cms_ops.clone();
    ops_no_content(move || ops.logout_user(&site_key, &token)).await
}

async fn get_auth_me_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::OK, move || ops.get_auth_me(&site_key, &token)).await
}

async fn get_ops_overview_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    let (site_key, app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::OK, move || {
        ops.get_workspace_snapshot(&site_key, &app.app_id, &token)
    })
    .await
}

async fn get_public_catalog_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    let (site_key, app) = match resolve_site_record(&fabric, &headers, &slug) {
        Ok(r) => r,
        Err(e) => return map_error(e),
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::OK, move || {
        ops.list_public_catalog(&site_key, &app.app_id)
    })
    .await
}

async fn list_ops_users_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::OK, move || ops.list_users(&site_key, &token)).await
}

async fn create_ops_user_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(req): Json<RegisterPortalUserRequest>,
) -> Response {
    let (site_key, app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::CREATED, move || {
        ops.register_user(&site_key, &app.app_id, req, Some(&token), false)
            .map(|v| v.user)
    })
    .await
}

async fn update_user_role_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((slug, user_id)): Path<(String, String)>,
    Json(req): Json<UpdateUserRoleRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::OK, move || {
        ops.update_user_role(&site_key, &token, &user_id, req)
    })
    .await
}

async fn change_password_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(req): Json<ChangePasswordRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_no_content(move || ops.change_password(&site_key, &token, req)).await
}

async fn revoke_user_sessions_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((slug, user_id)): Path<(String, String)>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::OK, move || {
        ops.revoke_user_sessions(&site_key, &token, &user_id)
    })
    .await
}

async fn create_customer_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(req): Json<CreateCustomerRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::CREATED, move || {
        ops.create_customer(&site_key, &token, req)
    })
    .await
}

async fn get_customer_detail_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((slug, customer_id)): Path<(String, String)>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::OK, move || {
        ops.get_customer_detail(&site_key, &token, &customer_id)
    })
    .await
}

async fn create_supplier_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(req): Json<CreateSupplierRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::CREATED, move || {
        ops.create_supplier(&site_key, &token, req)
    })
    .await
}

async fn create_product_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(req): Json<CreateProductRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::CREATED, move || {
        ops.create_product(&site_key, &token, req)
    })
    .await
}

async fn adjust_inventory_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(req): Json<AdjustInventoryRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::OK, move || {
        ops.adjust_inventory(&site_key, &token, req)
    })
    .await
}

async fn create_order_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(req): Json<CreateOrderRequest>,
) -> Response {
    let (site_key, app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    crate::ui::cms_ops_c17_api::sync_app_branding(&fabric, &app, &slug);
    let ops = fabric.cms_ops.clone();
    ops_json_d1(StatusCode::CREATED, ops.clone(), move || {
        ops.create_order(&site_key, &app.app_id, &token, req)
    })
    .await
}

async fn transition_order_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((slug, order_id)): Path<(String, String)>,
    Json(req): Json<TransitionOrderRequest>,
) -> Response {
    let (site_key, app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    crate::ui::cms_ops_c17_api::sync_app_branding(&fabric, &app, &slug);
    let ops = fabric.cms_ops.clone();
    ops_json_d1(StatusCode::OK, ops.clone(), move || {
        ops.transition_order(&site_key, &token, &order_id, req)
    })
    .await
}

async fn fulfill_order_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((slug, order_id)): Path<(String, String)>,
    Json(req): Json<FulfillOrderRequest>,
) -> Response {
    let (site_key, app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    crate::ui::cms_ops_c17_api::sync_app_branding(&fabric, &app, &slug);
    let ops = fabric.cms_ops.clone();
    ops_json_d1(StatusCode::CREATED, ops.clone(), move || {
        ops.fulfill_order(&site_key, &token, &order_id, req)
    })
    .await
}

async fn issue_refund_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((slug, order_id)): Path<(String, String)>,
    Json(req): Json<IssueRefundRequest>,
) -> Response {
    let (site_key, app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    crate::ui::cms_ops_c17_api::sync_app_branding(&fabric, &app, &slug);
    let ops = fabric.cms_ops.clone();
    ops_json_d1(StatusCode::CREATED, ops.clone(), move || {
        ops.issue_refund(&site_key, &token, &order_id, req)
    })
    .await
}

async fn create_ticket_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(req): Json<CreateTicketRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::CREATED, move || {
        ops.create_ticket(&site_key, &token, req)
    })
    .await
}

async fn add_ticket_message_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((slug, ticket_id)): Path<(String, String)>,
    Json(req): Json<AddTicketMessageRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::CREATED, move || {
        ops.add_ticket_message(&site_key, &token, &ticket_id, req)
    })
    .await
}

async fn update_ticket_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((slug, ticket_id)): Path<(String, String)>,
    Json(req): Json<UpdateTicketRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::OK, move || {
        ops.update_ticket(&site_key, &token, &ticket_id, req)
    })
    .await
}

async fn create_return_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(req): Json<CreateReturnRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::CREATED, move || {
        ops.create_return(&site_key, &token, req)
    })
    .await
}

async fn process_return_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((slug, return_id)): Path<(String, String)>,
    Json(req): Json<ProcessReturnRequest>,
) -> Response {
    let (site_key, app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    crate::ui::cms_ops_c17_api::sync_app_branding(&fabric, &app, &slug);
    let ops = fabric.cms_ops.clone();
    ops_json_d1(StatusCode::OK, ops.clone(), move || {
        ops.process_return(&site_key, &token, &return_id, req)
    })
    .await
}

async fn create_task_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(req): Json<CreateTaskRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::CREATED, move || {
        ops.create_task(&site_key, &token, req)
    })
    .await
}

async fn resolve_task_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((slug, task_id)): Path<(String, String)>,
    Json(req): Json<ResolveTaskRequest>,
) -> Response {
    let (site_key, _app, token) = match resolve_site_and_token(&fabric, &headers, &slug) {
        Ok(v) => v,
        Err(resp) => return *resp,
    };
    let ops = fabric.cms_ops.clone();
    ops_json(StatusCode::OK, move || {
        ops.resolve_task(&site_key, &token, &task_id, req)
    })
    .await
}
