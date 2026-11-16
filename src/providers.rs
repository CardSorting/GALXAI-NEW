// [LAYER: INFRASTRUCTURE]
use std::collections::HashMap;
use std::net::IpAddr;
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

#[derive(Debug, Clone)]
pub struct ProviderRequest {
    pub provider: ProviderKind,
    pub model: String,
    pub api_key: String,
    pub input: Vec<ChatMessage>,
    pub stream: bool,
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
        Self::default()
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
                let effective_dialect = http_provider.wire_dialect();
                let streamed = crate::infrastructure::sse_stream::execute_streaming_sse(
                    req.provider,
                    provider_id,
                    &endpoint,
                    effective_dialect,
                    &req.api_key,
                    &req.model,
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

        let mut prompt_parts = Vec::new();
        for m in &req.input {
            let role_lc = m.role.trim().to_ascii_lowercase();
            if role_lc == "system" || role_lc == "developer" {
                agent_cfg.system_prompt = m.content.clone();
            } else {
                prompt_parts.push(m.content.clone());
            }
        }
        let prompt = prompt_parts.join("\n\n");

        let posture = match provider_config.get("posture").map(|s| s.trim()) {
            Some("accept_edits") | Some("workspace_write") => ExecutionPosture::AcceptEdits,
            _ => ExecutionPosture::Plan,
        };

        let engine = AgentEngine::new(&workspace_dir, agent_cfg, Arc::new(http_provider));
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

        if tick.outcome == EngineTickOutcome::Failed {
            let mut redacted = DeterministicSecretRedactor::redact(&tick.response);
            if !req.api_key.is_empty() {
                redacted = redacted.replace(&req.api_key, "[REDACTED]");
            }
            return Err(FabricError::ProviderError {
                provider: req.provider,
                message: redacted,
                rate_limited: false,
                timeout: false,
            });
        }

        let full_text = tick.response;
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
        Ok(ProviderExecutionOutcome {
            chunks,
            full_text,
            tool_calls: Vec::new(),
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

fn is_forbidden_ip(ip: IpAddr, allow_loopback_http: bool) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let oct = v4.octets();
            let is_cgnat = oct[0] == 100 && (oct[1] & 0b1100_0000) == 64;
            let is_benchmark = oct[0] == 198 && (oct[1] == 18 || oct[1] == 19);
            let is_zero_net = oct[0] == 0;
            v4.is_unspecified()
                || v4.is_link_local()
                || v4.is_private()
                || v4.is_multicast()
                || v4.is_broadcast()
                || v4.is_documentation()
                || is_cgnat
                || is_benchmark
                || is_zero_net
                || (v4.is_loopback() && !allow_loopback_http)
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_forbidden_ip(IpAddr::V4(mapped), allow_loopback_http);
            }
            let segs = v6.segments();
            let is_ula = (segs[0] & 0xfe00) == 0xfc00;
            let is_link_local = (segs[0] & 0xffc0) == 0xfe80;
            let is_doc = segs[0] == 0x2001 && segs[1] == 0x0db8;
            v6.is_unspecified()
                || v6.is_multicast()
                || is_ula
                || is_link_local
                || is_doc
                || (v6.is_loopback() && !allow_loopback_http)
        }
    }
}

/// Validates a tenant-supplied custom provider endpoint against SSRF and cleartext key leakage.
pub fn validate_provider_endpoint(
    endpoint: &str,
    allow_loopback_http: bool,
) -> Result<(), FabricError> {
    let trimmed = endpoint.trim();
    let (is_http, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        (false, r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        (true, r)
    } else {
        return Err(FabricError::BadRequest(
            "provider endpoint must use https:// (or loopback http:// in local mode)".to_string(),
        ));
    };

    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(FabricError::BadRequest(
            "invalid provider endpoint authority".to_string(),
        ));
    }

    let host_raw = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
    } else {
        authority.split(':').next().unwrap_or("")
    };
    let host_lower = host_raw.trim_end_matches('.').to_ascii_lowercase();
    if host_lower.is_empty() {
        return Err(FabricError::BadRequest(
            "provider endpoint missing host".to_string(),
        ));
    }

    let is_loopback_name = matches!(host_lower.as_str(), "localhost" | "127.0.0.1" | "::1");
    if is_http && !(allow_loopback_http && is_loopback_name) {
        return Err(FabricError::BadRequest(
            "cleartext http:// provider endpoints are forbidden; use https://".to_string(),
        ));
    }

    if host_lower == "metadata.google.internal"
        || host_lower == "metadata"
        || host_lower.ends_with(".internal")
        || host_lower.ends_with(".local")
        || host_lower.ends_with(".localhost")
    {
        return Err(FabricError::BadRequest(
            "provider endpoint host is blocked by SSRF policy".to_string(),
        ));
    }

    // Reject single-integer or hex/octal IPv4 obfuscation (e.g. 2130706433 or 0x7f000001)
    if host_lower.starts_with("0x") || host_lower.chars().all(|c| c.is_ascii_digit()) {
        return Err(FabricError::BadRequest(
            "obfuscated numeric provider endpoint host is blocked by SSRF policy".to_string(),
        ));
    }

    if let Ok(ip) = host_lower.parse::<IpAddr>() {
        if is_forbidden_ip(ip, allow_loopback_http) {
            return Err(FabricError::BadRequest(
                "provider endpoint IP address is blocked by SSRF policy".to_string(),
            ));
        }
    }

    Ok(())
}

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
