// [LAYER: INFRASTRUCTURE]
use chrono::{DateTime, Utc};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, AUTHORIZATION, CONTENT_TYPE, HOST};
use serde::{Deserialize, Serialize};

use crate::domain::types::{FabricError, ProviderKind};
use crate::plumbing::crypto::{hmac_sha256, sha256_hex};

const CF_API_BASE: &str = "https://api.cloudflare.com/client/v4";

/// Cloudflare AI Gateway endpoint builder for unified edge caching, rate-limiting, and telemetry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudflareAiGateway {
    pub account_id: String,
    pub gateway_id: String,
}

impl CloudflareAiGateway {
    pub fn parse(raw: &str) -> Result<Self, FabricError> {
        let trimmed = raw.trim().trim_end_matches('/');
        let path = trimmed
            .strip_prefix("https://gateway.ai.cloudflare.com/v1/")
            .unwrap_or(trimmed);
        let (account_id, gateway_id) = path.split_once('/').ok_or_else(|| {
            FabricError::BadRequest(format!(
                "Invalid Cloudflare AI Gateway '{raw}': expected <account_id>/<gateway_id>"
            ))
        })?;
        let acct = account_id.trim();
        let gw = gateway_id.split('/').next().unwrap_or("").trim();
        let valid_seg = |s: &str| {
            !s.is_empty()
                && s.len() <= 128
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
                && !s.contains("..")
        };
        if !valid_seg(acct) || !valid_seg(gw) {
            return Err(FabricError::BadRequest(format!(
                "Invalid Cloudflare AI Gateway '{raw}': invalid account_id or gateway_id"
            )));
        }
        Ok(Self {
            account_id: acct.to_string(),
            gateway_id: gw.to_string(),
        })
    }

    pub fn endpoint_for(&self, provider: ProviderKind) -> String {
        self.endpoint_for_provider_id(provider, "")
    }

    pub fn endpoint_for_provider_id(&self, provider: ProviderKind, provider_id: &str) -> String {
        let slug = if provider_id.trim().eq_ignore_ascii_case("workers-ai") {
            "workers-ai/v1"
        } else {
            match provider {
                ProviderKind::OpenAI => "openai",
                ProviderKind::Anthropic => "anthropic",
                ProviderKind::Google => "google-ai-studio/v1beta",
            }
        };
        format!(
            "https://gateway.ai.cloudflare.com/v1/{}/{}/{}",
            self.account_id, self.gateway_id, slug
        )
    }
}

/// Cloudflare D1 REST API client for serverless SQLite queries.
#[derive(Clone)]
pub struct CloudflareD1Client {
    http: reqwest::Client,
    base_url: String,
    account_id: String,
    database_id: String,
    api_token: String,
}

impl std::fmt::Debug for CloudflareD1Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudflareD1Client")
            .field("base_url", &self.base_url)
            .field("account_id", &self.account_id)
            .field("database_id", &self.database_id)
            .field("api_token", &"[REDACTED]")
            .finish()
    }
}

#[derive(Debug, Deserialize)]
struct D1ApiResponse {
    success: bool,
    #[serde(default)]
    errors: Vec<serde_json::Value>,
    #[serde(default)]
    result: Vec<D1QueryResult>,
}

#[derive(Debug, Deserialize)]
struct D1QueryResult {
    #[serde(default)]
    results: Vec<serde_json::Value>,
}

fn cloudflare_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(5))
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

impl CloudflareD1Client {
    pub fn new(
        account_id: impl Into<String>,
        database_id: impl Into<String>,
        api_token: impl Into<String>,
    ) -> Self {
        Self::with_base_url(CF_API_BASE, account_id, database_id, api_token)
    }

    pub fn with_base_url(
        base_url: impl Into<String>,
        account_id: impl Into<String>,
        database_id: impl Into<String>,
        api_token: impl Into<String>,
    ) -> Self {
        Self {
            http: cloudflare_http_client(),
            base_url: base_url.into().trim_end_matches('/').to_string(),
            account_id: account_id.into(),
            database_id: database_id.into(),
            api_token: api_token.into(),
        }
    }

