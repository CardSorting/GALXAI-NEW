// [LAYER: UI]
//! Tenant tier, quota summary, and per-shard quota HTTP handlers with anti-escalation enforcement.

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, put},
    Json, Router,
};
use serde::Deserialize;

use crate::api::{extract_tenant, map_error, verify_internal_secret};
use crate::domain::types::{
    AccountTierQuota, FabricError, FailureClassification, InferenceTierKind, IsolationBoundaryKind,
    RecoveryStatus,
};
use crate::execution::HeavensFabric;

#[derive(Debug, Deserialize)]
pub struct SetTenantTierRequest {
    pub tier: InferenceTierKind,
    #[serde(default)]
    pub account_id: Option<String>,
    #[serde(default, alias = "max_shards_override")]
    pub custom_max_shards: Option<usize>,
    #[serde(default, alias = "daily_run_limit_override")]
    pub custom_daily_run_limit: Option<u64>,
    #[serde(default, alias = "daily_token_limit_override")]
    pub custom_daily_token_limit: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct SetShardQuotaRequest {
    #[serde(default)]
    pub daily_run_limit: Option<u64>,
    #[serde(default)]
    pub daily_token_limit: Option<u64>,
}

pub fn quota_router() -> Router<HeavensFabric> {
    Router::new()
        .route("/v1/quotas", get(get_tenant_quotas_handler))
        .route("/v1/quotas/tier", put(set_tenant_tier_handler))
        .route("/v1/shards/:shard_id/quota", put(set_shard_quota_handler))
}

async fn get_tenant_quotas_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(err) => return map_error(err),
    };
    let summary = fabric.ledger.get_quota_summary(&tenant_id);
    (StatusCode::OK, Json(summary)).into_response()
}

async fn set_tenant_tier_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Json(req): Json<SetTenantTierRequest>,
) -> Response {
    let principal = match crate::ui::auth_api::extract_principal(&headers, &fabric) {
        Ok(p) => p,
        Err(err) => return map_error(err),
    };
    let is_internal = verify_internal_secret(&headers);
    if !is_internal {
        if let Some(ref requested_acct) = req.account_id {
            if principal.account_id.as_deref() != Some(requested_acct.trim()) {
                return map_error(FabricError::Forbidden(
                    "account_id override does not match authenticated principal".to_string(),
                ));
            }
        }
    }
    let invalid_custom = req.custom_max_shards.is_some_and(|v| v == 0 || v > 10_000)
        || req
            .custom_daily_run_limit
            .is_some_and(|v| v == 0 || v > 10_000_000)
        || req
            .custom_daily_token_limit
            .is_some_and(|v| v == 0 || v > 1_000_000_000_000);
    if invalid_custom {
        return map_error(FabricError::BadRequest(
            "quota override values must be positive integers within safe limits".to_string(),
        ));
    }

    if !is_internal {
        if req.tier == InferenceTierKind::Enterprise {
            fabric.isolation.record_attribution_event(
                &principal.tenant_id,
                None,
                None,
                None,
                None,
                IsolationBoundaryKind::Tenant,
                FailureClassification::AuthorizationDenied,
                RecoveryStatus::Healthy,
                "quota.set_tier",
                "denied",
                "self-service escalation to enterprise tier denied",
            );
            return map_error(FabricError::Forbidden(
                "enterprise tier requires administrator provisioning".to_string(),
            ));
        }
        let ceiling = req.tier.policy();
        let exceeds_ceiling = req
            .custom_max_shards
            .is_some_and(|v| v > ceiling.max_shards)
            || req
                .custom_daily_run_limit
                .is_some_and(|v| v > ceiling.daily_run_limit)
            || req
                .custom_daily_token_limit
                .is_some_and(|v| v > ceiling.daily_token_limit);
        if exceeds_ceiling {
            fabric.isolation.record_attribution_event(
                &principal.tenant_id,
                None,
                None,
                None,
                None,
                IsolationBoundaryKind::Tenant,
                FailureClassification::AuthorizationDenied,
                RecoveryStatus::Healthy,
                "quota.set_tier",
                "denied",
                "self-service custom quota override above tier ceiling denied",
            );
            return map_error(FabricError::Forbidden(
                "custom quota overrides above tier ceiling require administrator provisioning"
                    .to_string(),
            ));
        }
    }

    let existing = fabric.ledger.get_tenant_tier(&principal.tenant_id);
    let assignment = AccountTierQuota {
        tenant_id: principal.tenant_id,
        account_id: if is_internal {
            req.account_id
                .or(principal.account_id)
                .or(existing.account_id)
        } else {
            principal.account_id
        },
        tier: req.tier,
        custom_max_shards: req.custom_max_shards,
        custom_daily_run_limit: req.custom_daily_run_limit,
        custom_daily_token_limit: req.custom_daily_token_limit,
    };
    let saved = fabric.ledger.set_tenant_tier(assignment);
    (StatusCode::OK, Json(saved)).into_response()
}

async fn set_shard_quota_handler(
    State(fabric): State<HeavensFabric>,
    Path(shard_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<SetShardQuotaRequest>,
) -> Response {
    let tenant_id = match extract_tenant(&headers, &fabric) {
        Ok(t) => t,
        Err(err) => return map_error(err),
    };
    let shard_id = match crate::api::validate_resource_id(&shard_id, "shard_id") {
        Ok(id) => id,
        Err(err) => return map_error(err),
    };
    if req.daily_run_limit == Some(0) || req.daily_token_limit == Some(0) {
        return map_error(FabricError::BadRequest(
            "shard quota limits must be positive integers when specified".to_string(),
        ));
    }
    match fabric.ledger.set_shard_quota(
        &tenant_id,
        &shard_id,
        req.daily_run_limit,
        req.daily_token_limit,
    ) {
        Ok(quota) => (StatusCode::OK, Json(quota)).into_response(),
        Err(err) => map_error(err),
    }
}
