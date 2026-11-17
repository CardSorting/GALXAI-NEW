// [LAYER: INFRASTRUCTURE]
//! Incremental multi-dialect SSE streaming adapter for GALXAI's live `response.delta` pipeline.
//!
//! Decouples GALXAI's real-time SSE chunk delivery from `heav3ns_micro::provider::HttpProvider::complete`
//! so `HEAV3NS-MICRO` can be updated cleanly without local streaming patches.

use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::time::Duration;

use heav3ns_micro::domain::types::provider_registry::WireDialect;
use heav3ns_micro::provider::{parse_sse_stream, ProviderError as MicroProviderError};
use serde_json::{json, Value};

use crate::domain::interfaces::TextDeltaCallback;
use crate::domain::types::{ChatMessage, FabricError, ProviderKind, UsageRecord};
use crate::infrastructure::sse_dialects::{
    build_streaming_payload, extract_non_stream_json, flush_sse_event, process_sse_line,
    resolve_streaming_url, sanitize_provider_error_text, StreamingToolSlot,
};

const MAX_STREAM_BODY_BYTES: usize = 16 * 1024 * 1024;
const MAX_ERROR_BODY_BYTES: usize = 1024 * 1024;

static STREAMING_HTTP_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();

fn shared_streaming_client(
    provider: ProviderKind,
) -> Result<&'static reqwest::Client, FabricError> {
    let res = STREAMING_HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .pool_max_idle_per_host(32)
            .build()
            .map_err(|e| format!("failed to build HTTP client: {e}"))
    });
    match res {
        Ok(client) => Ok(client),
        Err(msg) => Err(FabricError::ProviderError {
            provider,
            message: msg.clone(),
            rate_limited: false,
            timeout: false,
        }),
    }
}

