// [LAYER: UI]
//! Multi-boundary Isolation HTTP API: Tenant health/lifecycle, Application registry,
//! Tenant-Application 12-stage lifecycle transitions, Attribution events, and Dependency circuits.

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;

use crate::api::{map_error, verify_internal_secret};
use crate::domain::types::{
    ApplicationDefinition, ApplicationLifecycleStatus, ApplicationOwnerScope,
    CreateInstallationRequest, FabricError, FailureClassification, IsolationBoundaryKind,
    PlatformAuthPrincipal, RecoveryStatus, RegisterApplicationRequest, SharedDependencyKind,
    TenantId, TenantLifecycleStatus, TransitionBoundaryStatusRequest,
    TransitionInstallationRequest, UpdateInstallationConfigRequest,
};
use crate::execution::HeavensFabric;
use crate::ui::auth_api::extract_principal_with_permission;

#[derive(Debug, Default, Deserialize)]
pub struct IsolationEventsQuery {
    #[serde(default)]
    pub application_id: Option<String>,
    #[serde(default)]
    pub tenant_application_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ManageCircuitRequest {
    pub action: String,
    #[serde(default)]
    pub cooldown_secs: Option<u64>,
    #[serde(default)]
    pub reason: Option<String>,
}

pub fn isolation_router() -> Router<HeavensFabric> {
    Router::new()
        .route(
            "/v1/isolation/tenant/health",
            get(get_tenant_isolation_health_handler),
        )
        .route(
            "/v1/isolation/tenants/:tenant_id/status",
            put(set_tenant_lifecycle_status_handler),
        )
        .route(
            "/v1/isolation/applications",
            get(list_applications_handler).post(register_application_handler),
        )
        .route(
            "/v1/isolation/applications/:app_id",
            get(get_application_handler),
        )
        .route(
            "/v1/isolation/applications/:app_id/status",
            put(set_application_status_handler),
        )
        .route(
            "/v1/isolation/applications/:app_id/health",
            get(get_application_health_handler),
        )
        .route(
            "/v1/isolation/installations",
            get(list_installations_handler).post(create_installation_handler),
        )
        .route(
            "/v1/isolation/installations/:inst_id",
            get(get_installation_handler),
        )
        .route(
            "/v1/isolation/installations/:inst_id/config",
            put(update_installation_config_handler),
        )
        .route(
            "/v1/isolation/installations/:inst_id/lifecycle",
            post(transition_installation_lifecycle_handler),
        )
        .route(
            "/v1/isolation/installations/:inst_id/health",
            get(get_installation_health_handler),
        )
        .route("/v1/isolation/events", get(list_isolation_events_handler))
        .route(
            "/v1/isolation/dependencies",
            get(list_dependency_circuits_handler),
        )
        .route(
            "/internal/isolation/dependencies/:dep/circuit",
            post(manage_dependency_circuit_handler),
        )
}

fn check_principal_installation_scope(
    fabric: &HeavensFabric,
    principal: &PlatformAuthPrincipal,
    target_inst_id: &str,
    action: &str,
) -> Result<(), FabricError> {
    if let Some(ref pinned_inst) = principal.tenant_application_id {
        if pinned_inst != target_inst_id {
            fabric.isolation.record_attribution_event(
                &principal.tenant_id,
                principal.application_id.as_deref(),
                Some(target_inst_id),
                None,
                None,
                IsolationBoundaryKind::TenantApplication,
                FailureClassification::IsolationViolation,
                RecoveryStatus::Healthy,
                action,
                "denied",
                &format!(
                    "token pinned to installation '{pinned_inst}' denied access to '{target_inst_id}'"
                ),
            );
            return Err(FabricError::CrossApplicationAccess {
                tenant_id: principal.tenant_id.clone(),
                expected_app: pinned_inst.clone(),
                actual_app: target_inst_id.to_string(),
            });
        }
    }
    Ok(())
}

fn check_principal_application_scope(
    fabric: &HeavensFabric,
    principal: &PlatformAuthPrincipal,
    target_app_id: &str,
    action: &str,
) -> Result<(), FabricError> {
    if let Some(ref pinned_app) = principal.application_id {
        if pinned_app != target_app_id {
            fabric.isolation.record_attribution_event(
                &principal.tenant_id,
                Some(target_app_id),
                principal.tenant_application_id.as_deref(),
                None,
                None,
                IsolationBoundaryKind::Application,
                FailureClassification::IsolationViolation,
                RecoveryStatus::Healthy,
                action,
                "denied",
                &format!(
                    "token pinned to application '{pinned_app}' denied access to '{target_app_id}'"
                ),
            );
            return Err(FabricError::CrossApplicationAccess {
                tenant_id: principal.tenant_id.clone(),
                expected_app: pinned_app.clone(),
                actual_app: target_app_id.to_string(),
            });
        }
    }
    Ok(())
}

fn authorize_app_read(
    headers: &HeaderMap,
    fabric: &HeavensFabric,
    app_id: &str,
) -> Result<ApplicationDefinition, FabricError> {
    let is_internal = verify_internal_secret(headers);
    if is_internal {
        return fabric.isolation.get_application(app_id);
    }
    let principal = extract_principal_with_permission(headers, fabric, "accounts:read")?;
    check_principal_application_scope(fabric, &principal, app_id, "application.read")?;
    let def = fabric.isolation.get_application(app_id)?;
    if let ApplicationOwnerScope::TenantOwned {
        ref owner_tenant_id,
    } = def.owner_scope
    {
        if owner_tenant_id != &principal.tenant_id {
            fabric.isolation.record_attribution_event(
                &principal.tenant_id,
                Some(app_id),
                None,
                None,
                None,
                IsolationBoundaryKind::Tenant,
                FailureClassification::IsolationViolation,
                RecoveryStatus::Healthy,
                "application.read",
                "denied",
                "cross-tenant private application access denied",
            );
            return Err(FabricError::CrossTenantAccess {
                expected: owner_tenant_id.clone(),
                actual: principal.tenant_id,
            });
        }
    }
    Ok(def)
}

async fn get_tenant_isolation_health_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
) -> Response {
    let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:read") {
        Ok(p) => p,
        Err(err) => return map_error(err),
    };
    let tid = &principal.tenant_id;
    let status = fabric.ledger.get_tenant_status(tid);
    let tier = fabric.ledger.get_tenant_tier(tid).tier;
    let queue_depth = fabric.queue.queued_depth_for_tenant(tid);
    let storage_bytes = fabric.r2.tenant_storage_bytes(tid);
    let report = fabric
        .isolation
        .get_tenant_health(tid, status, tier, queue_depth, storage_bytes);
    (StatusCode::OK, Json(report)).into_response()
}

