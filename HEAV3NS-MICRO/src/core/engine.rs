// [LAYER: CORE]
use crate::core::request_queue::{PromptComposer, RuntimeRequestQueue};
use crate::core::session_store::{SessionCompactor, SessionStore};
use crate::core::tool_registry::ToolRegistry;
use crate::domain::compaction::CompactionPolicy;
use crate::domain::interfaces::{
    ICodexAccountStore, ILlmProvider, IWorkspaceSnapshotCas, ProgressCallback,
};
use crate::domain::memory::{GameStateSnapshot, MemoryStore};
use crate::domain::prefix_and_manifest::{PrefixFingerprint, PrefixStabilityTracker};
use crate::domain::pricing_and_taxonomy::{ProviderTokenUsage, CREDENTIAL_REJECTED_UNSENT_CODE};
use crate::domain::turn_receipt::TurnReceipt;
use crate::domain::types::messages::{Role, SessionMessage};
use crate::domain::types::progress::{
    EngineProgressEvent, EngineProgressMetadata, EngineProgressPhase, EngineProgressStatus,
    ToolExecutionRecord,
};
use crate::domain::types::runtime::{
    AgentConfig, EngineTickInput, EngineTickOutcome, ExecutionAuthorityLevel, ExecutionPosture,
};
use crate::domain::types::tick_result::{EngineTickResult, ProviderError, ProviderRequest};
use crate::domain::types::tool_schedule::ScheduledToolCall;
use crate::infrastructure::codex_oauth::CodexAccountStore;
use crate::infrastructure::http_provider::HttpProvider;
use crate::infrastructure::vfs_store::SessionVfs;
use crate::infrastructure::workspace_cas::WorkspaceSnapshotCas;
use crate::plumbing::hash_and_math::now_ms;
use crate::plumbing::secret_redactor::DeterministicSecretRedactor;
use crate::plumbing::text_tokens::{canonical_tool_name, estimate_text_tokens};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Computes the content-addressed deterministic revision of a workspace tree.
pub fn compute_workspace_revision(root: &Path) -> String {
    crate::infrastructure::vfs_store::workspace_revision(root)
}

/// Core Agent Engine orchestrating turns, KV-pinned prefix stability, posture gates, CAS receipts, and swarms.
pub struct AgentEngine {
    workspace_root: PathBuf,
    config: Mutex<AgentConfig>,
    session: Mutex<SessionStore>,
    vfs: Mutex<SessionVfs>,
    memory: Arc<Mutex<MemoryStore>>,
    compactor: SessionCompactor,
    tools: Arc<ToolRegistry>,
    provider: Mutex<Arc<dyn ILlmProvider>>,
    queue: Arc<RuntimeRequestQueue>,
    snapshots: Mutex<Vec<GameStateSnapshot>>,
    snapshot_cas_map: Mutex<BTreeMap<usize, String>>,
    pub(crate) cas: Mutex<WorkspaceSnapshotCas>,
    pub(crate) prefix_tracker: Mutex<PrefixStabilityTracker>,
    pub(crate) pinned_system_prompt: Mutex<Option<String>>,
    pub(crate) last_prefix_status: Mutex<String>,
    pub(crate) active_posture: Mutex<Option<ExecutionPosture>>,
    pub(crate) turn_receipts: Mutex<Vec<TurnReceipt>>,
    frame_counter: AtomicU64,
    event_seq: AtomicU64,
    forbid_swarm_delegation: bool,
}

impl AgentEngine {
    pub extern "Rust" fn new(
        workspace_root: impl Into<PathBuf>,
        config: AgentConfig,
        provider: Arc<dyn ILlmProvider>,
    ) -> Self {
        let root = workspace_root.into();
        let memory = Arc::new(Mutex::new(MemoryStore::new()));
        let tools = Arc::new(ToolRegistry::new(Arc::clone(&memory)));
        Self::with_shared_substrate(root, config, provider, memory, tools)
    }

