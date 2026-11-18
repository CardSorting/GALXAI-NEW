// [LAYER: UI]
use async_stream::stream;
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    middleware,
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{get, post},
    Json, Router,
};
use serde_json::json;
use std::convert::Infallible;
use std::time::Duration;

use crate::core::joyride::{
    JoyRideCacheKind, JoyRideCacheScope, JoyRideInvalidateTarget, TokenCompressionService,
};
use crate::domain::{
    ChatMessage, FabricError, FailureClassification, IsolationBoundaryKind,
    PoolRegistrationRequest, RecoveryStatus, RunSubmissionRequest, ShardRegistrationRequest,
    TenantId, WorkloadPool,
};
use crate::execution::HeavensFabric;
use crate::plumbing::crypto::constant_time_eq;

pub fn build_router(fabric: HeavensFabric) -> Router {
    Router::new()
        .route("/healthz", get(healthz_handler))
        .route("/readyz", get(readyz_handler))
        .route("/internal/execute", post(internal_execute_handler))
        .route(
            "/v1/shards",
            post(register_shard_handler).get(list_shards_handler),
        )
        .route(
            "/v1/pools",
            post(register_pool_handler).get(list_pools_handler),
        )
        .route("/v1/runs", post(submit_run_handler).get(list_runs_handler))
        .route("/v1/runs/:run_id", get(get_run_status_handler))
        .route("/v1/runs/:run_id/events", get(get_run_events_handler))
        .route("/v1/runs/:run_id/result", get(get_run_result_handler))
        .route("/v1/runs/:run_id/manifest", get(get_run_manifest_handler))
        .route("/v1/usage", get(get_tenant_usage_handler))
        .route("/v1/cache/stats", get(get_cache_stats_handler))
        .route("/v1/cache/invalidate", post(invalidate_cache_handler))
        .route("/v1/cache/explain/:key", get(explain_cache_key_handler))
        .route("/v1/compress", post(compress_payload_handler))
        .merge(crate::ui::auth_router())
        .merge(crate::ui::cas_router())
        .merge(crate::ui::cms_router())
        .merge(crate::ui::cms_ops_router())
        .merge(crate::ui::quota_router())
        .merge(crate::ui::isolation_router())
        .fallback(crate::ui::serve_published_host_handler)
        .layer(middleware::from_fn_with_state(
            fabric.clone(),
            crate::ui::auth_api::rbac_middleware,
        ))
        .layer(middleware::from_fn(crate::ui::auth_api::cors_middleware))
        .with_state(fabric)
}

pub(crate) fn verify_internal_secret(headers: &HeaderMap) -> bool {
    let expected = std::env::var("GALXAI_INTERNAL_SECRET").unwrap_or_default();
    let expected_trimmed = expected.trim();
    if expected_trimmed.is_empty() {
        return false;
    }
    let provided = headers
        .get("x-galxai-internal-secret")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    constant_time_eq(expected_trimmed.as_bytes(), provided.trim().as_bytes())
}

pub(crate) fn extract_tenant(
    headers: &HeaderMap,
    fabric: &HeavensFabric,
) -> Result<String, FabricError> {
    if verify_internal_secret(headers) {
        if let Some(edge_tenant) = headers
            .get("x-galxai-tenant-id")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.contains(['\r', '\n', ':']))
        {
            let tid = TenantId::parse(edge_tenant)?;
            let status = fabric.ledger.get_tenant_status(tid.as_str());
            if !status.is_executable() {
                return Err(FabricError::Forbidden(format!(
                    "tenant '{}' is {}",
                    tid.as_str(),
                    status.as_str()
                )));
            }
            return Ok(tid.as_str().to_string());
        }
    }
    let auth = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or(FabricError::Unauthorized)?;
    let token = auth
        .strip_prefix("Bearer ")
        .or_else(|| auth.strip_prefix("bearer "))
        .ok_or(FabricError::Unauthorized)?;
    fabric.ledger.authenticate_token(token.trim())
}

pub(crate) fn validate_resource_id(raw: &str, kind: &str) -> Result<String, FabricError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 128
        || trimmed.contains("..")
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':'))
    {
        return Err(FabricError::BadRequest(format!(
            "invalid {kind} identifier"
        )));
    }
    Ok(trimmed.to_string())
}

