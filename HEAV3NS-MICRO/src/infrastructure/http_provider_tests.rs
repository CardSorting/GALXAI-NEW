// [LAYER: INFRASTRUCTURE]
use super::*;
use crate::domain::types::messages::Role;

#[test]
fn test_build_openai_payload_modern_and_reasoning_models_use_max_completion_tokens() {
    let provider = HttpProvider::new("openai", "https://api.openai.com/v1", None, 30_000);
    let req = ProviderRequest {
        model: "gpt-5.6-terra".to_string(),
        messages: vec![crate::domain::types::messages::SessionMessage::new(
            Role::User,
            "Hello",
        )],
        tools: Vec::new(),
        max_tokens: 4096,
        temperature: 0.0,
        reasoning_effort: None,
    };
    let payload = provider.build_openai_payload(&req);
    assert_eq!(payload["max_completion_tokens"], 4096);
    assert!(payload.get("max_tokens").is_none());
    assert_eq!(payload["temperature"], 0.0);

    let req_with_tools = ProviderRequest {
        model: "gpt-5.6-terra".to_string(),
        messages: vec![crate::domain::types::messages::SessionMessage::new(
            Role::User,
            "List files",
        )],
        tools: vec![serde_json::json!({
            "type": "function",
            "function": { "name": "list_files", "parameters": {} }
        })],
        max_tokens: 4096,
        temperature: 0.0,
        reasoning_effort: None,
    };
    let payload_tools = provider.build_openai_payload(&req_with_tools);
    assert_eq!(payload_tools["reasoning_effort"], "none");

    for reasoning_model in ["o1-mini", "o3-mini", "o4-mini"] {
        let req_o = ProviderRequest {
            model: reasoning_model.to_string(),
            messages: vec![crate::domain::types::messages::SessionMessage::new(
                Role::User,
                "Hello",
            )],
            tools: Vec::new(),
            max_tokens: 2048,
            temperature: 1.0,
            reasoning_effort: None,
        };
        let payload_o = provider.build_openai_payload(&req_o);
        assert_eq!(payload_o["max_completion_tokens"], 2048);
        assert!(payload_o.get("max_tokens").is_none());
        assert!(payload_o.get("temperature").is_none());
    }
}

#[test]
fn test_build_openai_payload_legacy_models_use_max_tokens() {
    let provider = HttpProvider::new("openai", "https://api.openai.com/v1", None, 30_000);
    let req = ProviderRequest {
        model: "gpt-3.5-turbo".to_string(),
        messages: vec![crate::domain::types::messages::SessionMessage::new(
            Role::User,
            "Hello",
        )],
        tools: Vec::new(),
        max_tokens: 1024,
        temperature: 0.0,
        reasoning_effort: None,
    };
    let payload = provider.build_openai_payload(&req);
    assert_eq!(payload["max_tokens"], 1024);
    assert!(payload.get("max_completion_tokens").is_none());
    assert_eq!(payload["temperature"], 0.0);
}