pub(crate) struct StreamedSseResult {
    pub full_text: String,
    pub tool_calls: Vec<Value>,
    pub usage: UsageRecord,
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn execute_streaming_sse(
    provider: ProviderKind,
    provider_id: &str,
    endpoint: &str,
    dialect: WireDialect,
    api_key: &str,
    model: &str,
    messages: &[ChatMessage],
    max_tokens: usize,
    temperature: f32,
    reasoning_effort: Option<&str>,
    timeout_ms: u64,
    on_delta: &TextDeltaCallback,
) -> Result<StreamedSseResult, FabricError> {
    let client = shared_streaming_client(provider)?;

    let url = resolve_streaming_url(endpoint, dialect, model);
    let payload = build_streaming_payload(
        dialect,
        model,
        messages,
        max_tokens,
        temperature,
        reasoning_effort,
    );

    let mut req_builder = client
        .post(&url)
        .timeout(Duration::from_millis(timeout_ms))
        .header("content-type", "application/json")
        .header("accept", "text/event-stream");

    req_builder = match dialect {
        WireDialect::AnthropicMessages => req_builder
            .header("x-api-key", api_key)
            .header("anthropic-version", "2023-06-01"),
        WireDialect::GoogleGemini => req_builder.header("x-goog-api-key", api_key),
        WireDialect::ChatCompletions | WireDialect::OpenAiResponses => {
            if api_key.trim().is_empty() {
                req_builder
            } else {
                req_builder.bearer_auth(api_key)
            }
        }
    };

    let fut = async {
        let resp = req_builder.json(&payload).send().await.map_err(|e| {
            let is_timeout = e.is_timeout();
            let msg = e.without_url().to_string();
            FabricError::ProviderError {
                provider,
                message: if is_timeout {
                    format!("provider streaming request timed out after {timeout_ms}ms")
                } else {
                    sanitize_provider_error_text(api_key, &msg)
                },
                rate_limited: false,
                timeout: is_timeout,
            }
        })?;

        let status = resp.status().as_u16();
        let content_type = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        if !(200..300).contains(&status) {
            let body = read_bounded_text(resp, MAX_ERROR_BODY_BYTES, provider, api_key).await?;
            let safe_body = sanitize_provider_error_text(api_key, &body);
            return Err(FabricError::ProviderError {
                provider,
                message: format!("HTTP {status}: {safe_body}"),
                rate_limited: status == 429,
                timeout: status == 408 || status == 504,
            });
        }

        if content_type.contains("text/event-stream") {
            return consume_sse_chunks(resp, provider, dialect, api_key, messages, on_delta).await;
        }

        let body = read_bounded_text(resp, MAX_STREAM_BODY_BYTES, provider, api_key).await?;
        let trimmed = body.trim_start();
        if trimmed.starts_with("data:") || trimmed.starts_with("event:") || trimmed.starts_with(':')
        {
            let parsed =
                parse_sse_stream(&body, provider_id).map_err(|e| FabricError::ProviderError {
                    provider,
                    message: sanitize_provider_error_text(api_key, &e.to_string()),
                    rate_limited: false,
                    timeout: false,
                })?;
            let full_text = parsed.content.unwrap_or_default();
            if !full_text.is_empty() {
                on_delta(&full_text);
            }
            let usage = parsed
                .usage
                .map(|u| UsageRecord {
                    prompt_tokens: u.prompt_tokens as u32,
                    completion_tokens: u.completion_tokens as u32,
                    total_tokens: (u.prompt_tokens + u.completion_tokens) as u32,
                })
                .unwrap_or_else(|| estimate_usage(messages, &full_text));
            let tool_calls: Vec<Value> = parsed
                .tool_calls
                .into_iter()
                .filter_map(|tc| serde_json::to_value(tc).ok())
                .collect();
            return Ok(StreamedSseResult {
                full_text,
                tool_calls,
                usage,
            });
        }

        let json_body: Value =
            serde_json::from_str(&body).map_err(|e| FabricError::ProviderError {
                provider,
                message: format!("Invalid JSON from provider: {e}"),
                rate_limited: false,
                timeout: false,
            })?;
        if let Some(err_obj) = json_body.get("error").filter(|e| !e.is_null()) {
            let msg = err_obj
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or(&body);
            let err_type = err_obj
                .get("type")
                .or_else(|| err_obj.get("code"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            let rate_limited = err_type.contains("rate_limit")
                || err_type.contains("overloaded")
                || err_obj.get("status").and_then(Value::as_u64) == Some(429)
                || msg.contains("429");
            return Err(FabricError::ProviderError {
                provider,
                message: sanitize_provider_error_text(api_key, msg),
                rate_limited,
                timeout: false,
            });
        }
        let (full_text, tool_calls, usage_opt) = extract_non_stream_json(&json_body, dialect);
        if !full_text.is_empty() {
            on_delta(&full_text);
        }
        let usage = usage_opt.unwrap_or_else(|| estimate_usage(messages, &full_text));
        Ok(StreamedSseResult {
            full_text,
            tool_calls,
            usage,
        })
    };

    tokio::time::timeout(Duration::from_millis(timeout_ms.saturating_add(5_000)), fut)
        .await
        .map_err(|_| FabricError::ProviderError {
            provider,
            message: format!("provider streaming request timed out after {timeout_ms}ms"),
            rate_limited: false,
            timeout: true,
        })?
}

async fn read_bounded_text(
    mut resp: reqwest::Response,
    max_bytes: usize,
    provider: ProviderKind,
    api_key: &str,
) -> Result<String, FabricError> {
    let mut buf = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|e| {
        let is_timeout = e.is_timeout();
        let msg = e.without_url().to_string();
        FabricError::ProviderError {
            provider,
            message: if is_timeout {
                "provider streaming request timed out".to_string()
            } else {
                sanitize_provider_error_text(api_key, &msg)
            },
            rate_limited: false,
            timeout: is_timeout,
        }
    })? {
        if buf.len().saturating_add(chunk.len()) > max_bytes {
            return Err(FabricError::ProviderError {
                provider,
                message: format!("HTTP response body exceeded {max_bytes}-byte safety cap"),
                rate_limited: false,
                timeout: false,
            });
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

async fn consume_sse_chunks(
    mut resp: reqwest::Response,
    provider: ProviderKind,
    dialect: WireDialect,
    api_key: &str,
    messages: &[ChatMessage],
    on_delta: &TextDeltaCallback,
) -> Result<StreamedSseResult, FabricError> {
    let mut total_bytes = 0usize;
    let mut line_buf: Vec<u8> = Vec::new();
    let mut data_buf = String::new();
    let mut event_name: Option<String> = None;
    let mut full_text = String::new();
    let mut tool_slots: BTreeMap<usize, StreamingToolSlot> = BTreeMap::new();
    let mut usage: Option<UsageRecord> = None;

    while let Some(chunk) = resp.chunk().await.map_err(|e| {
        let is_timeout = e.is_timeout();
        let msg = e.without_url().to_string();
        FabricError::ProviderError {
            provider,
            message: if is_timeout {
                "provider streaming request timed out".to_string()
            } else {
                sanitize_provider_error_text(api_key, &msg)
            },
            rate_limited: false,
            timeout: is_timeout,
        }
    })? {
        total_bytes = total_bytes.saturating_add(chunk.len());
        if total_bytes > MAX_STREAM_BODY_BYTES {
            return Err(FabricError::ProviderError {
                provider,
                message: format!("SSE stream exceeded {MAX_STREAM_BODY_BYTES}-byte safety cap"),
                rate_limited: false,
                timeout: false,
            });
        }

        let mut start = 0usize;
        for (idx, &b) in chunk.iter().enumerate() {
            if b == b'\n' {
                let slice = &chunk[start..idx];
                let line = if line_buf.is_empty() {
                    String::from_utf8_lossy(slice).into_owned()
                } else {
                    line_buf.extend_from_slice(slice);
                    let taken = std::mem::take(&mut line_buf);
                    String::from_utf8_lossy(&taken).into_owned()
                };
                process_sse_line(
                    line.trim_end_matches('\r'),
                    &mut event_name,
                    &mut data_buf,
                    provider,
                    api_key,
                    dialect,
                    &mut full_text,
                    &mut tool_slots,
                    &mut usage,
                    on_delta,
                )?;
                start = idx + 1;
            }
        }
        if start < chunk.len() {
            line_buf.extend_from_slice(&chunk[start..]);
        }
    }

    if !line_buf.is_empty() {
        let line = String::from_utf8_lossy(&line_buf).into_owned();
        process_sse_line(
            line.trim_end_matches('\r'),
            &mut event_name,
            &mut data_buf,
            provider,
            api_key,
            dialect,
            &mut full_text,
            &mut tool_slots,
            &mut usage,
            on_delta,
        )?;
    }
    if !data_buf.is_empty() {
        flush_sse_event(
            &mut event_name,
            &mut data_buf,
            provider,
            api_key,
            dialect,
            &mut full_text,
            &mut tool_slots,
            &mut usage,
            on_delta,
        )?;
    }

    let tool_calls = tool_slots
        .into_values()
        .filter(|s| !s.name.is_empty())
        .map(|s| {
            json!({
                "id": s.id,
                "type": "function",
                "function": {
                    "name": s.name,
                    "arguments": if s.arguments.is_empty() { "{}" } else { s.arguments.as_str() },
                }
            })
        })
        .collect();
    let resolved_usage = usage.unwrap_or_else(|| estimate_usage(messages, &full_text));
    Ok(StreamedSseResult {
        full_text,
        tool_calls,
        usage: resolved_usage,
    })
}

fn estimate_usage(messages: &[ChatMessage], full_text: &str) -> UsageRecord {
    let prompt_tokens = messages
        .iter()
        .map(|m| (m.content.split_whitespace().count() as u32).max(1))
        .sum::<u32>()
        .max(1);
    let completion_tokens = (full_text.split_whitespace().count() as u32).max(1);
    UsageRecord {
        prompt_tokens,
        completion_tokens,
        total_tokens: prompt_tokens + completion_tokens,
    }
}

pub(crate) fn map_micro_provider_error(
    provider: ProviderKind,
    api_key: &str,
    err: MicroProviderError,
) -> FabricError {
    match err {
        MicroProviderError::HttpStatus { status, body, .. } => {
            let safe_body = sanitize_provider_error_text(api_key, &body);
            FabricError::ProviderError {
                provider,
                message: format!("HTTP {status}: {safe_body}"),
                rate_limited: status == 429,
                timeout: status == 408 || status == 504,
            }
        }
        MicroProviderError::Timeout => FabricError::ProviderError {
            provider,
            message: "provider request timed out".to_string(),
            rate_limited: false,
            timeout: true,
        },
        MicroProviderError::Cancelled => FabricError::ProviderError {
            provider,
            message: "provider request cancelled".to_string(),
            rate_limited: false,
            timeout: false,
        },
        MicroProviderError::Transport(msg) => FabricError::ProviderError {
            provider,
            message: sanitize_provider_error_text(api_key, &msg),
            rate_limited: false,
            timeout: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_provider_error_text_redacts_key() {
        let out = sanitize_provider_error_text("my-secret-tok", "Auth failed for my-secret-tok!");
        assert!(!out.contains("my-secret-tok"));
        assert!(out.contains("[REDACTED_KEY]"));
    }
}