pub(crate) fn map_error(err: FabricError) -> Response {
    let (status, code) = match &err {
        FabricError::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
        FabricError::Forbidden(_) => (StatusCode::FORBIDDEN, "forbidden"),
        FabricError::CrossTenantAccess { .. } => (StatusCode::FORBIDDEN, "cross_tenant_forbidden"),
        FabricError::CrossApplicationAccess { .. } => {
            (StatusCode::FORBIDDEN, "cross_application_forbidden")
        }
        FabricError::BoundaryUnavailable { .. } => {
            (StatusCode::SERVICE_UNAVAILABLE, "boundary_unavailable")
        }
        FabricError::NotFound(_)
        | FabricError::ShardNotFound(_)
        | FabricError::PoolNotFound(_)
        | FabricError::RunNotFound(_)
        | FabricError::ArtifactNotFound(_) => (StatusCode::NOT_FOUND, "not_found"),
        FabricError::UnsupportedCapability { .. } => {
            (StatusCode::UNPROCESSABLE_ENTITY, "unsupported_capability")
        }
        FabricError::NoAvailableCapacity { .. } => {
            (StatusCode::SERVICE_UNAVAILABLE, "no_available_capacity")
        }
        FabricError::Conflict(_) => (StatusCode::CONFLICT, "conflict"),
        FabricError::DuplicateExecutionClaim { .. } => (StatusCode::CONFLICT, "duplicate_claim"),
        FabricError::InvalidStateTransition { .. } => (StatusCode::CONFLICT, "invalid_transition"),
        FabricError::BadRequest(_) => (StatusCode::BAD_REQUEST, "bad_request"),
        FabricError::ProviderError { rate_limited, .. } => {
            if *rate_limited {
                (StatusCode::TOO_MANY_REQUESTS, "provider_rate_limited")
            } else {
                (StatusCode::BAD_GATEWAY, "provider_error")
            }
        }
        FabricError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal_error"),
        FabricError::EncryptionError(_) => (StatusCode::INTERNAL_SERVER_ERROR, "encryption_error"),
        FabricError::QuotaExceeded { .. } => (StatusCode::TOO_MANY_REQUESTS, "quota_exceeded"),
        FabricError::Gone(_) => (StatusCode::GONE, "gone"),
    };

    let message = match &err {
        FabricError::CrossTenantAccess { .. } => "resource belongs to another tenant".to_string(),
        _ => err.to_string(),
    };

    (
        status,
        Json(json!({
            "error": {
                "code": code,
                "message": message,
            }
        })),
    )
        .into_response()
}

pub(crate) fn map_error_for_tenant(
    fabric: &HeavensFabric,
    tenant_id: &str,
    action: &str,
    err: FabricError,
) -> Response {
    if let FabricError::CrossTenantAccess { .. } = &err {
        fabric.isolation.record_attribution_event(
            tenant_id,
            None,
            None,
            None,
            None,
            IsolationBoundaryKind::Tenant,
            FailureClassification::IsolationViolation,
            RecoveryStatus::Healthy,
            action,
            "denied",
            "cross-tenant resource access denied",
        );
    }
    map_error(err)
}