async fn set_tenant_lifecycle_status_handler(
    State(fabric): State<HeavensFabric>,
    Path(tenant_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<TransitionBoundaryStatusRequest>,
) -> Response {
    let parsed_tid = match TenantId::parse(&tenant_id) {
        Ok(tid) => tid.as_str().to_string(),
        Err(err) => return map_error(err),
    };
    let Some(target_status) = TenantLifecycleStatus::parse(&req.status) else {
        return map_error(FabricError::BadRequest(format!(
            "unsupported tenant lifecycle status '{}'",
            req.status
        )));
    };
    let is_internal = verify_internal_secret(&headers);
    if !is_internal {
        let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:write")
        {
            Ok(p) => p,
            Err(err) => return map_error(err),
        };
        if principal.tenant_id != parsed_tid {
            fabric.isolation.record_attribution_event(
                &principal.tenant_id,
                None,
                None,
                None,
                None,
                IsolationBoundaryKind::Tenant,
                FailureClassification::IsolationViolation,
                RecoveryStatus::Healthy,
                "tenant.status",
                "denied",
                &format!("cross-tenant status update attempt on '{parsed_tid}'"),
            );
            return map_error(FabricError::CrossTenantAccess {
                expected: parsed_tid,
                actual: principal.tenant_id,
            });
        }
    }
    let saved = match fabric.ledger.set_tenant_status(&parsed_tid, target_status) {
        Ok(s) => s,
        Err(err) => return map_error(err),
    };
    let mut fenced_resources = 0usize;
    let reason = req
        .reason
        .clone()
        .unwrap_or_else(|| format!("tenant status updated to {}", saved.as_str()));
    if !saved.is_executable() {
        fenced_resources = fabric.fence_boundary_resources(&parsed_tid, None, None, &reason);
        let recovery = if saved == TenantLifecycleStatus::Quarantined {
            RecoveryStatus::QuarantinedPendingOperator
        } else {
            RecoveryStatus::AwaitingReconciliation
        };
        fabric.isolation.record_attribution_event(
            &parsed_tid,
            None,
            None,
            None,
            None,
            IsolationBoundaryKind::Tenant,
            FailureClassification::TenantRestrictedOrSuspended,
            recovery,
            "tenant.status",
            "fenced",
            &reason,
        );
    } else {
        fabric.isolation.record_attribution_event(
            &parsed_tid,
            None,
            None,
            None,
            None,
            IsolationBoundaryKind::Tenant,
            FailureClassification::None,
            RecoveryStatus::Recovered,
            "tenant.status",
            "updated",
            &reason,
        );
    }
    (
        StatusCode::OK,
        Json(json!({
            "tenant_id": parsed_tid,
            "status": saved,
            "fenced": !saved.is_executable(),
            "fenced_resources": fenced_resources,
            "reason": req.reason,
        })),
    )
        .into_response()
}

async fn list_applications_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
) -> Response {
    let caller_tid = if verify_internal_secret(&headers) {
        headers
            .get("x-galxai-tenant-id")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    } else {
        match extract_principal_with_permission(&headers, &fabric, "accounts:read") {
            Ok(p) => p.tenant_id,
            Err(err) => return map_error(err),
        }
    };
    let applications = fabric.isolation.list_applications(&caller_tid);
    (
        StatusCode::OK,
        Json(json!({ "applications": applications })),
    )
        .into_response()
}

