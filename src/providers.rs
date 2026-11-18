// [LAYER: INFRASTRUCTURE]
use std::collections::HashMap;
use std::sync::Arc;

use heav3ns_micro::domain::types::progress::{EngineProgressEvent, EngineProgressPhase};
use heav3ns_micro::domain::types::provider_registry::{
    canonicalize_provider_id, lookup_provider_descriptor, WireDialect,
};
use heav3ns_micro::domain::types::runtime::{EngineTickOutcome, ExecutionPosture};
use heav3ns_micro::engine::AgentEngine;
use heav3ns_micro::parser::DeterministicSecretRedactor;
use heav3ns_micro::provider::{
    HttpProvider, ILlmProvider, ProviderRequest as MicroProviderRequest,
};
use heav3ns_micro::{
    AgentConfig, EngineTickInput, Role as MicroRole, SessionMessage as MicroSessionMessage,
};

use crate::domain::interfaces::{IProviderAdapterRegistry, IProviderRequest, TextDeltaCallback};
use crate::domain::types::{ChatMessage, FabricError, ProviderKind, UsageRecord};
use crate::infrastructure::CloudflareAiGateway;
use crate::plumbing::sync::SharedState;

#[derive(Clone)]
pub struct ProviderRequest {
    pub provider: ProviderKind,
    pub model: String,
    pub api_key: String,
    pub input: Vec<ChatMessage>,
    pub stream: bool,
}

impl std::fmt::Debug for ProviderRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderRequest")
            .field("provider", &self.provider)
            .field("model", &self.model)
            .field("api_key", &"[REDACTED]")
            .field("input_len", &self.input.len())
            .field("stream", &self.stream)
            .finish()
    }
}

#[derive(Debug, Clone)]
pub enum ProviderStreamChunk {
    DeltaText(String),
    ToolCall(serde_json::Value),
}

#[derive(Debug, Clone)]
pub struct ProviderExecutionOutcome {
    pub chunks: Vec<ProviderStreamChunk>,
    pub full_text: String,
    pub tool_calls: Vec<serde_json::Value>,
    pub usage: UsageRecord,
}

pub trait ProviderAdapter: Send + Sync {
    fn provider_kind(&self) -> ProviderKind;
    fn execute(&self, req: &ProviderRequest) -> Result<ProviderExecutionOutcome, FabricError>;
}

