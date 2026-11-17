// [LAYER: INFRASTRUCTURE]
//! Cloudflare Durable Objects coordination client (`CmsCoordinationDO`) providing
//! linearizable SQLite compare-and-swap (`CAS`), exclusive leases, and change-feed
//! invalidation across horizontal worker replicas with zero Redis dependency.

use std::time::Duration;

use serde::Deserialize;

use crate::domain::types::FabricError;
use crate::infrastructure::r2_coherence::run_on_cf_bridge;

#[derive(Debug, Clone, Deserialize)]
pub struct CoordChangeEvent {
    pub seq: i64,
    pub state_key: String,
    pub version: u64,
    #[serde(default)]
    pub deleted: i64,
}

#[derive(Debug, Deserialize)]
struct VerResp {
    version: u64,
}

#[derive(Debug, Deserialize)]
struct StateResp {
    exists: bool,
    version: u64,
    value_b64: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CasResp {
    committed: bool,
    version: u64,
}

#[derive(Debug, Deserialize)]
struct LeaseResp {
    acquired: bool,
}

#[derive(Debug, Deserialize)]
struct ReleaseResp {
    released: bool,
}

#[derive(Debug, Deserialize)]
struct ChangesResp {
    #[serde(default)]
    changes: Vec<CoordChangeEvent>,
}

fn encode_query_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// HTTP client for GALXAI's `CmsCoordinationDO` SQLite Durable Object endpoint
/// (`/internal/coordination/:namespace/*`).
#[derive(Clone)]
pub struct CloudflareCoordinationClient {
    http: reqwest::Client,
    base_url: String,
    namespace: String,
    internal_secret: String,
}

impl std::fmt::Debug for CloudflareCoordinationClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudflareCoordinationClient")
            .field("base_url", &self.base_url)
            .field("namespace", &self.namespace)
            .field("internal_secret", &"[REDACTED]")
            .finish()
    }
}

