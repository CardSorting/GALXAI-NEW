// [LAYER: UI]
use async_stream::stream;
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{get, post, put},
    Json, Router,
};
use serde_json::json;
use std::convert::Infallible;
use std::time::Duration;

use crate::core::joyride::{
    JoyRideCacheKind, JoyRideCacheScope, JoyRideInvalidateTarget, TokenCompressionService,
};
use crate::domain::{
    AccountTierQuota, ChatMessage, FabricError, InferenceTierKind, PoolRegistrationRequest,
    RunSubmissionRequest, ShardRegistrationRequest, WorkloadPool,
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
        .route("/v1/quotas", get(get_tenant_quotas_handler))
        .route("/v1/quotas/tier", put(set_tenant_tier_handler))
        .route("/v1/shards/:shard_id/quota", put(set_shard_quota_handler))
        .route("/v1/cache/stats", get(get_cache_stats_handler))
        .route("/v1/cache/invalidate", post(invalidate_cache_handler))
        .route("/v1/cache/explain/:key", get(explain_cache_key_handler))
        .route("/v1/compress", post(compress_payload_handler))
        .route("/v1/cas", post(post_cas_blob_handler))
        .route(
            "/v1/cas/:hash",
            get(get_cas_blob_handler)
                .delete(delete_cas_blob_handler)
                .head(head_cas_blob_handler),
        )
        .with_state(fabric)
}