    pub async fn query(
        &self,
        sql: &str,
        params: Vec<serde_json::Value>,
    ) -> Result<Vec<serde_json::Value>, FabricError> {
        let url = format!(
            "{}/accounts/{}/d1/database/{}/query",
            self.base_url, self.account_id, self.database_id
        );
        let resp = self
            .http
            .post(&url)
            .bearer_auth(&self.api_token)
            .json(&serde_json::json!({ "sql": sql, "params": params }))
            .send()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare D1 request failed: {e}")))?;

        let status = resp.status();
        let parsed: D1ApiResponse = resp
            .json()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare D1 decode failed: {e}")))?;
        if !status.is_success() || !parsed.success {
            return Err(FabricError::BadRequest(format!(
                "Cloudflare D1 query error ({status}): {:?}",
                parsed.errors
            )));
        }
        Ok(parsed
            .result
            .into_iter()
            .next()
            .map(|r| r.results)
            .unwrap_or_default())
    }
}

/// Cloudflare Queues REST producer & pull-consumer client (no external broker required).
#[derive(Clone)]
pub struct CloudflareQueueClient {
    http: reqwest::Client,
    base_url: String,
    account_id: String,
    queue_id: String,
    api_token: String,
}

impl std::fmt::Debug for CloudflareQueueClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudflareQueueClient")
            .field("base_url", &self.base_url)
            .field("account_id", &self.account_id)
            .field("queue_id", &self.queue_id)
            .field("api_token", &"[REDACTED]")
            .finish()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PulledQueueMessage {
    pub id: String,
    pub lease_id: String,
    pub body: serde_json::Value,
    #[serde(default)]
    pub attempts: u32,
}

#[derive(Debug, Deserialize)]
struct QueuePullEnvelope {
    success: bool,
    #[serde(default)]
    result: QueuePullResult,
}

#[derive(Debug, Default, Deserialize)]
struct QueuePullResult {
    #[serde(default)]
    messages: Vec<PulledQueueMessage>,
}

impl CloudflareQueueClient {
    pub fn new(
        account_id: impl Into<String>,
        queue_id: impl Into<String>,
        api_token: impl Into<String>,
    ) -> Self {
        Self::with_base_url(CF_API_BASE, account_id, queue_id, api_token)
    }

    pub fn with_base_url(
        base_url: impl Into<String>,
        account_id: impl Into<String>,
        queue_id: impl Into<String>,
        api_token: impl Into<String>,
    ) -> Self {
        Self {
            http: cloudflare_http_client(),
            base_url: base_url.into().trim_end_matches('/').to_string(),
            account_id: account_id.into(),
            queue_id: queue_id.into(),
            api_token: api_token.into(),
        }
    }

    pub async fn push_message(&self, body: &serde_json::Value) -> Result<(), FabricError> {
        let url = format!(
            "{}/accounts/{}/queues/{}/messages",
            self.base_url, self.account_id, self.queue_id
        );
        let resp = self
            .http
            .post(&url)
            .bearer_auth(&self.api_token)
            .json(&serde_json::json!({ "body": body }))
            .send()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare Queue push failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(FabricError::BadRequest(format!(
                "Cloudflare Queue push returned HTTP {}",
                resp.status()
            )));
        }
        Ok(())
    }

    pub async fn pull_messages(
        &self,
        batch_size: u8,
        visibility_timeout_ms: u64,
    ) -> Result<Vec<PulledQueueMessage>, FabricError> {
        let url = format!(
            "{}/accounts/{}/queues/{}/messages/pull",
            self.base_url, self.account_id, self.queue_id
        );
        let resp = self
            .http
            .post(&url)
            .bearer_auth(&self.api_token)
            .json(&serde_json::json!({
                "batch_size": batch_size.clamp(1, 100),
                "visibility_timeout_ms": visibility_timeout_ms.max(1_000)
            }))
            .send()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare Queue pull failed: {e}")))?;
        let status = resp.status();
        let env: QueuePullEnvelope = resp
            .json()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare Queue decode failed: {e}")))?;
        if !status.is_success() || !env.success {
            return Err(FabricError::BadRequest(format!(
                "Cloudflare Queue pull returned HTTP {status}"
            )));
        }
        Ok(env.result.messages)
    }

    pub async fn ack_messages(&self, lease_ids: &[String]) -> Result<(), FabricError> {
        if lease_ids.is_empty() {
            return Ok(());
        }
        let url = format!(
            "{}/accounts/{}/queues/{}/messages/ack",
            self.base_url, self.account_id, self.queue_id
        );
        let acks: Vec<serde_json::Value> = lease_ids
            .iter()
            .map(|id| serde_json::json!({ "lease_id": id }))
            .collect();
        let resp = self
            .http
            .post(&url)
            .bearer_auth(&self.api_token)
            .json(&serde_json::json!({ "acks": acks }))
            .send()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare Queue ack failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(FabricError::BadRequest(format!(
                "Cloudflare Queue ack returned HTTP {}",
                resp.status()
            )));
        }
        Ok(())
    }
}