impl CloudflareCoordinationClient {
    pub fn new(
        base_url: impl Into<String>,
        namespace: impl Into<String>,
        internal_secret: impl Into<String>,
    ) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            http,
            base_url: base_url.into().trim_end_matches('/').to_string(),
            namespace: encode_query_component(namespace.into().trim()),
            internal_secret: internal_secret.into(),
        }
    }

    pub fn with_namespace(&self, namespace: &str) -> Self {
        Self {
            http: self.http.clone(),
            base_url: self.base_url.clone(),
            namespace: encode_query_component(namespace.trim()),
            internal_secret: self.internal_secret.clone(),
        }
    }

    fn endpoint(&self, sub_path: &str) -> String {
        format!(
            "{}/internal/coordination/{}{}",
            self.base_url, self.namespace, sub_path
        )
    }

    pub async fn get_ver(&self, key: &str) -> Result<u64, FabricError> {
        let url = format!(
            "{}?key={}",
            self.endpoint("/ver"),
            encode_query_component(key)
        );
        let resp = self
            .http
            .get(&url)
            .header("x-galxai-internal-secret", &self.internal_secret)
            .send()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare DO ver GET failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(FabricError::BadRequest(format!(
                "Cloudflare DO ver GET returned HTTP {}",
                resp.status()
            )));
        }
        let parsed: VerResp = resp
            .json()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare DO ver decode: {e}")))?;
        Ok(parsed.version)
    }

    pub async fn get_state(&self, key: &str) -> Result<Option<(u64, Vec<u8>)>, FabricError> {
        let url = format!(
            "{}?key={}",
            self.endpoint("/state"),
            encode_query_component(key)
        );
        let resp = self
            .http
            .get(&url)
            .header("x-galxai-internal-secret", &self.internal_secret)
            .send()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare DO state GET failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(FabricError::BadRequest(format!(
                "Cloudflare DO state GET returned HTTP {}",
                resp.status()
            )));
        }
        let parsed: StateResp = resp
            .json()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare DO state decode: {e}")))?;
        if !parsed.exists {
            return Ok(None);
        }
        let encoded = parsed.value_b64.unwrap_or_default();
        let bytes = hex::decode(&encoded).map_err(|e| {
            FabricError::Internal(format!("Cloudflare DO state hex decode failed: {e}"))
        })?;
        Ok(Some((parsed.version, bytes)))
    }

    pub async fn cas_state(
        &self,
        key: &str,
        expected_ver: Option<u64>,
        next_ver: Option<u64>,
        value: &[u8],
    ) -> Result<Option<u64>, FabricError> {
        let url = self.endpoint("/cas");
        let resp = self
            .http
            .post(&url)
            .header("x-galxai-internal-secret", &self.internal_secret)
            .json(&serde_json::json!({
                "key": key,
                "expected_ver": expected_ver,
                "next_ver": next_ver,
                "value_b64": hex::encode(value),
            }))
            .send()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare DO CAS failed: {e}")))?;
        let status = resp.status();
        if status.as_u16() == 409 {
            return Ok(None);
        }
        if !status.is_success() {
            return Err(FabricError::BadRequest(format!(
                "Cloudflare DO CAS returned HTTP {status}"
            )));
        }
        let parsed: CasResp = resp
            .json()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare DO CAS decode: {e}")))?;
        Ok(parsed.committed.then_some(parsed.version))
    }

    pub async fn del_keys(&self, keys: &[String]) -> Result<(), FabricError> {
        if keys.is_empty() {
            return Ok(());
        }
        let resp = self
            .http
            .post(self.endpoint("/del"))
            .header("x-galxai-internal-secret", &self.internal_secret)
            .json(&serde_json::json!({ "keys": keys }))
            .send()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare DO DEL failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(FabricError::BadRequest(format!(
                "Cloudflare DO DEL returned HTTP {}",
                resp.status()
            )));
        }
        Ok(())
    }

    pub async fn acquire_lease(
        &self,
        key: &str,
        owner: &str,
        ttl_ms: u64,
    ) -> Result<bool, FabricError> {
        let resp = self
            .http
            .post(self.endpoint("/lease/acquire"))
            .header("x-galxai-internal-secret", &self.internal_secret)
            .json(&serde_json::json!({ "key": key, "owner": owner, "ttl_ms": ttl_ms }))
            .send()
            .await
            .map_err(|e| {
                FabricError::BadRequest(format!("Cloudflare DO lease acquire failed: {e}"))
            })?;
        if resp.status().as_u16() == 409 {
            return Ok(false);
        }
        if !resp.status().is_success() {
            return Err(FabricError::BadRequest(format!(
                "Cloudflare DO lease acquire returned HTTP {}",
                resp.status()
            )));
        }
        let parsed: LeaseResp = resp
            .json()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare DO lease decode: {e}")))?;
        Ok(parsed.acquired)
    }

    pub async fn release_lease(&self, key: &str, owner: &str) -> Result<bool, FabricError> {
        let resp = self
            .http
            .post(self.endpoint("/lease/release"))
            .header("x-galxai-internal-secret", &self.internal_secret)
            .json(&serde_json::json!({ "key": key, "owner": owner }))
            .send()
            .await
            .map_err(|e| {
                FabricError::BadRequest(format!("Cloudflare DO lease release failed: {e}"))
            })?;
        if !resp.status().is_success() {
            return Ok(false);
        }
        let parsed: ReleaseResp = resp
            .json()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare DO release decode: {e}")))?;
        Ok(parsed.released)
    }

    pub async fn poll_changes(&self, since_seq: i64) -> Result<Vec<CoordChangeEvent>, FabricError> {
        let url = format!("{}?since={since_seq}", self.endpoint("/changes"));
        let resp = self
            .http
            .get(&url)
            .header("x-galxai-internal-secret", &self.internal_secret)
            .send()
            .await
            .map_err(|e| {
                FabricError::BadRequest(format!("Cloudflare DO changes poll failed: {e}"))
            })?;
        if !resp.status().is_success() {
            return Err(FabricError::BadRequest(format!(
                "Cloudflare DO changes returned HTTP {}",
                resp.status()
            )));
        }
        let parsed: ChangesResp = resp
            .json()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare DO changes decode: {e}")))?;
        Ok(parsed.changes)
    }

    pub fn get_ver_sync(&self, key: &str) -> Result<u64, FabricError> {
        let client = self.clone();
        let k = key.to_string();
        run_on_cf_bridge(move || async move { client.get_ver(&k).await })
    }

    pub fn get_state_sync(&self, key: &str) -> Result<Option<(u64, Vec<u8>)>, FabricError> {
        let client = self.clone();
        let k = key.to_string();
        run_on_cf_bridge(move || async move { client.get_state(&k).await })
    }

    pub fn cas_state_sync(
        &self,
        key: &str,
        expected_ver: Option<u64>,
        next_ver: Option<u64>,
        value: &[u8],
    ) -> Result<Option<u64>, FabricError> {
        let client = self.clone();
        let k = key.to_string();
        let bytes = value.to_vec();
        run_on_cf_bridge(move || async move {
            client.cas_state(&k, expected_ver, next_ver, &bytes).await
        })
    }

    pub fn del_keys_sync(&self, keys: &[&str]) -> Result<(), FabricError> {
        let client = self.clone();
        let owned: Vec<String> = keys.iter().map(|s| (*s).to_string()).collect();
        run_on_cf_bridge(move || async move { client.del_keys(&owned).await })
    }

    pub fn acquire_lease_sync(
        &self,
        key: &str,
        owner: &str,
        ttl_ms: u64,
    ) -> Result<bool, FabricError> {
        let client = self.clone();
        let k = key.to_string();
        let o = owner.to_string();
        run_on_cf_bridge(move || async move { client.acquire_lease(&k, &o, ttl_ms).await })
    }

    pub fn release_lease_sync(&self, key: &str, owner: &str) -> Result<bool, FabricError> {
        let client = self.clone();
        let k = key.to_string();
        let o = owner.to_string();
        run_on_cf_bridge(move || async move { client.release_lease(&k, &o).await })
    }
}