async fn register_application_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(req): Json<RegisterApplicationRequest>,
) -> Response {
    let owner = if verify_internal_secret(&headers) {
        let edge_tid = headers
            .get("x-galxai-tenant-id")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty());
        match edge_tid {
            Some(raw) => match TenantId::parse(raw) {
                Ok(tid) => ApplicationOwnerScope::TenantOwned {
                    owner_tenant_id: tid.as_str().to_string(),
                },
                Err(err) => return map_error(err),
            },
            None => ApplicationOwnerScope::Platform,
        }
    } else {
        let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:write")
        {
            Ok(p) => p,
            Err(err) => return map_error(err),
        };
        ApplicationOwnerScope::TenantOwned {
            owner_tenant_id: principal.tenant_id,
        }
    };
    match fabric.isolation.register_application(owner, req) {
        Ok(def) => (StatusCode::CREATED, Json(def)).into_response(),
        Err(err) => map_error(err),
    }
}

async fn get_application_handler(
    State(fabric): State<HeavensFabric>,
    Path(app_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    match authorize_app_read(&headers, &fabric, &app_id) {
        Ok(def) => (StatusCode::OK, Json(def)).into_response(),
        Err(err) => map_error(err),
    }
}

async fn set_application_status_handler(
    State(fabric): State<HeavensFabric>,
    Path(app_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<TransitionBoundaryStatusRequest>,
) -> Response {
    let Some(status) = ApplicationLifecycleStatus::parse(&req.status) else {
        return map_error(FabricError::BadRequest(format!(
            "unsupported application status '{}'",
            req.status
        )));
    };
    let is_internal = verify_internal_secret(&headers);
    let actor_tenant = if is_internal {
        headers
            .get("x-galxai-tenant-id")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    } else {
        let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:write")
        {
            Ok(p) => p,
            Err(err) => return map_error(err),
        };
        if let Err(err) =
            check_principal_application_scope(&fabric, &principal, &app_id, "application.status")
        {
            return map_error(err);
        }
        Some(principal.tenant_id)
    };
    match fabric.isolation.set_application_status(
        &app_id,
        actor_tenant.as_deref(),
        is_internal,
        status,
        req.reason.as_deref(),
    ) {
        Ok(app) => {
            if !app.status.is_executable() {
                if let ApplicationOwnerScope::TenantOwned {
                    ref owner_tenant_id,
                } = app.owner_scope
                {
                    let _ = fabric.fence_boundary_resources(
                        owner_tenant_id,
                        Some(&app.application_id),
                        None,
                        req.reason
                            .as_deref()
                            .unwrap_or("application suspended or retired"),
                    );
                }
            }
            (StatusCode::OK, Json(app)).into_response()
        }
        Err(err) => map_error(err),
    }
}

async fn get_application_health_handler(
    State(fabric): State<HeavensFabric>,
    Path(app_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Err(err) = authorize_app_read(&headers, &fabric, &app_id) {
        return map_error(err);
    }
    match fabric.isolation.get_application_health(&app_id) {
        Ok(report) => (StatusCode::OK, Json(report)).into_response(),
        Err(err) => map_error(err),
    }
}

async fn list_installations_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
) -> Response {
    let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:read") {
        Ok(p) => p,
        Err(err) => return map_error(err),
    };
    let mut items = fabric.isolation.list_installations(&principal.tenant_id);
    if let Some(ref pinned_app) = principal.application_id {
        items.retain(|inst| &inst.application_id == pinned_app);
    }
    if let Some(ref pinned_inst) = principal.tenant_application_id {
        items.retain(|inst| &inst.tenant_application_id == pinned_inst);
    }
    (StatusCode::OK, Json(json!({ "installations": items }))).into_response()
}

async fn create_installation_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(req): Json<CreateInstallationRequest>,
) -> Response {
    let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p,
        Err(err) => return map_error(err),
    };
    if let Err(err) = check_principal_application_scope(
        &fabric,
        &principal,
        &req.application_id,
        "installation.create",
    ) {
        return map_error(err);
    }
    if let Some(ref pinned_inst) = principal.tenant_application_id {
        return map_error(FabricError::CrossApplicationAccess {
            tenant_id: principal.tenant_id,
            expected_app: pinned_inst.clone(),
            actual_app: req.application_id,
        });
    }
    if let Ok(def) = fabric.isolation.get_application(&req.application_id) {
        if let ApplicationOwnerScope::TenantOwned { owner_tenant_id } = def.owner_scope {
            if owner_tenant_id != principal.tenant_id {
                fabric.isolation.record_attribution_event(
                    &principal.tenant_id,
                    Some(&req.application_id),
                    None,
                    None,
                    None,
                    IsolationBoundaryKind::Tenant,
                    FailureClassification::IsolationViolation,
                    RecoveryStatus::Healthy,
                    "installation.create",
                    "denied",
                    "cannot install private application owned by another tenant",
                );
                return map_error(FabricError::CrossTenantAccess {
                    expected: owner_tenant_id,
                    actual: principal.tenant_id,
                });
            }
        }
    }
    let tier = fabric.ledger.get_tenant_tier(&principal.tenant_id).tier;
    match fabric
        .isolation
        .create_installation(&principal.tenant_id, tier, req)
    {
        Ok(inst) => (StatusCode::CREATED, Json(inst)).into_response(),
        Err(err) => map_error(err),
    }
}

