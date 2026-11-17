// [LAYER: INFRASTRUCTURE]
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