fn extract_tenant(headers: &HeaderMap, fabric: &HeavensFabric) -> Result<String, FabricError> {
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

fn map_error(err: FabricError) -> Response {
    let (status, code) = match &err {
        FabricError::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
        FabricError::CrossTenantAccess { .. } => (StatusCode::FORBIDDEN, "cross_tenant_forbidden"),
        FabricError::ShardNotFound(_)
        | FabricError::PoolNotFound(_)
        | FabricError::RunNotFound(_)
        | FabricError::ArtifactNotFound(_) => (StatusCode::NOT_FOUND, "not_found"),
        FabricError::UnsupportedCapability { .. } => {
            (StatusCode::UNPROCESSABLE_ENTITY, "unsupported_capability")
        }
        FabricError::NoAvailableCapacity { .. } => {
            (StatusCode::SERVICE_UNAVAILABLE, "no_available_capacity")
        }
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
        FabricError::EncryptionError(_) => (StatusCode::INTERNAL_SERVER_ERROR, "encryption_error"),
        FabricError::QuotaExceeded { .. } => (StatusCode::TOO_MANY_REQUESTS, "quota_exceeded"),
    };

    (
        status,
        Json(json!({
            "error": {
                "code": code,
                "message": err.to_string(),
            }
        })),
    )
        .into_response()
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

    match fabric.shard_registry.register_shard(
        &tenant_id,
        &req.shard_id,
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

    let pool = WorkloadPool {
        pool_id: req.pool_id,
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

async fn list_runs_handler(State(fabric): State<HeavensFabric>, headers: HeaderMap) -> Response {
    if fabric.queue.has_redis() {
        fabric.ledger.sync_from_disk();
    }
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    let runs = fabric.ledger.list_runs_for_tenant(&tenant_id);
    (StatusCode::OK, Json(runs)).into_response()
}

async fn submit_run_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(req): Json<RunSubmissionRequest>,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    let idempotency_key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    match fabric.submit_run(&tenant_id, idempotency_key, req) {
        Ok(resp) => (StatusCode::ACCEPTED, Json(resp)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn get_run_status_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(run_id): Path<String>,
) -> Response {
    if fabric.queue.has_redis() {
        fabric.ledger.sync_from_disk();
    }
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    match fabric.ledger.get_run_for_tenant(&tenant_id, &run_id) {
        Ok(run) => (StatusCode::OK, Json(run)).into_response(),
        Err(e) => map_error(e),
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
    if let Ok(expected) = std::env::var("GALXAI_INTERNAL_SECRET") {
        if !expected.trim().is_empty() {
            let provided = headers
                .get("x-galxai-internal-secret")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            if !constant_time_eq(expected.as_bytes(), provided.as_bytes()) {
                return map_error(FabricError::Unauthorized);
            }
        }
    }
    match fabric
        .execute_queued_run_with_attempt_async(
            &payload.tenant_id,
            &payload.run_id,
            payload.attempt_id.as_deref(),
        )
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
    if fabric.queue.has_redis() {
        fabric.ledger.sync_from_disk();
    }
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    let run = match fabric.ledger.get_run_for_tenant(&tenant_id, &run_id) {
        Ok(r) => r,
        Err(e) => return map_error(e),
    };

    let last_event_id = headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());

    // Subscribe before replaying so no live event is lost across the boundary.
    let mut rx = fabric.stream_hub.subscribe(&tenant_id, &run_id);
    let replayed = match fabric.replay_events(&tenant_id, &run_id, last_event_id) {
        Ok(evs) => evs,
        Err(e) => return map_error(e),
    };

    let is_terminal_now = run.status.is_terminal()
        || replayed.iter().any(|ev| {
            matches!(
                ev.event.as_str(),
                "run.completed" | "run.failed" | "run.unknown"
            )
        });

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
    if fabric.queue.has_redis() {
        fabric.ledger.sync_from_disk();
    }
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    match fabric.retrieve_result_async(&tenant_id, &run_id).await {
        Ok(res) => (StatusCode::OK, Json(res)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn get_run_manifest_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(run_id): Path<String>,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    match fabric.r2.load_manifest_async(&tenant_id, &run_id).await {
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

#[derive(serde::Deserialize)]
struct SetTenantTierRequest {
    tier: InferenceTierKind,
    #[serde(default)]
    account_id: Option<String>,
    #[serde(default)]
    max_shards_override: Option<usize>,
    #[serde(default)]
    daily_run_limit_override: Option<u64>,
    #[serde(default)]
    daily_token_limit_override: Option<u64>,
}

#[derive(serde::Deserialize)]
struct SetShardQuotaRequest {
    #[serde(default)]
    daily_run_limit: Option<u64>,
    #[serde(default)]
    daily_token_limit: Option<u64>,
}

async fn get_tenant_quotas_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    let summary = fabric.ledger.get_quota_summary(&tenant_id);
    (StatusCode::OK, Json(summary)).into_response()
}

async fn set_tenant_tier_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(req): Json<SetTenantTierRequest>,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    let assignment = AccountTierQuota {
        tenant_id,
        account_id: req.account_id,
        tier: req.tier,
        custom_max_shards: req.max_shards_override,
        custom_daily_run_limit: req.daily_run_limit_override,
        custom_daily_token_limit: req.daily_token_limit_override,
    };
    let saved = fabric.ledger.set_tenant_tier(assignment);
    (StatusCode::OK, Json(saved)).into_response()
}

async fn set_shard_quota_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(shard_id): Path<String>,
    Json(req): Json<SetShardQuotaRequest>,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    match fabric.ledger.set_shard_quota(
        &tenant_id,
        &shard_id,
        req.daily_run_limit,
        req.daily_token_limit,
    ) {
        Ok(quota) => (StatusCode::OK, Json(quota)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn get_cache_stats_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
) -> Response {
    let _tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    let stats = fabric.joyride_stats();
    let efficiency = fabric.efficiency_metrics();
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
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    let target = JoyRideInvalidateTarget {
        scope: req
            .as_ref()
            .and_then(|r| r.scope_id.as_ref())
            .map(JoyRideCacheScope::task),
        cache_kind: req.as_ref().and_then(|r| r.cache_kind),
        owner_task_id: Some(tenant_id),
        workspace_fingerprint: None,
        approval_boundary_id: None,
        reason: None,
    };

    let count = fabric.joyride.invalidate(target);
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
    let _tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    let (optimized, metrics) = TokenCompressionService::optimize_chat_messages(&messages);
    {
        let mut em = fabric.efficiency_metrics.write();
        em.bytes_reduced_compression += metrics.bytes_saved as u64;
        em.tokens_estimated_saved += metrics.tokens_saved as u64;
    }
    (
        StatusCode::OK,
        Json(json!({
            "optimized_messages": optimized,
            "metrics": metrics,
        })),
    )
        .into_response()
}

fn is_valid_sha256_hex(h: &str) -> bool {
    h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit())
}

/// Parses and validates incoming CAS content integrity headers (x-content-sha256, x-sha256, digest).
/// Enforces case-insensitivity, RFC 3230 token parsing, quoted digest support, and rejects
/// conflicting digest values with BadRequest.
fn parse_cas_expected_digest(headers: &HeaderMap) -> Result<Option<String>, FabricError> {
    let mut candidate: Option<String> = None;

    let mut record_digest = |val: &str, header_name: &str| -> Result<(), FabricError> {
        let trimmed = val.trim().trim_matches('"');
        if !is_valid_sha256_hex(trimmed) {
            return Err(FabricError::BadRequest(format!(
                "invalid sha256 checksum format in integrity header {header_name}: {trimmed}"
            )));
        }
        let normalized = trimmed.to_ascii_lowercase();
        if let Some(ref existing) = candidate {
            if existing != &normalized {
                return Err(FabricError::BadRequest(format!(
                    "conflicting CAS digest headers: '{existing}' vs '{normalized}'"
                )));
            }
        } else {
            candidate = Some(normalized);
        }
        Ok(())
    };

    for val in headers.get_all("x-content-sha256") {
        if let Ok(s) = val.to_str() {
            record_digest(s, "x-content-sha256")?;
        }
    }

    for val in headers.get_all("x-sha256") {
        if let Ok(s) = val.to_str() {
            record_digest(s, "x-sha256")?;
        }
    }

    for val in headers.get_all("digest") {
        if let Ok(s) = val.to_str() {
            for part in s.split(',') {
                let part = part.trim();
                let lower = part.to_ascii_lowercase();
                if let Some(rest) = lower.strip_prefix("sha-256=") {
                    let hash_part = &part[part.len() - rest.len()..];
                    record_digest(hash_part, "digest")?;
                }
            }
        }
    }

    Ok(candidate)
}

async fn get_cas_blob_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(hash): Path<String>,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    if !is_valid_sha256_hex(&hash) {
        return map_error(FabricError::BadRequest(format!(
            "invalid CAS SHA-256 hash format: {hash}"
        )));
    }

    match fabric.r2.get_cas_blob(&tenant_id, &hash) {
        Ok(bytes) => (
            StatusCode::OK,
            [
                ("content-type", "application/octet-stream"),
                ("x-content-sha256", hash.to_ascii_lowercase().as_str()),
            ],
            bytes,
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn post_cas_blob_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    let expected_checksum = match parse_cas_expected_digest(&headers) {
        Ok(c) => c,
        Err(e) => return map_error(e),
    };

    // Calculate actual payload SHA-256 digest
    let payload_hash = crate::crypto::sha256_hex(&body);

    // Verify integrity BEFORE persisting into R2
    if let Some(ref expected) = expected_checksum {
        if !expected.eq_ignore_ascii_case(&payload_hash) {
            return map_error(FabricError::BadRequest(format!(
                "CAS payload integrity mismatch: header sha256 '{expected}' does not match payload digest '{payload_hash}'"
            )));
        }
    }

    let (key, hash) = fabric.r2.put_cas_blob(&tenant_id, body.to_vec());

    (
        StatusCode::CREATED,
        Json(json!({
            "key": key,
            "hash": hash,
            "bytes": body.len(),
        })),
    )
        .into_response()
}

async fn delete_cas_blob_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(hash): Path<String>,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    if !is_valid_sha256_hex(&hash) {
        return map_error(FabricError::BadRequest(format!(
            "invalid CAS SHA-256 hash format: {hash}"
        )));
    }

    match fabric.r2.delete_cas_blob(&tenant_id, &hash) {
        Ok(true) => (StatusCode::NO_CONTENT, ()).into_response(),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": {
                    "code": "not_found",
                    "message": "CAS artifact not found",
                }
            })),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn head_cas_blob_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(hash): Path<String>,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(e) => return map_error(e),
    };

    if !is_valid_sha256_hex(&hash) {
        return StatusCode::BAD_REQUEST.into_response();
    }

    if fabric.r2.cas_blob_exists(&tenant_id, &hash) {
        let normalized = hash.to_ascii_lowercase();
        (
            StatusCode::OK,
            [
                ("content-type", "application/octet-stream"),
                ("x-content-sha256", normalized.as_str()),
            ],
        )
            .into_response()
    } else {
        StatusCode::NOT_FOUND.into_response()
    }
}