async fn register_shard_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(req): Json<ShardRegistrationRequest>,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };
    let shard_id = match validate_resource_id(&req.shard_id, "shard_id") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };

    match fabric.shard_registry.register_shard(
        &tenant_id,
        &shard_id,
        req.provider,
        &req.api_key,
        req.max_concurrency,
        req.model_evidence,
        req.provider_config,
    ) {
        Ok(shard) => (StatusCode::CREATED, Json(shard)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn list_shards_handler(State(fabric): State<HeavensFabric>, headers: HeaderMap) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    let shards = fabric.ledger.list_shards_for_tenant(&tenant_id);
    (StatusCode::OK, Json(shards)).into_response()
}

async fn register_pool_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(req): Json<PoolRegistrationRequest>,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };
    let pool_id = match validate_resource_id(&req.pool_id, "pool_id") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };

    let pool = WorkloadPool {
        pool_id,
        tenant_id,
        name: req.name,
        required_capabilities: req.required_capabilities,
        supported_models: req.supported_models,
        shard_ids: req.shard_ids,
        policy: req.policy,
        max_pool_concurrency: req.max_pool_concurrency,
    };

    match fabric.router.register_pool(pool.clone()) {
        Ok(_) => (StatusCode::CREATED, Json(pool)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn list_pools_handler(State(fabric): State<HeavensFabric>, headers: HeaderMap) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    let pools = fabric.ledger.list_pools_for_tenant(&tenant_id);
    (StatusCode::OK, Json(pools)).into_response()
}

async fn maybe_sync_ledger(fabric: &HeavensFabric) {
    if fabric.queue.has_redis() {
        let ledger = fabric.ledger.clone();
        let _ = tokio::task::spawn_blocking(move || ledger.sync_from_disk()).await;
    }
}

async fn list_runs_handler(State(fabric): State<HeavensFabric>, headers: HeaderMap) -> Response {
    maybe_sync_ledger(&fabric).await;
    let principal = match crate::ui::auth_api::extract_principal(&headers, &fabric) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };

    let mut runs = fabric.ledger.list_runs_for_tenant(&principal.tenant_id);
    if let Some(ref pinned_app) = principal.application_id {
        runs.retain(|r| r.application_id.as_deref() == Some(pinned_app.as_str()));
    }
    if let Some(ref pinned_inst) = principal.tenant_application_id {
        runs.retain(|r| r.tenant_application_id.as_deref() == Some(pinned_inst.as_str()));
    }
    (StatusCode::OK, Json(runs)).into_response()
}

async fn submit_run_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(req): Json<RunSubmissionRequest>,
) -> Response {
    let principal = match crate::ui::auth_api::extract_principal(&headers, &fabric) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };

    let idempotency_key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    match fabric.submit_run_with_principal(&principal, idempotency_key, req) {
        Ok(resp) => (StatusCode::ACCEPTED, Json(resp)).into_response(),
        Err(e) => map_error_for_tenant(&fabric, &principal.tenant_id, "run.submit", e),
    }
}

async fn get_run_status_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(run_id): Path<String>,
) -> Response {
    let run_id = match validate_resource_id(&run_id, "run_id") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    maybe_sync_ledger(&fabric).await;
    let principal = match crate::ui::auth_api::extract_principal(&headers, &fabric) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };

    match fabric
        .ledger
        .get_run_for_tenant(&principal.tenant_id, &run_id)
    {
        Ok(run) => match fabric.enforce_token_scope_for_run(&principal, &run) {
            Ok(()) => (StatusCode::OK, Json(run)).into_response(),
            Err(e) => map_error(e),
        },
        Err(e) => map_error_for_tenant(&fabric, &principal.tenant_id, "run.status", e),
    }
}

async fn healthz_handler() -> Response {
    (
        StatusCode::OK,
        Json(json!({
            "status": "ok",
            "service": "galxai",
            "runtime": "heav3ns-micro"
        })),
    )
        .into_response()
}

async fn readyz_handler(State(fabric): State<HeavensFabric>) -> Response {
    (
        StatusCode::OK,
        Json(json!({
            "status": "ready",
            "runtime": "heav3ns-micro",
            "queue_depth": fabric.queue.len(),
            "redis": fabric.queue.has_redis(),
            "cloudflare_d1": fabric.ledger.has_cloudflare(),
            "cloudflare_queue": fabric.queue.has_cloudflare(),
            "cloudflare_r2": fabric.r2.has_cloudflare()
        })),
    )
        .into_response()
}

#[derive(serde::Deserialize)]
struct InternalExecutePayload {
    tenant_id: String,
    run_id: String,
    #[serde(default)]
    attempt_id: Option<String>,
}