/// Outcome of a conditional Cloudflare R2 `PUT` using S3 `If-Match` / `If-None-Match` preconditions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CasPutOutcome {
    Committed(Option<String>),
    Conflict,
}

/// Cloudflare R2 S3-compatible object store client with pure-Rust AWS SigV4 signing.
#[derive(Clone)]
pub struct CloudflareR2Client {
    http: reqwest::Client,
    endpoint: String,
    bucket: String,
    access_key_id: String,
    secret_access_key: String,
}

impl std::fmt::Debug for CloudflareR2Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudflareR2Client")
            .field("endpoint", &self.endpoint)
            .field("bucket", &self.bucket)
            .field("access_key_id", &"[REDACTED]")
            .field("secret_access_key", &"[REDACTED]")
            .finish()
    }
}

impl CloudflareR2Client {
    pub fn new(
        account_id: impl Into<String>,
        bucket: impl Into<String>,
        access_key_id: impl Into<String>,
        secret_access_key: impl Into<String>,
    ) -> Self {
        let acct = account_id.into();
        Self::with_endpoint(
            format!("https://{acct}.r2.cloudflarestorage.com"),
            bucket,
            access_key_id,
            secret_access_key,
        )
    }

    pub fn with_endpoint(
        endpoint: impl Into<String>,
        bucket: impl Into<String>,
        access_key_id: impl Into<String>,
        secret_access_key: impl Into<String>,
    ) -> Self {
        Self {
            http: cloudflare_http_client(),
            endpoint: endpoint.into().trim_end_matches('/').to_string(),
            bucket: bucket.into(),
            access_key_id: access_key_id.into(),
            secret_access_key: secret_access_key.into(),
        }
    }

    fn object_url_and_uri(&self, key: &str) -> (String, String) {
        let clean_key = key.trim_start_matches('/');
        let encoded_key = encode_s3_uri_segments(clean_key);
        let uri = format!("/{}/{}", self.bucket, encoded_key);
        let url = format!("{}{}", self.endpoint, uri);
        (url, uri)
    }

    fn host_header(&self) -> String {
        self.endpoint
            .strip_prefix("https://")
            .or_else(|| self.endpoint.strip_prefix("http://"))
            .unwrap_or(&self.endpoint)
            .split('/')
            .next()
            .unwrap_or("")
            .to_string()
    }

    pub async fn put_object(
        &self,
        key: &str,
        body: Vec<u8>,
        content_type: &str,
    ) -> Result<(), FabricError> {
        let _ = self
            .put_object_conditional(key, body, content_type, None, false)
            .await?;
        Ok(())
    }

