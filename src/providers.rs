// [LAYER: INFRASTRUCTURE]
use std::collections::HashMap;

use crate::domain::interfaces::{IProviderAdapterRegistry, IProviderRequest};
use crate::domain::types::{ChatMessage, FabricError, ProviderKind, UsageRecord};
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

/// Configurable multi-provider adapter registry normalizing OpenAI, Anthropic, and Google protocols,
/// usage attribution, streaming token deltas, tool calls, and fault injection (rate limits, timeouts).
#[derive(Clone, Default)]
pub struct ProviderAdapterRegistry {
    faults_by_shard_or_key: SharedState<HashMap<String, SimulatedFault>>,
    simulated_tool_calls: SharedState<HashMap<String, Vec<serde_json::Value>>>,
}

impl ProviderAdapterRegistry {
    pub fn new() -> Self {
        Self::default()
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
}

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