#[derive(Debug, Clone)]
pub enum SimulatedFault {
    RateLimit { message: String },
    Timeout { message: String },
    UpstreamFailure { message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderRuntimeMode {
    /// Deterministic in-memory mock execution (default for offline studies and acceptance tests).
    Mock,
    /// Real HTTP/SSE execution powered by `heav3ns-micro::provider::HttpProvider`.
    Heav3nsMicro { allow_loopback_http: bool },
}

impl Default for ProviderRuntimeMode {
    fn default() -> Self {
        Self::Mock
    }
}

/// Configurable multi-provider adapter registry normalizing OpenAI, Anthropic, and Google protocols,
/// usage attribution, streaming token deltas, tool calls, and fault injection (rate limits, timeouts).
/// Supports both deterministic `Mock` mode and live `Heav3nsMicro` HTTP/SSE runtime mode.
#[derive(Clone, Default)]
pub struct ProviderAdapterRegistry {
    faults_by_shard_or_key: SharedState<HashMap<String, SimulatedFault>>,
    simulated_tool_calls: SharedState<HashMap<String, Vec<serde_json::Value>>>,
    mode: ProviderRuntimeMode,
}

impl ProviderAdapterRegistry {
    pub fn new() -> Self {
        Self::sweep_stale_agent_temp_dirs();
        Self::default()
    }

    fn sweep_stale_agent_temp_dirs() {
        let cutoff = std::time::Duration::from_secs(3_600);
        let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
            return;
        };
        let now = std::time::SystemTime::now();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir()
                && path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("galxai_agent_"))
            {
                let stale = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|m| now.duration_since(m).ok())
                    .is_some_and(|age| age > cutoff);
                if stale {
                    let _ = std::fs::remove_dir_all(&path);
                }
            }
        }
    }

    pub fn with_heav3ns_runtime(allow_loopback_http: bool) -> Self {
        Self {
            faults_by_shard_or_key: SharedState::default(),
            simulated_tool_calls: SharedState::default(),
            mode: ProviderRuntimeMode::Heav3nsMicro {
                allow_loopback_http,
            },
        }
    }

    pub fn runtime_mode(&self) -> ProviderRuntimeMode {
        self.mode
    }

    /// Inject simulated tool calls for a specific API key to test tool-call side effects and single-flight bypass.
    pub fn set_tool_calls_for_api_key(&self, api_key: &str, tool_calls: Vec<serde_json::Value>) {
        let mut guard = self.simulated_tool_calls.write();
        guard.insert(api_key.to_string(), tool_calls);
    }

    pub fn clear_tool_calls_for_api_key(&self, api_key: &str) {
        let mut guard = self.simulated_tool_calls.write();
        guard.remove(api_key);
    }

    /// Inject a simulated fault for a specific API key to test rate-limit cooldowns, timeouts, etc.
    pub fn set_fault_for_api_key(&self, api_key: &str, fault: SimulatedFault) {
        let mut guard = self.faults_by_shard_or_key.write();
        guard.insert(api_key.to_string(), fault);
    }

    pub fn clear_fault_for_api_key(&self, api_key: &str) {
        let mut guard = self.faults_by_shard_or_key.write();
        guard.remove(api_key);
    }

    pub fn execute(&self, req: &ProviderRequest) -> Result<ProviderExecutionOutcome, FabricError> {
        if req.api_key.trim().is_empty() {
            return Err(FabricError::ProviderError {
                provider: req.provider,
                message: "missing provider API key".to_string(),
                rate_limited: false,
                timeout: false,
            });
        }

        if let Some(fault) = self
            .faults_by_shard_or_key
            .read()
            .get(&req.api_key)
            .cloned()
        {
            return match fault {
                SimulatedFault::RateLimit { message } => Err(FabricError::ProviderError {
                    provider: req.provider,
                    message,
                    rate_limited: true,
                    timeout: false,
                }),
                SimulatedFault::Timeout { message } => Err(FabricError::ProviderError {
                    provider: req.provider,
                    message,
                    rate_limited: false,
                    timeout: true,
                }),
                SimulatedFault::UpstreamFailure { message } => Err(FabricError::ProviderError {
                    provider: req.provider,
                    message,
                    rate_limited: false,
                    timeout: false,
                }),
            };
        }

        let prompt_combined: String = req
            .input
            .iter()
            .map(|m| format!("{}: {}", m.role, m.content))
            .collect::<Vec<_>>()
            .join("\n");

        let prompt_tokens = (prompt_combined.split_whitespace().count() as u32).max(1) * 2;

        let prefix = match req.provider {
            ProviderKind::OpenAI => format!("[OpenAI:{}]", req.model),
            ProviderKind::Anthropic => format!("[Anthropic:{}]", req.model),
            ProviderKind::Google => format!("[Google:{}]", req.model),
        };

        let last_user_msg = req
            .input
            .iter()
            .rev()
            .find(|m| m.role == "user")
            .map(|m| m.content.as_str())
            .unwrap_or("empty");

        let chunk1 = format!("{prefix} Normalized response to: ");
        let chunk2 = last_user_msg.to_string();
        let full_text = format!("{chunk1}{chunk2}");
        let completion_tokens = (full_text.split_whitespace().count() as u32).max(1) * 3;

        let simulated_tc = self
            .simulated_tool_calls
            .read()
            .get(&req.api_key)
            .cloned()
            .unwrap_or_default();

        let mut chunks = vec![
            ProviderStreamChunk::DeltaText(chunk1),
            ProviderStreamChunk::DeltaText(chunk2),
        ];
        for tc in &simulated_tc {
            chunks.push(ProviderStreamChunk::ToolCall(tc.clone()));
        }

        Ok(ProviderExecutionOutcome {
            chunks,
            full_text,
            tool_calls: simulated_tc,
            usage: UsageRecord {
                prompt_tokens,
                completion_tokens,
                total_tokens: prompt_tokens + completion_tokens,
            },
        })
    }

    /// Async execution path supporting both `Mock` mode (with optional streaming callback)
    /// and live `Heav3nsMicro` 4-dialect HTTP/SSE execution.
    pub async fn execute_async(
        &self,
        req: &ProviderRequest,
        provider_config: &HashMap<String, String>,
        on_delta: Option<TextDeltaCallback>,
    ) -> Result<ProviderExecutionOutcome, FabricError> {
        if let Some(fault_or_err) = self.check_preflight_and_faults(req) {
            return Err(fault_or_err);
        }

        match self.mode {
            ProviderRuntimeMode::Mock => {
                let out = self.execute(req)?;
                if let Some(cb) = on_delta {
                    for chunk in &out.chunks {
                        if let ProviderStreamChunk::DeltaText(t) = chunk {
                            if !t.is_empty() {
                                cb(t);
                            }
                        }
                    }
                }
                Ok(out)
            }
            ProviderRuntimeMode::Heav3nsMicro {
                allow_loopback_http,
            } => {
                self.execute_via_heav3ns_micro(req, provider_config, allow_loopback_http, on_delta)
                    .await
            }
        }
    }

    fn check_preflight_and_faults(&self, req: &ProviderRequest) -> Option<FabricError> {
        if req.api_key.trim().is_empty() {
            return Some(FabricError::ProviderError {
                provider: req.provider,
                message: "missing provider API key".to_string(),
                rate_limited: false,
                timeout: false,
            });
        }
        if let Some(fault) = self
            .faults_by_shard_or_key
            .read()
            .get(&req.api_key)
            .cloned()
        {
            return Some(match fault {
                SimulatedFault::RateLimit { message } => FabricError::ProviderError {
                    provider: req.provider,
                    message,
                    rate_limited: true,
                    timeout: false,
                },
                SimulatedFault::Timeout { message } => FabricError::ProviderError {
                    provider: req.provider,
                    message,
                    rate_limited: false,
                    timeout: true,
                },
                SimulatedFault::UpstreamFailure { message } => FabricError::ProviderError {
                    provider: req.provider,
                    message,
                    rate_limited: false,
                    timeout: false,
                },
            });
        }
        None
    }

    async fn execute_via_heav3ns_micro(
        &self,
        req: &ProviderRequest,
        provider_config: &HashMap<String, String>,
        allow_loopback_http: bool,
        on_delta: Option<TextDeltaCallback>,
    ) -> Result<ProviderExecutionOutcome, FabricError> {
        let default_provider_id = match req.provider {
            ProviderKind::OpenAI => "openai",
            ProviderKind::Anthropic => "anthropic",
            ProviderKind::Google => "gemini",
        };
        let provider_id = provider_config
            .get("provider_id")
            .map(String::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(default_provider_id);

        let default_endpoint = lookup_provider_descriptor(provider_id)
            .map(|d| d.default_endpoint)
            .unwrap_or(match req.provider {
                ProviderKind::OpenAI => "https://api.openai.com/v1",
                ProviderKind::Anthropic => "https://api.anthropic.com/v1",
                ProviderKind::Google => "https://generativelanguage.googleapis.com/v1beta",
            });

        let endpoint = if let Some(custom) = provider_config
            .get("endpoint")
            .or_else(|| provider_config.get("base_url"))
            .map(String::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            validate_provider_endpoint(custom, allow_loopback_http)?;
            custom.to_string()
        } else if let Some(gw_spec) = provider_config
            .get("cf_ai_gateway")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                std::env::var("GALXAI_CF_AI_GATEWAY")
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
        {
            CloudflareAiGateway::parse(&gw_spec)?
                .endpoint_for_provider_id(req.provider, provider_id)
        } else {
            default_endpoint.to_string()
        };
        validate_provider_endpoint(&endpoint, allow_loopback_http)?;

        let timeout_ms = provider_config
            .get("timeout_ms")
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(60_000)
            .clamp(1_000, 300_000);

        let max_tokens = provider_config
            .get("max_tokens")
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(4096)
            .clamp(1, 131_072);

        let temperature = provider_config
            .get("temperature")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|t| t.is_finite() && (0.0..=2.0).contains(t))
            .unwrap_or(0.7);

        let reasoning_effort = provider_config
            .get("reasoning_effort")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let mut http_provider = HttpProvider::new(
            provider_id,
            &endpoint,
            Some(req.api_key.clone()),
            timeout_ms,
        );

        if let Some(dialect_str) = provider_config.get("wire_dialect").map(|s| s.trim()) {
            if let Some(dialect) = parse_wire_dialect(dialect_str) {
                http_provider = http_provider
                    .with_wire_dialect(dialect)
                    .with_explicit_wire_override(true);
            }
        }

        if provider_config.get("runtime").map(|s| s.trim()) == Some("agent") {
            return self
                .execute_via_heav3ns_agent(
                    req,
                    provider_id,
                    &endpoint,
                    timeout_ms,
                    max_tokens,
                    temperature,
                    provider_config,
                    http_provider,
                    on_delta,
                )
                .await;
        }

        if let Some(ref cb) = on_delta {
            if req.stream && canonicalize_provider_id(provider_id) != "openai-codex" {
                let (effective_dialect, wire_model) =
                    http_provider.resolve_wire_for_model(&req.model);
                let streamed = crate::infrastructure::sse_stream::execute_streaming_sse(
                    req.provider,
                    provider_id,
                    &endpoint,
                    effective_dialect,
                    &req.api_key,
                    &wire_model,
                    &req.input,
                    max_tokens,
                    temperature,
                    reasoning_effort.as_deref(),
                    timeout_ms,
                    cb,
                )
                .await?;
                let mut chunks = Vec::new();
                if !streamed.full_text.is_empty() {
                    chunks.push(ProviderStreamChunk::DeltaText(streamed.full_text.clone()));
                }
                for tc in &streamed.tool_calls {
                    chunks.push(ProviderStreamChunk::ToolCall(tc.clone()));
                }
                return Ok(ProviderExecutionOutcome {
                    chunks,
                    full_text: streamed.full_text,
                    tool_calls: streamed.tool_calls,
                    usage: streamed.usage,
                });
            }
        }

        let messages = req
            .input
            .iter()
            .map(|m| {
                let role = match m.role.trim().to_ascii_lowercase().as_str() {
                    "system" | "developer" => MicroRole::System,
                    "assistant" | "model" => MicroRole::Assistant,
                    "tool" => MicroRole::Tool,
                    _ => MicroRole::User,
                };
                MicroSessionMessage::new(role, m.content.clone())
            })
            .collect();

        let micro_req = MicroProviderRequest {
            model: req.model.clone(),
            messages,
            tools: Vec::new(),
            max_tokens,
            temperature,
            reasoning_effort,
        };

        let resp = tokio::time::timeout(
            std::time::Duration::from_millis(timeout_ms.saturating_add(5_000)),
            http_provider.complete(micro_req, None),
        )
        .await
        .map_err(|_| FabricError::ProviderError {
            provider: req.provider,
            message: format!("provider streaming request timed out after {timeout_ms}ms"),
            rate_limited: false,
            timeout: true,
        })?
        .map_err(|err| map_micro_provider_error(req.provider, &req.api_key, err))?;

        let full_text = resp.content.unwrap_or_default();
        if let Some(cb) = on_delta {
            if !full_text.is_empty() {
                cb(&full_text);
            }
        }
        let tool_calls: Vec<serde_json::Value> = resp
            .tool_calls
            .into_iter()
            .filter_map(|tc| serde_json::to_value(tc).ok())
            .collect();

        let mut chunks = Vec::new();
        if !full_text.is_empty() {
            chunks.push(ProviderStreamChunk::DeltaText(full_text.clone()));
        }
        for tc in &tool_calls {
            chunks.push(ProviderStreamChunk::ToolCall(tc.clone()));
        }

        let usage = match resp.usage {
            Some(u) => UsageRecord {
                prompt_tokens: u.prompt_tokens as u32,
                completion_tokens: u.completion_tokens as u32,
                total_tokens: (u.prompt_tokens + u.completion_tokens) as u32,
            },
            None => {
                let prompt_tokens = req
                    .input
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
        };

        Ok(ProviderExecutionOutcome {
            chunks,
            full_text,
            tool_calls,
            usage,
        })
    }

    /// Tier 2 multi-turn `AgentEngine` execution inside an isolated temporary workspace.
    #[allow(clippy::too_many_arguments)]
    async fn execute_via_heav3ns_agent(
        &self,
        req: &ProviderRequest,
        provider_id: &str,
        endpoint: &str,
        timeout_ms: u64,
        max_tokens: usize,
        temperature: f32,
        provider_config: &HashMap<String, String>,
        http_provider: HttpProvider,
        on_delta: Option<TextDeltaCallback>,
    ) -> Result<ProviderExecutionOutcome, FabricError> {
        struct TempWorkspaceGuard(std::path::PathBuf);
        impl Drop for TempWorkspaceGuard {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        let workspace_dir =
            std::env::temp_dir().join(format!("galxai_agent_{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&workspace_dir).map_err(|e| FabricError::ProviderError {
            provider: req.provider,
            message: format!("failed to create isolated agent workspace: {e}"),
            rate_limited: false,
            timeout: false,
        })?;
        let _workspace_guard = TempWorkspaceGuard(workspace_dir.clone());

        let mut agent_cfg = AgentConfig {
            provider: provider_id.to_string(),
            model_name: req.model.clone(),
            fallback_model: None,
            api_endpoint: endpoint.to_string(),
            api_key: Some(req.api_key.clone()),
            max_output_tokens: max_tokens,
            temperature,
            provider_timeout_ms: timeout_ms,
            ..AgentConfig::default()
        };

        let mut system_parts = Vec::new();
        let mut dialog_parts: Vec<(&str, &str)> = Vec::new();
        for m in &req.input {
            let role_lc = m.role.trim().to_ascii_lowercase();
            if role_lc == "system" || role_lc == "developer" {
                if !m.content.trim().is_empty() {
                    system_parts.push(m.content.as_str());
                }
            } else {
                let label = match role_lc.as_str() {
                    "assistant" | "model" => "Assistant",
                    "tool" => "Tool",
                    _ => "User",
                };
                dialog_parts.push((label, m.content.as_str()));
            }
        }
        if !system_parts.is_empty() {
            agent_cfg.system_prompt = system_parts.join("\n\n");
        }
        let prompt = if dialog_parts.len() <= 1 {
            dialog_parts
                .into_iter()
                .map(|(_, c)| c)
                .collect::<Vec<_>>()
                .join("\n\n")
        } else {
            dialog_parts
                .into_iter()
                .map(|(role, content)| format!("{role}: {content}"))
                .collect::<Vec<_>>()
                .join("\n\n")
        };

        let posture = match provider_config.get("posture").map(|s| s.trim()) {
            Some("accept_edits") | Some("workspace_write") => ExecutionPosture::AcceptEdits,
            _ => ExecutionPosture::Plan,
        };

        let engine = AgentEngine::new(&workspace_dir, agent_cfg, Arc::new(http_provider))
            .without_swarm_delegation()
            .without_shell_execution();
        engine.set_posture(posture);
        let streamed_response = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut tick_input = EngineTickInput::new(prompt).with_posture(posture);
        if let Some(ref cb) = on_delta {
            let cb_clone = Arc::clone(cb);
            let streamed_flag = Arc::clone(&streamed_response);
            tick_input.on_progress = Some(Arc::new(move |ev: EngineProgressEvent| {
                if ev.phase == EngineProgressPhase::Responding {
                    if let Some(ref detail) = ev.detail {
                        if !detail.is_empty() {
                            streamed_flag.store(true, std::sync::atomic::Ordering::SeqCst);
                            cb_clone(detail);
                        }
                    }
                }
            }));
        }
        let tick = tokio::time::timeout(
            std::time::Duration::from_millis(timeout_ms.saturating_add(10_000)),
            engine.tick(tick_input),
        )
        .await
        .map_err(|_| FabricError::ProviderError {
            provider: req.provider,
            message: format!("agent engine execution timed out after {timeout_ms}ms"),
            rate_limited: false,
            timeout: true,
        })?;

        if tick.outcome != EngineTickOutcome::Completed {
            let mut redacted = DeterministicSecretRedactor::redact(&tick.response);
            if !req.api_key.is_empty() {
                redacted = redacted.replace(&req.api_key, "[REDACTED]");
            }
            let lc = redacted.to_ascii_lowercase();
            let rate_limited = lc.contains("429") || lc.contains("rate limit");
            let is_timeout = lc.contains("timed out") || lc.contains("timeout");
            let outcome_msg = if redacted.trim().is_empty() {
                format!("agent execution did not complete: {:?}", tick.outcome)
            } else {
                redacted
            };
            return Err(FabricError::ProviderError {
                provider: req.provider,
                message: outcome_msg,
                rate_limited,
                timeout: is_timeout,
            });
        }

        let full_text = tick.response;
        let tool_calls: Vec<serde_json::Value> = tick
            .tool_results
            .iter()
            .map(|tr| {
                serde_json::json!({
                    "id": tr.call_id.clone().unwrap_or_else(|| tr.name.clone()),
                    "type": "function",
                    "function": {
                        "name": tr.name,
                        "arguments": tr.args
                            .as_ref()
                            .map(ToString::to_string)
                            .unwrap_or_else(|| "{}".to_string()),
                    },
                    "success": tr.success,
                    "denied": tr.denied.unwrap_or(false),
                })
            })
            .collect();
        if let Some(cb) = on_delta {
            if !full_text.is_empty() && !streamed_response.load(std::sync::atomic::Ordering::SeqCst)
            {
                cb(&full_text);
            }
        }
        let (prompt_tokens, completion_tokens) = tick
            .receipt
            .map(|r| {
                (
                    r.usage.prompt_tokens as u32,
                    r.usage.completion_tokens as u32,
                )
            })
            .filter(|(i, o)| *i > 0 || *o > 0)
            .unwrap_or_else(|| {
                let in_est = req
                    .input
                    .iter()
                    .map(|m| (m.content.split_whitespace().count() as u32).max(1))
                    .sum::<u32>()
                    .max(1);
                let out_est = (full_text.split_whitespace().count() as u32).max(1);
                (in_est, out_est)
            });

        let mut chunks = Vec::new();
        if !full_text.is_empty() {
            chunks.push(ProviderStreamChunk::DeltaText(full_text.clone()));
        }
        for tc in &tool_calls {
            chunks.push(ProviderStreamChunk::ToolCall(tc.clone()));
        }
        Ok(ProviderExecutionOutcome {
            chunks,
            full_text,
            tool_calls,
            usage: UsageRecord {
                prompt_tokens,
                completion_tokens,
                total_tokens: prompt_tokens + completion_tokens,
            },
        })
    }
}

fn parse_wire_dialect(raw: &str) -> Option<WireDialect> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "openai" | "openai-chat" | "chat" | "chat_completions" => {
            Some(WireDialect::ChatCompletions)
        }
        "openai-responses" | "responses" => Some(WireDialect::OpenAiResponses),
        "anthropic" | "anthropic-messages" | "messages" => Some(WireDialect::AnthropicMessages),
        "gemini" | "google" | "google-gemini" => Some(WireDialect::GoogleGemini),
        _ => None,
    }
}

pub use crate::infrastructure::endpoint_safety::validate_provider_endpoint;
use crate::infrastructure::sse_stream::map_micro_provider_error;

impl IProviderRequest for ProviderRequest {
    fn model_name(&self) -> &str {
        &self.model
    }

    fn is_streaming(&self) -> bool {
        self.stream
    }
}

impl IProviderAdapterRegistry for ProviderAdapterRegistry {
    fn clear_faults(&self) {
        let mut guard = self.faults_by_shard_or_key.write();
        guard.clear();
        let mut tc = self.simulated_tool_calls.write();
        tc.clear();
    }
}