    /// Executes an atomic conditional `PUT` directly against Cloudflare R2 using S3
    /// `If-Match: <etag>` or `If-None-Match: *` headers signed in AWS SigV4.
    /// Returns `CasPutOutcome::Conflict` on HTTP `412 Precondition Failed` or `409`.
    pub async fn put_object_conditional(
        &self,
        key: &str,
        body: Vec<u8>,
        content_type: &str,
        if_match: Option<&str>,
        if_none_match_star: bool,
    ) -> Result<CasPutOutcome, FabricError> {
        let (url, uri) = self.object_url_and_uri(key);
        let headers = self.signed_headers_with_preconditions(
            "PUT",
            &uri,
            &body,
            Utc::now(),
            Some(content_type),
            if_match,
            if_none_match_star,
        )?;
        let resp = self
            .http
            .put(&url)
            .headers(headers)
            .body(body)
            .send()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare R2 PUT failed: {e}")))?;
        let code = resp.status().as_u16();
        if code == 412 || code == 409 {
            return Ok(CasPutOutcome::Conflict);
        }
        if !resp.status().is_success() {
            return Err(FabricError::BadRequest(format!(
                "Cloudflare R2 PUT returned HTTP {}",
                resp.status()
            )));
        }
        let etag = resp
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(ToString::to_string);
        Ok(CasPutOutcome::Committed(etag))
    }

    pub async fn get_object(&self, key: &str) -> Result<Option<Vec<u8>>, FabricError> {
        Ok(self
            .get_object_with_etag(key)
            .await?
            .map(|(bytes, _)| bytes))
    }

    pub async fn get_object_with_etag(
        &self,
        key: &str,
    ) -> Result<Option<(Vec<u8>, Option<String>)>, FabricError> {
        let (url, uri) = self.object_url_and_uri(key);
        let headers = self.signed_headers("GET", &uri, b"", Utc::now(), None)?;
        let resp = self
            .http
            .get(&url)
            .headers(headers)
            .send()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare R2 GET failed: {e}")))?;
        if resp.status().as_u16() == 404 {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(FabricError::BadRequest(format!(
                "Cloudflare R2 GET returned HTTP {}",
                resp.status()
            )));
        }
        let etag = resp
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(ToString::to_string);
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare R2 read failed: {e}")))?;
        Ok(Some((bytes.to_vec(), etag)))
    }

    pub async fn head_object(&self, key: &str) -> Result<bool, FabricError> {
        let (url, uri) = self.object_url_and_uri(key);
        let headers = self.signed_headers("HEAD", &uri, b"", Utc::now(), None)?;
        let resp = self
            .http
            .head(&url)
            .headers(headers)
            .send()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare R2 HEAD failed: {e}")))?;
        if resp.status().as_u16() == 404 {
            return Ok(false);
        }
        if !resp.status().is_success() {
            return Err(FabricError::BadRequest(format!(
                "Cloudflare R2 HEAD returned HTTP {}",
                resp.status()
            )));
        }
        Ok(true)
    }

    pub async fn head_object_etag(&self, key: &str) -> Result<Option<String>, FabricError> {
        let (url, uri) = self.object_url_and_uri(key);
        let headers = self.signed_headers("HEAD", &uri, b"", Utc::now(), None)?;
        let resp = self
            .http
            .head(&url)
            .headers(headers)
            .send()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare R2 HEAD failed: {e}")))?;
        if resp.status().as_u16() == 404 {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(FabricError::BadRequest(format!(
                "Cloudflare R2 HEAD returned HTTP {}",
                resp.status()
            )));
        }
        let tag = resp
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        Ok(tag)
    }

    pub async fn delete_object(&self, key: &str) -> Result<(), FabricError> {
        let (url, uri) = self.object_url_and_uri(key);
        let headers = self.signed_headers("DELETE", &uri, b"", Utc::now(), None)?;
        let resp = self
            .http
            .delete(&url)
            .headers(headers)
            .send()
            .await
            .map_err(|e| FabricError::BadRequest(format!("Cloudflare R2 DELETE failed: {e}")))?;
        if !resp.status().is_success() && resp.status().as_u16() != 404 {
            return Err(FabricError::BadRequest(format!(
                "Cloudflare R2 DELETE returned HTTP {}",
                resp.status()
            )));
        }
        Ok(())
    }