    pub fn with_shared_substrate(
        workspace_root: PathBuf,
        config: AgentConfig,
        provider: Arc<dyn ILlmProvider>,
        memory: Arc<Mutex<MemoryStore>>,
        tools: Arc<ToolRegistry>,
    ) -> Self {
        let mut session = SessionStore::new("default", &workspace_root, None);
        session.add_message(SessionMessage::new(
            Role::System,
            config.system_prompt.clone(),
        ));
        let cas = WorkspaceSnapshotCas::open(&workspace_root);
        let initial_receipts = cas.load_recent_receipts(32);
        Self {
            workspace_root,
            config: Mutex::new(config),
            session: Mutex::new(session),
            vfs: Mutex::new(SessionVfs::new()),
            memory,
            compactor: SessionCompactor::default(),
            tools,
            provider: Mutex::new(provider),
            queue: Arc::new(RuntimeRequestQueue::default()),
            snapshots: Mutex::new(Vec::new()),
            snapshot_cas_map: Mutex::new(BTreeMap::new()),
            cas: Mutex::new(cas),
            prefix_tracker: Mutex::new(PrefixStabilityTracker::default()),
            pinned_system_prompt: Mutex::new(None),
            last_prefix_status: Mutex::new("uninitialized".to_string()),
            active_posture: Mutex::new(None),
            turn_receipts: Mutex::new(initial_receipts),
            frame_counter: AtomicU64::new(0),
            event_seq: AtomicU64::new(0),
            forbid_swarm_delegation: false,
        }
    }

    pub fn without_swarm_delegation(mut self) -> Self {
        self.forbid_swarm_delegation = true;
        self.tools
            .forbid_swarm
            .store(true, std::sync::atomic::Ordering::Relaxed);
        self
    }

    pub fn without_shell_execution(self) -> Self {
        self.tools
            .forbid_shell
            .store(true, std::sync::atomic::Ordering::Relaxed);
        self
    }

    pub fn forbids_swarm_delegation(&self) -> bool {
        self.forbid_swarm_delegation
    }

    pub fn with_defaults(workspace_root: impl Into<PathBuf>) -> Self {
        let config = AgentConfig::default();
        let provider = Arc::new(HttpProvider::new(
            config.provider.clone(),
            config.api_endpoint.clone(),
            config.api_key.clone(),
            config.provider_timeout_ms,
        ));
        Self::new(workspace_root, config, provider)
    }