async fn get_installation_handler(
    State(fabric): State<HeavensFabric>,
    Path(inst_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:read") {
        Ok(p) => p,
        Err(err) => return map_error(err),
    };
    if let Err(err) =
        check_principal_installation_scope(&fabric, &principal, &inst_id, "installation.read")
    {
        return map_error(err);
    }
    match fabric
        .isolation
        .get_installation(&principal.tenant_id, &inst_id)
    {
        Ok(inst) => {
            if let Err(err) = check_principal_application_scope(
                &fabric,
                &principal,
                &inst.application_id,
                "installation.read",
            ) {
                return map_error(err);
            }
            (StatusCode::OK, Json(inst)).into_response()
        }
        Err(err) => map_error(err),
    }
}

async fn update_installation_config_handler(
    State(fabric): State<HeavensFabric>,
    Path(inst_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<UpdateInstallationConfigRequest>,
) -> Response {
    let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p,
        Err(err) => return map_error(err),
    };
    if let Err(err) =
        check_principal_installation_scope(&fabric, &principal, &inst_id, "installation.configure")
    {
        return map_error(err);
    }
    match fabric
        .isolation
        .update_installation_config(&principal.tenant_id, &inst_id, req)
    {
        Ok(inst) => (StatusCode::OK, Json(inst)).into_response(),
        Err(err) => map_error(err),
    }
}

async fn transition_installation_lifecycle_handler(
    State(fabric): State<HeavensFabric>,
    Path(inst_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<TransitionInstallationRequest>,
) -> Response {
    let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p,
        Err(err) => return map_error(err),
    };
    if let Err(err) =
        check_principal_installation_scope(&fabric, &principal, &inst_id, "installation.lifecycle")
    {
        return map_error(err);
    }
    match fabric.isolation.transition_installation(
        &principal.tenant_id,
        &inst_id,
        req.action,
        req.config,
        req.allowed_pool_ids,
    ) {
        Ok((inst, should_fence)) => {
            let fenced_resources = if should_fence {
                fabric.fence_boundary_resources(
                    &principal.tenant_id,
                    Some(&inst.application_id),
                    Some(&inst.tenant_application_id),
                    inst.last_failure_reason
                        .as_deref()
                        .unwrap_or("installation lifecycle boundary fenced"),
                )
            } else {
                0
            };
            (
                StatusCode::OK,
                Json(json!({
                    "installation": inst,
                    "fenced": should_fence,
                    "fenced_resources": fenced_resources,
                })),
            )
                .into_response()
        }
        Err(err) => map_error(err),
    }
}