async fn internal_execute_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(payload): Json<InternalExecutePayload>,
) -> Response {
    if !verify_internal_secret(&headers) {
        return map_error(FabricError::Unauthorized);
    }
    let tenant_id = match validate_resource_id(&payload.tenant_id, "tenant_id") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    let run_id = match validate_resource_id(&payload.run_id, "run_id") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    match fabric
        .execute_queued_run_with_attempt_async(&tenant_id, &run_id, payload.attempt_id.as_deref())
        .await
    {
        Ok(run) => (StatusCode::OK, Json(run)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn get_run_events_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(run_id): Path<String>,
) -> Response {
    let run_id = match validate_resource_id(&run_id, "run_id") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    maybe_sync_ledger(&fabric).await;
    let principal = match crate::ui::auth_api::extract_principal(&headers, &fabric) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    let tenant_id = principal.tenant_id.clone();

    let run = match fabric.ledger.get_run_for_tenant(&tenant_id, &run_id) {
        Ok(r) => r,
        Err(e) => return map_error_for_tenant(&fabric, &tenant_id, "run.events", e),
    };
    if let Err(e) = fabric.enforce_token_scope_for_run(&principal, &run) {
        return map_error(e);
    }

    let last_event_id = headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());

    // Subscribe before replaying so no live event is lost across the boundary.
    let mut rx = fabric.stream_hub.subscribe(&tenant_id, &run_id);
    let mut replayed = match fabric.replay_events(&tenant_id, &run_id, last_event_id) {
        Ok(evs) => evs,
        Err(e) => return map_error(e),
    };
    let latest_run = fabric
        .ledger
        .get_run_for_tenant(&tenant_id, &run_id)
        .unwrap_or(run);

    let has_terminal_event = |evs: &[crate::domain::RunEvent]| {
        evs.iter().any(|ev| {
            matches!(
                ev.event.as_str(),
                "run.completed" | "run.failed" | "run.unknown"
            )
        })
    };
    if !has_terminal_event(&replayed)
        && (latest_run.status.is_terminal()
            || latest_run.status == crate::domain::RunStatus::Unknown)
    {
        if let Ok(fresh) = fabric.replay_events(&tenant_id, &run_id, last_event_id) {
            replayed = fresh;
        }
    }
    let is_terminal_now = has_terminal_event(&replayed)
        || latest_run.status.is_terminal()
        || latest_run.status == crate::domain::RunStatus::Unknown;
    if is_terminal_now {
        fabric.stream_hub.close_run(&tenant_id, &run_id);
    }

    let sse_stream = stream! {
        let mut high_water = last_event_id.unwrap_or(0);
        for ev in replayed {
            if ev.id > high_water {
                high_water = ev.id;
            }
            let data_str = serde_json::to_string(&ev.data).unwrap_or_else(|_| "{}".to_string());
            yield Ok::<Event, Infallible>(
                Event::default()
                    .id(ev.id.to_string())
                    .event(ev.event)
                    .data(data_str),
            );
        }

        if is_terminal_now {
            return;
        }

        loop {
            match rx.recv().await {
                Ok(ev) => {
                    if ev.id <= high_water {
                        continue;
                    }
                    high_water = ev.id;
                    let terminal = matches!(
                        ev.event.as_str(),
                        "run.completed" | "run.failed" | "run.unknown"
                    );
                    let data_str = serde_json::to_string(&ev.data).unwrap_or_else(|_| "{}".to_string());
                    yield Ok::<Event, Infallible>(
                        Event::default()
                            .id(ev.id.to_string())
                            .event(ev.event)
                            .data(data_str),
                    );
                    if terminal {
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    if let Ok(catchup) = fabric.replay_events(&tenant_id, &run_id, Some(high_water)) {
                        let mut saw_terminal = false;
                        for ev in catchup {
                            if ev.id > high_water {
                                high_water = ev.id;
                                if matches!(
                                    ev.event.as_str(),
                                    "run.completed" | "run.failed" | "run.unknown"
                                ) {
                                    saw_terminal = true;
                                }
                                let data_str = serde_json::to_string(&ev.data).unwrap_or_else(|_| "{}".to_string());
                                yield Ok::<Event, Infallible>(
                                    Event::default()
                                        .id(ev.id.to_string())
                                        .event(ev.event)
                                        .data(data_str),
                                );
                            }
                        }
                        if saw_terminal {
                            break;
                        }
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                    break;
                }
            }
        }
    };

    Sse::new(sse_stream)
        .keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(15))
                .text("keep-alive"),
        )
        .into_response()
}

async fn get_run_result_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(run_id): Path<String>,
) -> Response {
    let run_id = match validate_resource_id(&run_id, "run_id") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    maybe_sync_ledger(&fabric).await;
    let principal = match crate::ui::auth_api::extract_principal(&headers, &fabric) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    let run = match fabric
        .ledger
        .get_run_for_tenant(&principal.tenant_id, &run_id)
    {
        Ok(r) => r,
        Err(e) => return map_error_for_tenant(&fabric, &principal.tenant_id, "run.result", e),
    };
    if let Err(e) = fabric.enforce_token_scope_for_run(&principal, &run) {
        return map_error(e);
    }

    match fabric
        .retrieve_result_async(&principal.tenant_id, &run_id)
        .await
    {
        Ok(res) => (StatusCode::OK, Json(res)).into_response(),
        Err(e) => map_error_for_tenant(&fabric, &principal.tenant_id, "run.result", e),
    }
}

