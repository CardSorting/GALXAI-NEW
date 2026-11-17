// [LAYER: INFRASTRUCTURE]
//! Wire-dialect payload builders, SSE event parsers, and non-streaming JSON extractors
//! for GALXAI's incremental SSE adapter (`src/infrastructure/sse_stream.rs`).

use std::collections::BTreeMap;

use heav3ns_micro::domain::types::provider_registry::WireDialect;
use heav3ns_micro::parser::DeterministicSecretRedactor;
use serde_json::{json, Value};

use crate::domain::interfaces::TextDeltaCallback;
use crate::domain::types::{ChatMessage, FabricError, ProviderKind, UsageRecord};

#[derive(Default)]
pub(crate) struct StreamingToolSlot {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

pub(crate) fn resolve_streaming_url(endpoint: &str, dialect: WireDialect, model: &str) -> String {
    let base = endpoint.trim_end_matches('/');
    match dialect {
        WireDialect::ChatCompletions => {
            if base.ends_with("/chat/completions") {
                base.to_string()
            } else {
                format!("{base}/chat/completions")
            }
        }
        WireDialect::OpenAiResponses => {
            if base.ends_with("/responses") {
                base.to_string()
            } else {
                format!("{base}/responses")
            }
        }
        WireDialect::AnthropicMessages => {
            if base.ends_with("/messages") {
                base.to_string()
            } else if base.ends_with("/v1") {
                format!("{base}/messages")
            } else {
                format!("{base}/v1/messages")
            }
        }
        WireDialect::GoogleGemini => {
            let raw = model.strip_prefix("models/").unwrap_or(model);
            let clean_model: String = raw
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
                .collect();
            format!("{base}/models/{clean_model}:streamGenerateContent?alt=sse")
        }
    }
}

fn uses_max_completion_tokens(model: &str) -> bool {
    let lc = model.trim().to_ascii_lowercase();
    lc.starts_with("o1") || lc.starts_with("o3") || lc.starts_with("o4") || lc.starts_with("gpt-5")
}

pub(crate) fn build_streaming_payload(
    dialect: WireDialect,
    model: &str,
    messages: &[ChatMessage],
    max_tokens: usize,
    temperature: f32,
    reasoning_effort: Option<&str>,
) -> Value {
    match dialect {
        WireDialect::ChatCompletions => {
            let msgs: Vec<Value> = messages
                .iter()
                .map(|m| json!({ "role": m.role, "content": m.content }))
                .collect();
            let mut obj = serde_json::Map::new();
            obj.insert("model".to_string(), json!(model));
            obj.insert("messages".to_string(), json!(msgs));
            if uses_max_completion_tokens(model) {
                obj.insert("max_completion_tokens".to_string(), json!(max_tokens));
            } else {
                obj.insert("max_tokens".to_string(), json!(max_tokens));
                obj.insert("temperature".to_string(), json!(temperature));
            }
            obj.insert("stream".to_string(), json!(true));
            if let Some(effort) = reasoning_effort {
                obj.insert("reasoning_effort".to_string(), json!(effort));
            }
            Value::Object(obj)
        }
        WireDialect::OpenAiResponses => {
            let input: Vec<Value> = messages
                .iter()
                .map(|m| json!({ "role": m.role, "content": m.content }))
                .collect();
            let mut obj = serde_json::Map::new();
            obj.insert("model".to_string(), json!(model));
            obj.insert("input".to_string(), json!(input));
            obj.insert("max_output_tokens".to_string(), json!(max_tokens));
            obj.insert("stream".to_string(), json!(true));
            if let Some(effort) = reasoning_effort {
                obj.insert("reasoning".to_string(), json!({ "effort": effort }));
            }
            Value::Object(obj)
        }
        WireDialect::AnthropicMessages => {
            let mut system_parts = Vec::new();
            let mut conv = Vec::new();
            for m in messages {
                let role_lc = m.role.trim().to_ascii_lowercase();
                if role_lc == "system" || role_lc == "developer" {
                    system_parts.push(m.content.clone());
                } else {
                    let role = if role_lc == "assistant" || role_lc == "model" {
                        "assistant"
                    } else {
                        "user"
                    };
                    conv.push(json!({ "role": role, "content": m.content }));
                }
            }
            let mut obj = serde_json::Map::new();
            obj.insert("model".to_string(), json!(model));
            obj.insert("messages".to_string(), json!(conv));
            obj.insert("max_tokens".to_string(), json!(max_tokens));
            obj.insert("temperature".to_string(), json!(temperature));
            obj.insert("stream".to_string(), json!(true));
            if !system_parts.is_empty() {
                obj.insert("system".to_string(), json!(system_parts.join("\n\n")));
            }
            Value::Object(obj)
        }
        WireDialect::GoogleGemini => {
            let mut system_parts = Vec::new();
            let mut contents = Vec::new();
            for m in messages {
                let role_lc = m.role.trim().to_ascii_lowercase();
                if role_lc == "system" || role_lc == "developer" {
                    system_parts.push(m.content.clone());
                } else {
                    let role = if role_lc == "assistant" || role_lc == "model" {
                        "model"
                    } else {
                        "user"
                    };
                    contents.push(json!({ "role": role, "parts": [{ "text": m.content }] }));
                }
            }
            let mut obj = serde_json::Map::new();
            obj.insert("contents".to_string(), json!(contents));
            obj.insert(
                "generationConfig".to_string(),
                json!({ "maxOutputTokens": max_tokens, "temperature": temperature }),
            );
            if !system_parts.is_empty() {
                obj.insert(
                    "systemInstruction".to_string(),
                    json!({ "parts": [{ "text": system_parts.join("\n\n") }] }),
                );
            }
            Value::Object(obj)
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_sse_line(
    line: &str,
    event_name: &mut Option<String>,
    data_buf: &mut String,
    provider: ProviderKind,
    api_key: &str,
    dialect: WireDialect,
    full_text: &mut String,
    tool_slots: &mut BTreeMap<usize, StreamingToolSlot>,
    usage: &mut Option<UsageRecord>,
    on_delta: &TextDeltaCallback,
) -> Result<(), FabricError> {
    if line.is_empty() {
        if !data_buf.is_empty() {
            flush_sse_event(
                event_name, data_buf, provider, api_key, dialect, full_text, tool_slots, usage,
                on_delta,
            )?;
        }
        *event_name = None;
        return Ok(());
    }
    if line.starts_with(':') {
        return Ok(());
    }
    if let Some(rest) = line.strip_prefix("event:") {
        *event_name = Some(rest.trim().to_string());
    } else if let Some(rest) = line.strip_prefix("data:") {
        let payload = rest.strip_prefix(' ').unwrap_or(rest);
        if !data_buf.is_empty() {
            data_buf.push('\n');
        }
        data_buf.push_str(payload);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn flush_sse_event(
    event_name: &mut Option<String>,
    data_buf: &mut String,
    provider: ProviderKind,
    api_key: &str,
    dialect: WireDialect,
    full_text: &mut String,
    tool_slots: &mut BTreeMap<usize, StreamingToolSlot>,
    usage: &mut Option<UsageRecord>,
    on_delta: &TextDeltaCallback,
) -> Result<(), FabricError> {
    let raw = std::mem::take(data_buf);
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "[DONE]" {
        *event_name = None;
        return Ok(());
    }
    let val = match serde_json::from_str::<Value>(trimmed) {
        Ok(v) => v,
        Err(_) => {
            let is_err_ev = event_name.as_deref() == Some("error");
            *event_name = None;
            if is_err_ev {
                return Err(FabricError::ProviderError {
                    provider,
                    message: format!(
                        "SSE stream error: {}",
                        sanitize_provider_error_text(api_key, trimmed)
                    ),
                    rate_limited: trimmed.contains("429"),
                    timeout: false,
                });
            }
            return Ok(());
        }
    };

    let is_error_event = event_name.as_deref() == Some("error")
        || matches!(
            val.get("type").and_then(Value::as_str),
            Some("error" | "response.failed")
        )
        || val.get("error").is_some_and(|e| !e.is_null())
        || val.pointer("/response/error").is_some_and(|e| !e.is_null());
    if is_error_event {
        let err_obj = val
            .get("error")
            .filter(|e| !e.is_null())
            .or_else(|| val.pointer("/response/error").filter(|e| !e.is_null()))
            .unwrap_or(&val);
        let msg = err_obj
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or(trimmed);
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
        *event_name = None;
        return Err(FabricError::ProviderError {
            provider,
            message: format!(
                "SSE stream error: {}",
                sanitize_provider_error_text(api_key, msg)
            ),
            rate_limited,
            timeout: false,
        });
    }

    let mut delta_text = String::new();
    match dialect {
        WireDialect::ChatCompletions => {
            if let Some(choices) = val.get("choices").and_then(Value::as_array) {
                for ch in choices {
                    if let Some(t) = ch.pointer("/delta/content").and_then(Value::as_str) {
                        delta_text.push_str(t);
                    }
                    if let Some(tcs) = ch.pointer("/delta/tool_calls").and_then(Value::as_array) {
                        for tc in tcs {
                            let idx = tc.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                            let slot = tool_slots.entry(idx).or_default();
                            if let Some(id) = tc.get("id").and_then(Value::as_str) {
                                slot.id = id.to_string();
                            }
                            if let Some(name) = tc.pointer("/function/name").and_then(Value::as_str)
                            {
                                slot.name.push_str(name);
                            }
                            if let Some(args) =
                                tc.pointer("/function/arguments").and_then(Value::as_str)
                            {
                                slot.arguments.push_str(args);
                            }
                        }
                    }
                }
            }
            if let Some(u) = val.get("usage") {
                if let (Some(p), Some(c)) = (
                    u.get("prompt_tokens").and_then(Value::as_u64),
                    u.get("completion_tokens").and_then(Value::as_u64),
                ) {
                    *usage = Some(UsageRecord {
                        prompt_tokens: p as u32,
                        completion_tokens: c as u32,
                        total_tokens: (p + c) as u32,
                    });
                }
            }
        }
        WireDialect::OpenAiResponses => {
            let ev_type = val
                .get("type")
                .and_then(Value::as_str)
                .or(event_name.as_deref())
                .unwrap_or("");
            if ev_type == "response.output_text.delta" {
                if let Some(t) = val.get("delta").and_then(Value::as_str) {
                    delta_text.push_str(t);
                }
            } else if ev_type == "response.output_item.added"
                && val.pointer("/item/type").and_then(Value::as_str) == Some("function_call")
            {
                let idx = val.get("output_index").and_then(Value::as_u64).unwrap_or(0) as usize;
                let slot = tool_slots.entry(idx).or_default();
                if let Some(id) = val
                    .pointer("/item/call_id")
                    .or_else(|| val.pointer("/item/id"))
                    .and_then(Value::as_str)
                {
                    slot.id = id.to_string();
                }
                if let Some(name) = val.pointer("/item/name").and_then(Value::as_str) {
                    slot.name = name.to_string();
                }
            } else if ev_type == "response.function_call_arguments.delta" {
                let idx = val.get("output_index").and_then(Value::as_u64).unwrap_or(0) as usize;
                if let Some(d) = val.get("delta").and_then(Value::as_str) {
                    tool_slots.entry(idx).or_default().arguments.push_str(d);
                }
            } else if ev_type == "response.function_call_arguments.done" {
                let idx = val.get("output_index").and_then(Value::as_u64).unwrap_or(0) as usize;
                let slot = tool_slots.entry(idx).or_default();
                if slot.arguments.is_empty() {
                    if let Some(args) = val.get("arguments").and_then(Value::as_str) {
                        slot.arguments.push_str(args);
                    }
                }
            }
            if let Some(u) = val.pointer("/response/usage").or_else(|| val.get("usage")) {
                if let (Some(p), Some(c)) = (
                    u.get("input_tokens").and_then(Value::as_u64),
                    u.get("output_tokens").and_then(Value::as_u64),
                ) {
                    *usage = Some(UsageRecord {
                        prompt_tokens: p as u32,
                        completion_tokens: c as u32,
                        total_tokens: (p + c) as u32,
                    });
                }
            }
        }
        WireDialect::AnthropicMessages => {
            let ev_type = val
                .get("type")
                .and_then(Value::as_str)
                .or(event_name.as_deref())
                .unwrap_or("");
            if ev_type == "content_block_start"
                && val.pointer("/content_block/type").and_then(Value::as_str) == Some("tool_use")
            {
                let idx = val.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                let slot = tool_slots.entry(idx).or_default();
                if let Some(id) = val.pointer("/content_block/id").and_then(Value::as_str) {
                    slot.id = id.to_string();
                }
                if let Some(name) = val.pointer("/content_block/name").and_then(Value::as_str) {
                    slot.name = name.to_string();
                }
            } else if ev_type == "content_block_delta" {
                match val.pointer("/delta/type").and_then(Value::as_str) {
                    Some("text_delta") => {
                        if let Some(t) = val.pointer("/delta/text").and_then(Value::as_str) {
                            delta_text.push_str(t);
                        }
                    }
                    Some("input_json_delta") => {
                        let idx = val.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                        if let Some(partial) =
                            val.pointer("/delta/partial_json").and_then(Value::as_str)
                        {
                            tool_slots
                                .entry(idx)
                                .or_default()
                                .arguments
                                .push_str(partial);
                        }
                    }
                    _ => {}
                }
            }
            let in_tok = val
                .pointer("/message/usage/input_tokens")
                .and_then(Value::as_u64)
                .map(|base| {
                    let cached = val
                        .pointer("/message/usage/cache_read_input_tokens")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    let cache_create = val
                        .pointer("/message/usage/cache_creation_input_tokens")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    base + cached + cache_create
                });
            let out_tok = val.pointer("/usage/output_tokens").and_then(Value::as_u64);
            if in_tok.is_some() || out_tok.is_some() {
                let prev = usage.clone().unwrap_or(UsageRecord {
                    prompt_tokens: 0,
                    completion_tokens: 0,
                    total_tokens: 0,
                });
                let p = in_tok.map(|v| v as u32).unwrap_or(prev.prompt_tokens);
                let c = out_tok.map(|v| v as u32).unwrap_or(prev.completion_tokens);
                *usage = Some(UsageRecord {
                    prompt_tokens: p,
                    completion_tokens: c,
                    total_tokens: p + c,
                });
            }
        }
        WireDialect::GoogleGemini => {
            if let Some(parts) = val
                .pointer("/candidates/0/content/parts")
                .and_then(Value::as_array)
            {
                for part in parts {
                    if let Some(t) = part.get("text").and_then(Value::as_str) {
                        delta_text.push_str(t);
                    }
                    if let Some(fc) = part.get("functionCall") {
                        let idx = tool_slots.len();
                        let name = fc.get("name").and_then(Value::as_str).unwrap_or("");
                        let args = fc
                            .get("args")
                            .map(|a| a.to_string())
                            .unwrap_or_else(|| "{}".to_string());
                        tool_slots.insert(
                            idx,
                            StreamingToolSlot {
                                id: format!("gemini_call_{idx}"),
                                name: name.to_string(),
                                arguments: args,
                            },
                        );
                    }
                }
            }
            if let Some(um) = val.get("usageMetadata") {
                let p = um
                    .get("promptTokenCount")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as u32;
                let c = um
                    .get("candidatesTokenCount")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as u32;
                *usage = Some(UsageRecord {
                    prompt_tokens: p,
                    completion_tokens: c,
                    total_tokens: p + c,
                });
            }
        }
    }

    if !delta_text.is_empty() {
        full_text.push_str(&delta_text);
        on_delta(&delta_text);
    }
    *event_name = None;
    Ok(())
}

pub(crate) fn extract_non_stream_json(
    body: &Value,
    dialect: WireDialect,
) -> (String, Vec<Value>, Option<UsageRecord>) {
    match dialect {
        WireDialect::ChatCompletions => {
            let text = body
                .pointer("/choices/0/message/content")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let tool_calls = body
                .pointer("/choices/0/message/tool_calls")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let usage = body.get("usage").and_then(|u| {
                let p = u.get("prompt_tokens").and_then(Value::as_u64)? as u32;
                let c = u
                    .get("completion_tokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as u32;
                Some(UsageRecord {
                    prompt_tokens: p,
                    completion_tokens: c,
                    total_tokens: p + c,
                })
            });
            (text, tool_calls, usage)
        }
        WireDialect::OpenAiResponses => {
            let mut text = body
                .get("output_text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let mut tool_calls = Vec::new();
            if let Some(outputs) = body.get("output").and_then(Value::as_array) {
                let mut text_parts = Vec::new();
                for item in outputs {
                    match item.get("type").and_then(Value::as_str) {
                        Some("message") => {
                            if let Some(contents) = item.get("content").and_then(Value::as_array) {
                                for c in contents {
                                    if matches!(
                                        c.get("type").and_then(Value::as_str),
                                        Some("output_text" | "text") | None
                                    ) {
                                        if let Some(t) = c.get("text").and_then(Value::as_str) {
                                            text_parts.push(t);
                                        }
                                    }
                                }
                            }
                        }
                        Some("function_call") => {
                            let name = item.get("name").and_then(Value::as_str).unwrap_or("");
                            if !name.is_empty() {
                                let args = item
                                    .get("arguments")
                                    .and_then(Value::as_str)
                                    .unwrap_or("{}");
                                tool_calls.push(json!({
                                    "id": item.get("call_id").or_else(|| item.get("id")).and_then(Value::as_str).unwrap_or("resp_call"),
                                    "type": "function",
                                    "function": {
                                        "name": name,
                                        "arguments": if args.is_empty() { "{}" } else { args },
                                    }
                                }));
                            }
                        }
                        _ => {}
                    }
                }
                if text.is_empty() && !text_parts.is_empty() {
                    text = text_parts.concat();
                }
            }
            let usage = body.get("usage").and_then(|u| {
                let p = u.get("input_tokens").and_then(Value::as_u64)? as u32;
                let c = u.get("output_tokens").and_then(Value::as_u64).unwrap_or(0) as u32;
                Some(UsageRecord {
                    prompt_tokens: p,
                    completion_tokens: c,
                    total_tokens: p + c,
                })
            });
            (text, tool_calls, usage)
        }
        WireDialect::AnthropicMessages => {
            let mut text_parts = Vec::new();
            let mut tool_calls = Vec::new();
            if let Some(arr) = body.get("content").and_then(Value::as_array) {
                for b in arr {
                    match b.get("type").and_then(Value::as_str) {
                        Some("tool_use") => {
                            let id = b.get("id").and_then(Value::as_str).unwrap_or("");
                            let name = b.get("name").and_then(Value::as_str).unwrap_or("");
                            let args = b
                                .get("input")
                                .map(|i| i.to_string())
                                .unwrap_or_else(|| "{}".to_string());
                            tool_calls.push(json!({
                                "id": id,
                                "type": "function",
                                "function": { "name": name, "arguments": args }
                            }));
                        }
                        _ => {
                            if let Some(t) = b.get("text").and_then(Value::as_str) {
                                text_parts.push(t);
                            }
                        }
                    }
                }
            }
            let usage = body.get("usage").and_then(|u| {
                let p = u.get("input_tokens").and_then(Value::as_u64)? as u32;
                let c = u.get("output_tokens").and_then(Value::as_u64).unwrap_or(0) as u32;
                Some(UsageRecord {
                    prompt_tokens: p,
                    completion_tokens: c,
                    total_tokens: p + c,
                })
            });
            (text_parts.join(""), tool_calls, usage)
        }
        WireDialect::GoogleGemini => {
            let mut text_parts = Vec::new();
            let mut tool_calls = Vec::new();
            if let Some(arr) = body
                .pointer("/candidates/0/content/parts")
                .and_then(Value::as_array)
            {
                for (idx, p) in arr.iter().enumerate() {
                    if let Some(t) = p.get("text").and_then(Value::as_str) {
                        text_parts.push(t);
                    }
                    if let Some(fc) = p.get("functionCall") {
                        let name = fc.get("name").and_then(Value::as_str).unwrap_or("");
                        let args = fc
                            .get("args")
                            .map(|a| a.to_string())
                            .unwrap_or_else(|| "{}".to_string());
                        tool_calls.push(json!({
                            "id": format!("gemini_call_{idx}"),
                            "type": "function",
                            "function": { "name": name, "arguments": args }
                        }));
                    }
                }
            }
            let usage = body.get("usageMetadata").and_then(|um| {
                let p = um.get("promptTokenCount").and_then(Value::as_u64)? as u32;
                let c = um
                    .get("candidatesTokenCount")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as u32;
                Some(UsageRecord {
                    prompt_tokens: p,
                    completion_tokens: c,
                    total_tokens: p + c,
                })
            });
            (text_parts.join(""), tool_calls, usage)
        }
    }
}

pub(crate) fn sanitize_provider_error_text(api_key: &str, raw: &str) -> String {
    let redacted = DeterministicSecretRedactor::redact(raw);
    let key_scrubbed = if !api_key.trim().is_empty() {
        redacted.replace(api_key.trim(), "[REDACTED_KEY]")
    } else {
        redacted
    };
    const MAX_LEN: usize = 512;
    if key_scrubbed.len() > MAX_LEN {
        let mut end = MAX_LEN;
        while end > 0 && !key_scrubbed.is_char_boundary(end) {
            end -= 1;
        }
        format!("{}...[truncated]", &key_scrubbed[..end])
    } else {
        key_scrubbed
    }
}

#[cfg(test)]
#[path = "sse_dialects_tests.rs"]
mod tests;