async fn get_installation_health_handler(
    State(fabric): State<HeavensFabric>,
    Path(inst_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:read") {
        Ok(p) => p,
        Err(err) => return map_error(err),
    };
    if let Err(err) =
        check_principal_installation_scope(&fabric, &principal, &inst_id, "installation.health")
    {
        return map_error(err);
    }
    match fabric
        .isolation
        .get_installation_health(&principal.tenant_id, &inst_id)
    {
        Ok(mut report) => {
            report.queue_depth = fabric
                .queue
                .queued_depth_for_installation(&principal.tenant_id, &inst_id);
            (StatusCode::OK, Json(report)).into_response()
        }
        Err(err) => map_error(err),
    }
}

async fn list_isolation_events_handler(
    State(fabric): State<HeavensFabric>,
    Query(query): Query<IsolationEventsQuery>,
    headers: HeaderMap,
) -> Response {
    let principal = match extract_principal_with_permission(&headers, &fabric, "accounts:read") {
        Ok(p) => p,
        Err(err) => return map_error(err),
    };
    if let Some(ref q_app) = query.application_id {
        if let Err(err) =
            check_principal_application_scope(&fabric, &principal, q_app, "isolation.events")
        {
            return map_error(err);
        }
    }
    if let Some(ref q_inst) = query.tenant_application_id {
        if let Err(err) =
            check_principal_installation_scope(&fabric, &principal, q_inst, "isolation.events")
        {
            return map_error(err);
        }
    }
    let app_filter = principal
        .application_id
        .as_deref()
        .or(query.application_id.as_deref());
    let inst_filter = principal
        .tenant_application_id
        .as_deref()
        .or(query.tenant_application_id.as_deref());
    let events =
        fabric
            .isolation
            .list_attribution_events(&principal.tenant_id, app_filter, inst_filter);
    (StatusCode::OK, Json(json!({ "events": events }))).into_response()
}

async fn list_dependency_circuits_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
) -> Response {
    if !verify_internal_secret(&headers) {
        if let Err(err) = extract_principal_with_permission(&headers, &fabric, "accounts:read") {
            return map_error(err);
        }
    }
    let deps = [
        SharedDependencyKind::D1Ledger,
        SharedDependencyKind::R2ObjectStore,
        SharedDependencyKind::DispatchQueue,
        SharedDependencyKind::StreamHub,
        SharedDependencyKind::UpstreamProvider,
        SharedDependencyKind::CoordinationDo,
        SharedDependencyKind::EmailService,
    ];
    let list: Vec<serde_json::Value> = deps
        .into_iter()
        .map(|dep| {
            json!({
                "dependency": dep.as_str(),
                "circuit": fabric.isolation.get_dependency_circuit_state(dep),
            })
        })
        .collect();
    (StatusCode::OK, Json(json!({ "dependencies": list }))).into_response()
}

async fn manage_dependency_circuit_handler(
    State(fabric): State<HeavensFabric>,
    Path(dep): Path<String>,
    headers: HeaderMap,
    Json(req): Json<ManageCircuitRequest>,
) -> Response {
    if !verify_internal_secret(&headers) {
        return map_error(FabricError::Unauthorized);
    }
    let Some(kind) = SharedDependencyKind::parse(&dep) else {
        return map_error(FabricError::BadRequest(format!(
            "unknown shared dependency '{dep}'"
        )));
    };
    match req.action.trim().to_ascii_lowercase().as_str() {
        "trip" | "open" => {
            let cooldown = req.cooldown_secs.unwrap_or(30).clamp(1, 3600);
            let reason = req
                .reason
                .as_deref()
                .unwrap_or("operator tripped shared dependency circuit");
            fabric
                .isolation
                .trip_dependency_circuit(kind, cooldown, reason);
        }
        "reset" | "close" => {
            fabric.isolation.reset_dependency_circuit(kind);
        }
        other => {
            return map_error(FabricError::BadRequest(format!(
                "unsupported circuit action '{other}' (expected 'trip' or 'reset')"
            )));
        }
    }
    let state = fabric.isolation.get_dependency_circuit_state(kind);
    (
        StatusCode::OK,
        Json(json!({
            "dependency": kind.as_str(),
            "circuit": state,
        })),
    )
        .into_response()
}