async fn get_run_manifest_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(run_id): Path<String>,
) -> Response {
    let run_id = match validate_resource_id(&run_id, "run_id") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    let principal = match crate::ui::auth_api::extract_principal(&headers, &fabric) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };

    maybe_sync_ledger(&fabric).await;
    let run = match fabric
        .ledger
        .get_run_for_tenant(&principal.tenant_id, &run_id)
    {
        Ok(r) => r,
        Err(e) => return map_error_for_tenant(&fabric, &principal.tenant_id, "run.manifest", e),
    };
    if let Err(e) = fabric.enforce_token_scope_for_run(&principal, &run) {
        return map_error(e);
    }

    match fabric
        .r2
        .load_manifest_async(&principal.tenant_id, &run_id)
        .await
    {
        Ok(manifest) => (StatusCode::OK, Json(manifest)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn get_tenant_usage_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    let usage = fabric.ledger.list_attributions_for_tenant(&tenant_id);
    (StatusCode::OK, Json(usage)).into_response()
}

async fn get_cache_stats_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    let stats = fabric.joyride_stats_for_tenant(&tenant_id);
    let efficiency = fabric.efficiency_metrics_for_tenant(&tenant_id);
    (
        StatusCode::OK,
        Json(json!({
            "cache": stats,
            "efficiency": efficiency,
        })),
    )
        .into_response()
}

#[derive(serde::Deserialize)]
struct InvalidateRequest {
    cache_kind: Option<JoyRideCacheKind>,
    scope_id: Option<String>,
}

async fn invalidate_cache_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(req): Json<Option<InvalidateRequest>>,
) -> Response {
    let principal = match crate::ui::auth_api::extract_principal(&headers, &fabric) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };

    let count = if principal.application_id.is_some() || principal.tenant_application_id.is_some() {
        let scope = HeavensFabric::boundary_scope_key(
            principal.application_id.as_deref(),
            principal.tenant_application_id.as_deref(),
        );
        fabric
            .joyride
            .invalidate_boundary(&principal.tenant_id, &scope)
    } else {
        let target = JoyRideInvalidateTarget {
            scope: req
                .as_ref()
                .and_then(|r| r.scope_id.as_ref())
                .map(JoyRideCacheScope::task),
            cache_kind: req.as_ref().and_then(|r| r.cache_kind),
            owner_task_id: Some(principal.tenant_id),
            workspace_fingerprint: None,
            approval_boundary_id: None,
            reason: None,
        };
        fabric.joyride.invalidate(target)
    };
    (
        StatusCode::OK,
        Json(json!({
            "invalidated_count": count,
        })),
    )
        .into_response()
}

async fn explain_cache_key_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(key): Path<String>,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    let explanation = fabric
        .joyride
        .explain_for_tenant(&key, None, Some(&tenant_id));
    (StatusCode::OK, Json(explanation)).into_response()
}

async fn compress_payload_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(messages): Json<Vec<ChatMessage>>,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    let (optimized, metrics) = TokenCompressionService::optimize_chat_messages(&messages);
    fabric.record_tenant_efficiency(&tenant_id, |em| {
        em.bytes_reduced_compression += metrics.bytes_saved as u64;
        em.tokens_estimated_saved += metrics.tokens_saved as u64;
    });
    (
        StatusCode::OK,
        Json(json!({
            "optimized_messages": optimized,
            "metrics": metrics,
        })),
    )
        .into_response()
}