    pub fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }

    /// Returns the active ChatGPT / OpenAI Codex OAuth account store via its domain interface.
    pub fn default_account_store() -> Arc<dyn ICodexAccountStore> {
        Arc::new(CodexAccountStore::default_store())
    }
    pub fn tools(&self) -> &Arc<ToolRegistry> {
        &self.tools
    }
    pub fn session(&self) -> &Mutex<SessionStore> {
        &self.session
    }
    pub fn vfs(&self) -> &Mutex<SessionVfs> {
        &self.vfs
    }
    pub fn memory(&self) -> &Arc<Mutex<MemoryStore>> {
        &self.memory
    }
    pub fn queue(&self) -> &Arc<RuntimeRequestQueue> {
        &self.queue
    }
    pub fn compactor(&self) -> &SessionCompactor {
        &self.compactor
    }

    pub(crate) fn provider_arc(&self) -> Arc<dyn ILlmProvider> {
        Arc::clone(&self.provider.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn swap_provider_and_config(
        &self,
        new_cfg: AgentConfig,
        new_provider: Arc<dyn ILlmProvider>,
    ) {
        *self.config.lock().unwrap_or_else(|e| e.into_inner()) = new_cfg;
        *self.provider.lock().unwrap_or_else(|e| e.into_inner()) = new_provider;
        *self
            .pinned_system_prompt
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        self.prefix_tracker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .declare_repin("provider_or_model_switch");
    }

    pub fn config_snapshot(&self) -> AgentConfig {
        self.config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn set_posture(&self, posture: ExecutionPosture) {
        *self
            .active_posture
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(posture);
    }

    pub fn current_posture(&self) -> ExecutionPosture {
        self.active_posture
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .unwrap_or(ExecutionPosture::AcceptEdits)
    }

    pub fn step_posture(&self) -> ExecutionPosture {
        let next = self.current_posture().step_next();
        self.set_posture(next);
        next
    }

    pub(crate) fn set_active_model_name(&self, name: &str) {
        self.config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .model_name = name.to_string();
        *self
            .pinned_system_prompt
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        self.prefix_tracker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .declare_repin("model_switch");
    }

    pub fn set_reasoning_effort(&self, effort: Option<String>) {
        self.config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .reasoning_effort = effort.filter(|s| !s.trim().is_empty());
    }

    pub fn set_fallback_providers(&self, fallbacks: Vec<String>) {
        self.config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .fallback_providers = fallbacks;
    }

    pub fn snapshots_list(&self) -> Vec<GameStateSnapshot> {
        self.snapshots
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub(crate) fn snapshot_count(&self) -> usize {
        self.snapshots
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    pub(crate) fn snapshot_cas_map_clone(&self) -> BTreeMap<usize, String> {
        self.snapshot_cas_map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn create_snapshot(&self) -> GameStateSnapshot {
        let session = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let vfs = self.vfs.lock().unwrap_or_else(|e| e.into_inner());
        let memory = self.memory.lock().unwrap_or_else(|e| e.into_inner());
        let snap = session.create_snapshot(&vfs, &memory);
        let mut snaps = self.snapshots.lock().unwrap_or_else(|e| e.into_inner());
        let idx = snaps.len();
        snaps.push(snap.clone());
        if let Ok(cas_id) = self
            .cas
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .capture_snapshot(&snap.snapshot_id, snap.frame_index)
        {
            self.snapshot_cas_map
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(idx, cas_id);
        }
        snap
    }

    pub fn rewind_to_snapshot(&self, index: usize) -> Result<GameStateSnapshot, String> {
        let snap = {
            let snaps = self.snapshots.lock().unwrap_or_else(|e| e.into_inner());
            snaps
                .get(index)
                .cloned()
                .ok_or_else(|| format!("Snapshot #{index} not found (total: {})", snaps.len()))?
        };
        if let Some(cas_id) = self
            .snapshot_cas_map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&index)
            .cloned()
        {
            self.cas
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .restore_full_snapshot(&cas_id)?;
        }
        self.tools
            .cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.tools
            .read_tracker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .reset_stamps();
        self.tools
            .journal
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        let future_cas: std::collections::HashSet<String> = self
            .snapshot_cas_map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|(&k, _)| k > index)
            .map(|(_, v)| v.clone())
            .collect();
        self.snapshots
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .truncate(index + 1);
        self.snapshot_cas_map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|&k, _| k <= index);
        self.turn_receipts
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|r| {
                r.snapshot_after
                    .as_ref()
                    .is_none_or(|a| !future_cas.contains(a))
            });
        let mut session = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let mut vfs = self.vfs.lock().unwrap_or_else(|e| e.into_inner());
        let mut memory = self.memory.lock().unwrap_or_else(|e| e.into_inner());
        session.rewind_to_snapshot(&snap, &mut vfs, &mut memory);
        *self
            .pinned_system_prompt
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        self.prefix_tracker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .declare_repin("snapshot_rewind");
        Ok(snap)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn emit_progress_internal(
        &self,
        cb: &Option<ProgressCallback>,
        activity_id: &str,
        phase: EngineProgressPhase,
        status: EngineProgressStatus,
        message: impl Into<String>,
        detail: Option<String>,
        started_ms: u64,
        metadata: Option<EngineProgressMetadata>,
    ) {
        if let Some(callback) = cb {
            let seq = self.event_seq.fetch_add(1, Ordering::Relaxed) + 1;
            let now = now_ms();
            callback(EngineProgressEvent {
                activity_id: activity_id.to_string(),
                phase,
                status,
                message: message.into(),
                detail,
                timestamp: now,
                elapsed_ms: Some(now.saturating_sub(started_ms)),
                sequence: seq,
                metadata,
            });
        }
    }
}

#[path = "engine_tick.rs"]
mod engine_tick;

pub(super) struct TickFinalizeInput<'a> {
    pub(super) completed_with_assistant_reply: bool,
    pub(super) cancel_token: Option<&'a crate::domain::types::runtime::CancellationToken>,
    pub(super) final_response: String,
    pub(super) all_tool_results: Vec<ToolExecutionRecord>,
    pub(super) on_progress: &'a Option<ProgressCallback>,
    pub(super) turn_activity_id: &'a str,
    pub(super) started_ms: u64,
    pub(super) r_prov: String,
    pub(super) r_ep: String,
    pub(super) turn_num: u64,
    pub(super) frame_index: u64,
    pub(super) active_model: String,
    pub(super) is_fallback_model: bool,
    pub(super) effective_posture: ExecutionPosture,
    pub(super) accumulated_usage: ProviderTokenUsage,
    pub(super) last_prefix_hash: String,
    pub(super) last_prefix_status: String,
    pub(super) snap_before: Option<String>,
    pub(super) last_composed_summary: String,
    pub(super) tools_admitted: bool,
}

impl AgentEngine {
    pub(super) fn finalize_tick_outcome(&self, f: TickFinalizeInput<'_>) -> EngineTickResult {
        let mut final_response = f.final_response;
        let cancelled =
            !f.completed_with_assistant_reply && f.cancel_token.is_some_and(|t| t.is_cancelled());
        if cancelled {
            final_response = "Turn cancelled by user.".to_string();
        } else if final_response.trim().is_empty() {
            final_response = if !f.all_tool_results.is_empty() {
                let success_count = f.all_tool_results.iter().filter(|r| r.success).count();
                let tool_names: Vec<String> =
                    f.all_tool_results.iter().map(|r| r.name.clone()).collect();
                format!(
                    "Completed {} tool action(s) successfully: {}.",
                    success_count,
                    tool_names.join(", ")
                )
            } else {
                "Turn completed with no text response from model.".to_string()
            };
        }
        if !f.completed_with_assistant_reply {
            Self::heal_dangling_tools(
                &mut self.session.lock().unwrap_or_else(|e| e.into_inner()),
                if cancelled {
                    "[Turn cancelled by user]"
                } else {
                    &final_response
                },
            );
        }
        let (outcome, phase, status, note) = if cancelled {
            (
                EngineTickOutcome::Cancelled,
                EngineProgressPhase::Cancelled,
                EngineProgressStatus::Cancelled,
                "Turn cancelled by user.",
            )
        } else {
            (
                EngineTickOutcome::Completed,
                EngineProgressPhase::Completed,
                EngineProgressStatus::Completed,
                "Turn completed",
            )
        };
        self.emit_progress_internal(
            f.on_progress,
            f.turn_activity_id,
            phase,
            status,
            note,
            None,
            f.started_ms,
            None,
        );
        let dur = now_ms().saturating_sub(f.started_ms);
        let receipt = self.build_and_persist_turn_receipt(
            f.turn_num,
            f.frame_index,
            &f.r_prov,
            &f.r_ep,
            &f.active_model,
            f.effective_posture,
            outcome,
            dur,
            f.accumulated_usage,
            f.last_prefix_hash,
            f.last_prefix_status,
            f.snap_before,
            &f.all_tool_results,
        );
        EngineTickResult {
            frame_index: f.frame_index,
            outcome,
            active_model: f.active_model,
            is_fallback_model: f.is_fallback_model,
            is_slash_command: false,
            composed_prompt: f.last_composed_summary,
            response: final_response,
            tool_results: f.all_tool_results,
            safe_to_retry: Some(!f.tools_admitted),
            duration_ms: dur,
            receipt: Some(receipt),
        }
    }
}
