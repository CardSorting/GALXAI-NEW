// [LAYER: UI]
//! Content-Addressable Storage (CAS) HTTP endpoints.

use crate::api::{extract_tenant, map_error};
use crate::domain::types::FabricError;
use crate::execution::HeavensFabric;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;

pub fn cas_router() -> Router<HeavensFabric> {
    Router::new()
        .route("/v1/cas", post(post_cas_blob_handler))
        .route(
            "/v1/cas/:hash",
            get(get_cas_blob_handler)
                .delete(delete_cas_blob_handler)
                .head(head_cas_blob_handler),
        )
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

    let fabric_c = fabric.clone();
    let tid_c = tenant_id.clone();
    let hash_c = hash.clone();
    let res = tokio::task::spawn_blocking(move || fabric_c.r2.get_cas_blob(&tid_c, &hash_c))
        .await
        .map_err(|e| FabricError::Internal(e.to_string()))
        .and_then(|r| r);

    match res {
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
    let payload_hash = crate::plumbing::crypto::sha256_hex(&body);

    // Verify integrity BEFORE persisting into R2
    if let Some(ref expected) = expected_checksum {
        if !expected.eq_ignore_ascii_case(&payload_hash) {
            return map_error(FabricError::BadRequest(format!(
                "CAS payload integrity mismatch: header sha256 '{expected}' does not match payload digest '{payload_hash}'"
            )));
        }
    }

    let len = body.len();
    let tier = fabric.ledger.get_tenant_tier(&tenant_id).tier;
    let max_bytes = crate::domain::types::TenantResourceLimits::for_tier(tier).max_storage_bytes;
    let used_bytes = fabric.r2.tenant_storage_bytes(&tenant_id);
    if used_bytes.saturating_add(len as u64) > max_bytes {
        fabric.isolation.record_attribution_event(
            &tenant_id,
            None,
            None,
            None,
            None,
            crate::domain::types::IsolationBoundaryKind::Tenant,
            crate::domain::types::FailureClassification::TenantQuotaExceeded,
            crate::domain::types::RecoveryStatus::Healthy,
            "cas.put",
            "rejected",
            &format!("tenant storage quota exceeded ({used_bytes} + {len} > {max_bytes})"),
        );
        return map_error(FabricError::QuotaExceeded {
            scope: "tenant_storage".to_string(),
            detail: format!(
                "tenant '{tenant_id}' storage usage {used_bytes} + {len} bytes exceeds tier limit {max_bytes}"
            ),
        });
    }
    let raw = body.to_vec();
    let fabric_c = fabric.clone();
    let tid_c = tenant_id.clone();
    let (key, hash) =
        match tokio::task::spawn_blocking(move || fabric_c.r2.put_cas_blob(&tid_c, raw)).await {
            Ok(pair) => pair,
            Err(e) => return map_error(FabricError::Internal(e.to_string())),
        };

    (
        StatusCode::CREATED,
        Json(json!({
            "key": key,
            "hash": hash,
            "bytes": len,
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

    let fabric_c = fabric.clone();
    let tid_c = tenant_id.clone();
    let hash_c = hash.clone();
    let res = tokio::task::spawn_blocking(move || fabric_c.r2.delete_cas_blob(&tid_c, &hash_c))
        .await
        .map_err(|e| FabricError::Internal(e.to_string()))
        .and_then(|r| r);

    match res {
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

    let fabric_c = fabric.clone();
    let tid_c = tenant_id.clone();
    let hash_c = hash.clone();
    let exists = tokio::task::spawn_blocking(move || fabric_c.r2.cas_blob_exists(&tid_c, &hash_c))
        .await
        .unwrap_or(false);

    if exists {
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
