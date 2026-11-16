// [LAYER: INFRASTRUCTURE]
//! Wire-dialect payload builders, SSE event parsers, and non-streaming JSON extractors
//! for GALXAI's incremental SSE adapter (`src/infrastructure/sse_stream.rs`).

use std::collections::BTreeMap;

use heav3ns_micro::domain::types::provider_registry::WireDialect;
use serde_json::{json, Value};

use crate::domain::interfaces::TextDeltaCallback;
use crate::domain::types::{ChatMessage, FabricError, ProviderKind, UsageRecord};
use crate::infrastructure::sse_stream::sanitize_provider_error_text;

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
            } else {
                format!("{base}/messages")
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
    let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
        *event_name = None;
        return Ok(());
    };

    let is_error_event = event_name.as_deref() == Some("error")
        || val.get("type").and_then(Value::as_str) == Some("error")
        || val.get("error").is_some_and(|e| !e.is_null());
    if is_error_event {
        let err_obj = val.get("error").unwrap_or(&val);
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
            } else if let Some(u) = val.pointer("/response/usage") {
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
                .and_then(Value::as_u64);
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
            let text = body
                .get("output_text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let usage = body.get("usage").and_then(|u| {
                let p = u.get("input_tokens").and_then(Value::as_u64)? as u32;
                let c = u.get("output_tokens").and_then(Value::as_u64).unwrap_or(0) as u32;
                Some(UsageRecord {
                    prompt_tokens: p,
                    completion_tokens: c,
                    total_tokens: p + c,
                })
            });
            (text, Vec::new(), usage)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn collect_deltas() -> (TextDeltaCallback, Arc<Mutex<Vec<String>>>) {
        let deltas = Arc::new(Mutex::new(Vec::new()));
        let d_clone = Arc::clone(&deltas);
        let cb: TextDeltaCallback = Arc::new(move |s: &str| {
            d_clone.lock().unwrap().push(s.to_string());
        });
        (cb, deltas)
    }

    #[test]
    fn test_resolve_streaming_url_all_dialects() {
        assert_eq!(
            resolve_streaming_url(
                "https://api.openai.com/v1",
                WireDialect::ChatCompletions,
                "gpt-4o"
            ),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            resolve_streaming_url(
                "https://api.openai.com/v1/responses",
                WireDialect::OpenAiResponses,
                "gpt-5"
            ),
            "https://api.openai.com/v1/responses"
        );
        assert_eq!(
            resolve_streaming_url(
                "https://api.anthropic.com/v1/",
                WireDialect::AnthropicMessages,
                "claude-sonnet-4-5"
            ),
            "https://api.anthropic.com/v1/messages"
        );
        assert_eq!(
            resolve_streaming_url(
                "https://generativelanguage.googleapis.com/v1beta",
                WireDialect::GoogleGemini,
                "models/gemini-2.5-flash"
            ),
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:streamGenerateContent?alt=sse"
        );
    }

    #[test]
    fn test_sse_openai_chat_text_tool_calls_and_usage() {
        let (cb, deltas) = collect_deltas();
        let mut event_name = None;
        let mut data_buf = String::new();
        let mut full_text = String::new();
        let mut tool_slots = BTreeMap::new();
        let mut usage = None;

        let lines = [
            r#"data: {"choices":[{"delta":{"content":"Hi "}}]}"#,
            "",
            r#"data: {"choices":[{"delta":{"content":"there","tool_calls":[{"index":0,"id":"call_1","function":{"name":"read_file","arguments":"{\"path\":"}}]}}]}"#,
            "",
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\"a.txt\"}"}}]}}],"usage":{"prompt_tokens":10,"completion_tokens":4}}"#,
            "",
            "data: [DONE]",
            "",
        ];
        for line in lines {
            process_sse_line(
                line,
                &mut event_name,
                &mut data_buf,
                ProviderKind::OpenAI,
                "sk-test",
                WireDialect::ChatCompletions,
                &mut full_text,
                &mut tool_slots,
                &mut usage,
                &cb,
            )
            .unwrap();
        }

        assert_eq!(full_text, "Hi there");
        assert_eq!(*deltas.lock().unwrap(), vec!["Hi ", "there"]);
        assert_eq!(tool_slots[&0].id, "call_1");
        assert_eq!(tool_slots[&0].name, "read_file");
        assert_eq!(tool_slots[&0].arguments, r#"{"path":"a.txt"}"#);
        let u = usage.unwrap();
        assert_eq!(
            (u.prompt_tokens, u.completion_tokens, u.total_tokens),
            (10, 4, 14)
        );
    }

    #[test]
    fn test_sse_anthropic_dialect() {
        let (cb, deltas) = collect_deltas();
        let mut event_name = None;
        let mut data_buf = String::new();
        let mut full_text = String::new();
        let mut tool_slots = BTreeMap::new();
        let mut usage = None;

        let anth_lines = [
            "event: message_start",
            r#"data: {"type":"message_start","message":{"usage":{"input_tokens":15}}}"#,
            "",
            "event: content_block_delta",
            r#"data: {"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Anthropic ok"}}"#,
            "",
            "event: message_delta",
            r#"data: {"type":"message_delta","usage":{"output_tokens":7}}"#,
            "",
        ];
        for line in anth_lines {
            process_sse_line(
                line,
                &mut event_name,
                &mut data_buf,
                ProviderKind::Anthropic,
                "sk-test",
                WireDialect::AnthropicMessages,
                &mut full_text,
                &mut tool_slots,
                &mut usage,
                &cb,
            )
            .unwrap();
        }
        assert_eq!(full_text, "Anthropic ok");
        assert_eq!(*deltas.lock().unwrap(), vec!["Anthropic ok"]);
        let u = usage.unwrap();
        assert_eq!(
            (u.prompt_tokens, u.completion_tokens, u.total_tokens),
            (15, 7, 22)
        );
    }

    #[test]
    fn test_sse_in_stream_error_event_propagates_and_redacts() {
        let (cb, _deltas) = collect_deltas();
        let mut event_name = None;
        let mut data_buf = String::new();
        let mut full_text = String::new();
        let mut tool_slots = BTreeMap::new();
        let mut usage = None;

        let err_lines = [
            "event: error",
            r#"data: {"type":"error","error":{"type":"rate_limit_error","message":"Quota exceeded for sk-secret-123"}}"#,
            "",
        ];
        let mut res = Ok(());
        for line in err_lines {
            res = process_sse_line(
                line,
                &mut event_name,
                &mut data_buf,
                ProviderKind::Anthropic,
                "sk-secret-123",
                WireDialect::AnthropicMessages,
                &mut full_text,
                &mut tool_slots,
                &mut usage,
                &cb,
            );
        }
        let err = res.expect_err("in-stream error event must fail");
        match err {
            FabricError::ProviderError {
                rate_limited,
                message,
                ..
            } => {
                assert!(rate_limited);
                assert!(!message.contains("sk-secret-123"));
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }
}