    pub fn signed_headers(
        &self,
        method: &str,
        canonical_uri: &str,
        payload: &[u8],
        now: DateTime<Utc>,
        content_type: Option<&str>,
    ) -> Result<HeaderMap, FabricError> {
        self.signed_headers_with_preconditions(
            method,
            canonical_uri,
            payload,
            now,
            content_type,
            None,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn signed_headers_with_preconditions(
        &self,
        method: &str,
        canonical_uri: &str,
        payload: &[u8],
        now: DateTime<Utc>,
        content_type: Option<&str>,
        if_match: Option<&str>,
        if_none_match_star: bool,
    ) -> Result<HeaderMap, FabricError> {
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date_stamp = now.format("%Y%m%d").to_string();
        let payload_hash = sha256_hex(payload);
        let host = self.host_header();

        // Alphabetical order for SigV4 canonical headers:
        // host < if-match < if-none-match < x-amz-content-sha256 < x-amz-date
        let mut canonical_headers = format!("host:{host}\n");
        let mut signed_names = vec!["host"];
        if let Some(etag) = if_match {
            let clean_etag = etag.trim();
            if clean_etag.contains(['\r', '\n']) {
                return Err(FabricError::BadRequest(
                    "invalid if-match header: control characters forbidden".to_string(),
                ));
            }
            canonical_headers.push_str(&format!("if-match:{clean_etag}\n"));
            signed_names.push("if-match");
        }
        if if_none_match_star {
            canonical_headers.push_str("if-none-match:*\n");
            signed_names.push("if-none-match");
        }
        canonical_headers.push_str(&format!(
            "x-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
        ));
        signed_names.push("x-amz-content-sha256");
        signed_names.push("x-amz-date");
        let signed_headers_list = signed_names.join(";");

        let canonical_request = format!(
            "{method}\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers_list}\n{payload_hash}"
        );

        let scope = format!("{date_stamp}/auto/s3/aws4_request");
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
            sha256_hex(canonical_request.as_bytes())
        );

        let k_date = hmac_sha256(
            format!("AWS4{}", self.secret_access_key).as_bytes(),
            date_stamp.as_bytes(),
        );
        let k_region = hmac_sha256(&k_date, b"auto");
        let k_service = hmac_sha256(&k_region, b"s3");
        let k_signing = hmac_sha256(&k_service, b"aws4_request");
        let signature = hex::encode(hmac_sha256(&k_signing, string_to_sign.as_bytes()));

        let auth = format!(
            "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers_list}, Signature={signature}",
            self.access_key_id
        );

        let mut headers = HeaderMap::new();
        headers.insert(
            HOST,
            HeaderValue::from_str(&host)
                .map_err(|e| FabricError::BadRequest(format!("invalid host header: {e}")))?,
        );
        if let Some(etag) = if_match {
            headers.insert(
                HeaderName::from_static("if-match"),
                HeaderValue::from_str(etag.trim()).map_err(|e| {
                    FabricError::BadRequest(format!("invalid if-match header: {e}"))
                })?,
            );
        }
        if if_none_match_star {
            headers.insert(
                HeaderName::from_static("if-none-match"),
                HeaderValue::from_static("*"),
            );
        }
        headers.insert(
            HeaderName::from_static("x-amz-date"),
            HeaderValue::from_str(&amz_date)
                .map_err(|e| FabricError::BadRequest(format!("invalid amz-date: {e}")))?,
        );
        headers.insert(
            HeaderName::from_static("x-amz-content-sha256"),
            HeaderValue::from_str(&payload_hash)
                .map_err(|e| FabricError::BadRequest(format!("invalid payload hash: {e}")))?,
        );
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&auth)
                .map_err(|e| FabricError::BadRequest(format!("invalid auth header: {e}")))?,
        );
        if let Some(ct) = content_type {
            headers.insert(
                CONTENT_TYPE,
                HeaderValue::from_str(ct)
                    .map_err(|e| FabricError::BadRequest(format!("invalid content-type: {e}")))?,
            );
        }
        Ok(headers)
    }
}

fn encode_s3_uri_segments(path: &str) -> String {
    path.split('/')
        .map(|seg| {
            let mut out = String::with_capacity(seg.len());
            for &b in seg.as_bytes() {
                if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                    out.push(b as char);
                } else {
                    out.push_str(&format!("%{b:02X}"));
                }
            }
            out
        })
        .collect::<Vec<_>>()
        .join("/")
}
