<!-- [LAYER: UI] -->

# KB-05: JoyRide Execution Cache & Joy-Zoning v10 Governance

> **Scope note:** `src/core/joyride/` is a process-local workspace/execution cache. It is distinct from the `ExecutionStrategy::JoyRideOnly` result-reuse mechanism used by the offline commission simulators. Neither establishes a production shared cache or durable cache state.

## 1. Joy-Zoning v10 Architectural Sovereignty (`src/plumbing/joy_zoning.rs`)

`galxai` enforces the **Joy-Zoning v10 + DDD** architectural governance specification configured in [`spider.spec.json`](../../spider.spec.json) and [`stability.config.json`](../../stability.config.json).

### 1.1 The Five-Layer Taxonomy

| Layer | Tag | Allowed Crate Dependencies | Max I/O Entropy | Max Complexity | Purpose |
| :--- | :--- | :--- | :---: | :---: | :--- |
| **Plumbing** | `[LAYER: PLUMBING]` | None (leaf layer) | `0.0` | `500` | Stateless cryptography (`AesGcmVault`), `SharedState<T>`, Joy-Zoning linter |
| **Domain** | `[LAYER: DOMAIN]` | `Plumbing`, `Domain` | `0.0` | `5000` | Pure DDD Aggregates, Value Objects, `Specification<T>`, `FabricDomainEvent` |
| **Core** | `[LAYER: CORE]` | `Plumbing`, `Domain`, `Core`, `Infrastructure` | `0.0` | `3000` | Application orchestration, `FederationRouter`, `JoyRide` cache |
| **Infrastructure** | `[LAYER: INFRASTRUCTURE]` | `Plumbing`, `Domain`, `Core`, `Infrastructure` | `1.0` | `10000` | `D1Ledger`, `R2ObjectStore`, `ProviderAdapterRegistry`, queues |
| **UI** | `[LAYER: UI]` | All layers (`Plumbing`, `Domain`, `Core`, `Infrastructure`, `UI`) | `1.0` | `15000` | Axum HTTP Gateway (`src/api.rs`), SSE formatting, status mapping |

### 1.2 Automated Smell & Boundary Checks (`validate_joy_zoning`)

[`validate_joy_zoning`](../../src/plumbing/joy_zoning.rs) validates source files against five rules:
1. **Mandatory Header Tag**: Every zoned file must declare `// [LAYER: TYPE]` (or `<!-- [LAYER: TYPE] -->` for Markdown) within the first 10,000 characters.
2. **Principle of Geographic Alignment (PGA)**: Files inside `src/domain/`, `src/core/`, `src/infrastructure/`, `src/plumbing/`, or `src/ui/` must have a `[LAYER: ...]` tag matching their directory path.
3. **Unidirectional Dependency Enforcement**: `ArchitecturalLayer::can_import` blocks upward imports (e.g., `Plumbing` importing `Domain`, `Domain` importing `Infrastructure`/`Core`/`Ui`, or `Core`/`Infrastructure` importing `Ui`). Cross-module Rust/TS dependencies maintain `CyclePenalty=0` under `node bin/joy-check.mjs . --theme strict` (with 1-way splits across [`sse_dialects.rs`](../../src/infrastructure/sse_dialects.rs) -> [`sse_stream.rs`](../../src/infrastructure/sse_stream.rs), [`ops_commerce.rs`](../../src/domain/cms/ops_commerce/mod.rs) <- [`ops_commerce_ext.rs`](../../src/domain/cms/ops_commerce_ext/mod.rs), and [`cms_nav.rs`](../../src/ui/cms_nav.rs)). `vendor/heav3ns-joy` also parses nested `tsconfig.json` `@/*` aliases (`NodeWorkspaceScanner.mjs`), multi-line Rust `use` trees (`sourceScanner.mjs`), and hardened `BufferedDb`/mutex/WAL transaction rollback in [`bin/joy-trinity.mjs`](../../bin/joy-trinity.mjs).
4. **Pure Domain Enforcement**: Rejects any use of `tokio::`, `axum::`, `std::fs::`, `std::net::`, `RwLock`, `Mutex`, or `broadcast::` inside `[LAYER: DOMAIN]` files, and flags domain files exceeding 500 lines with >3 public types.
5. **Lock Poison Smell Detection**: Flags unguarded `RwLock` read/write `.unwrap()` calls in favor of [`SharedState<T>`](../../src/plumbing/sync.rs).

---

## 2. Poison-Resilient Synchronization (`src/plumbing/sync.rs`)

In multi-tenant concurrent servers, unguarded `std::sync::RwLock` `.unwrap()` calls create a fatal availability hazard: if one thread panics while holding a write lock, the lock becomes permanently poisoned and panics every subsequent tenant request.

[`SharedState<T>`](../../src/plumbing/sync.rs#L16-L70) wraps `Arc<RwLock<T>>` with an atomic `poison_recoveries: Arc<AtomicU64>` counter:
- On `Err(poisoned)`, it increments `poison_recoveries` (`Ordering::Relaxed`) and recovers the inner guard via `poisoned.into_inner()`.
- Callers can inspect [`SharedState::poison_recovery_count()`](../../src/plumbing/sync.rs#L67-L69) to detect recovered lock poisoning. The current API does not expose this as a deployed operator health endpoint, and local recovery does not establish production availability.

---

## 3. JoyRide Execution Cache (`src/core/joyride/`)

**JoyRide** is an in-process, bounded hot-execution cache substrate designed for active execution paths, verification reuse, and workspace indexing.

### 3.1 Cache Kinds & Default Budgets ([`JoyRideBudgetConfig`](../../src/core/joyride/types.rs#L222-L251))

| `JoyRideCacheKind` | Eviction Rank | Default Budget | Purpose |
| :--- | :---: | :---: | :--- |
| `HotExecution` | `0` (evicted first) | `4 MiB` | Short-lived hot execution state (`run-hot`) |
| `ScratchArtifact` | `1` | `8 MiB` | Ephemeral task scratch artifacts (`scratch-artifact`) |
| `TaskLocal` | `2` | `8 MiB` | Task-scoped intermediate state |
| `Verification` | `3` | `8 MiB` | Deterministic test/build verification results (`verification`) |
| `WorkspaceIndex` | `4` (retained longest) | `12 MiB` | Structural workspace and capability indexes |

Global defaults in `JoyRideBudgetConfig::default()`:
- `max_total_bytes`: `32 MiB`
- `max_entry_bytes`: `512 KiB`
- `max_per_task_bytes`: `8 MiB`
- `max_artifact_count`: `128`
- `emergency_target_ratio`: `0.35`

### 3.2 Deterministic Canonical Fingerprinting ([`src/core/joyride/keys.rs`](../../src/core/joyride/keys.rs))

[`create_joyride_fingerprint`](../../src/core/joyride/keys.rs#L19-L24) recursively canonicalizes any `serde::Serialize` value by sorting all JSON object keys lexicographically (`canonicalize_json`) before computing its `SHA-256` hex digest.

Specialized key builders include:
- [`create_run_hot_cache_key(tenant_id, run_id, artifact)`](../../src/core/joyride/keys.rs#L118-L127) -> `joyride:run-hot:<sha256>`
- [`create_command_result_cache_key(command, cwd, environment_fingerprint)`](../../src/core/joyride/keys.rs#L59-L72) -> `joyride:command-result:<sha256>`
- [`create_verification_cache_key(...)`](../../src/core/joyride/keys.rs#L74-L97) -> `joyride:verification:<sha256>`
- [`create_scratch_artifact_cache_key(...)`](../../src/core/joyride/keys.rs#L99-L116) -> `joyride:scratch-artifact:<sha256>`

### 3.3 Bounded Output Summarization ([`src/core/joyride/summaries.rs`](../../src/core/joyride/summaries.rs))

To prevent massive command or model outputs from exhausting hot memory, [`summarize_joyride_command_output(output, max_chars)`](../../src/core/joyride/summaries.rs#L15-L54) preserves the first **65%** (`head_len`) and last **35%** (`tail_len`) of characters when `char_count > max_chars`, inserting a `[JoyRide summary truncated N chars]` marker and recording both `original_bytes` and `summary_bytes`.

## 4. Inference reuse strategies in the study engine

The commission simulation engine also models completed-result reuse and concurrent miss consolidation. These are separate from the workspace task cache described above:

- `JoyRideOnly` models a completed-result hit for matching, cache-safe execution identities.
- `SingleFlightOnly` models joining identical in-flight misses.
- `JoyRideSingleFlightOnly` combines the two; Commission 13's sequential repetitive case shows no added capacity benefit from single-flight over JoyRide alone.
- Direct bypass remains necessary when requests are cold, high churn, side-effecting, or fail freshness/safety checks.

In the live runtime (`src/core/joyride/engine.rs`), `ExecutionIdentityV1` isolates cache keys by requested `pool_id` and `Capability::LongContext`; `FederationRouter::verify_cache_hit_admission` blocks stale/revoked or quota-exhausted shards before serving hits (while settling `0` billable tokens against quota without bypassing daily run counts); pressure eviction (`trim_pressure`, `evict_task_under_pressure`, `evict_kind_under_pressure`, `evict_under_pressure`) sorts candidate entries in a single O(N log N) pass prioritizing stale and TTL-expired items first and invalidates transient pre-dispatch run rejections (`invalidate_idempotent_run`) without pinning failed idempotency keys; and [`R2ObjectStore`](../../src/storage.rs) bounds in-memory object caching (`MAX_CACHE_ENTRIES = 4096`, `MAX_CACHE_BYTES = 64 MiB`, `STARTUP_PRELOAD_MAX_BYTES = 32 MiB`) with atomic local `put_if_absent` creation (`O_EXCL`).

The Commission 12 selector and Commission 13 capacity selector use different offline rules. Their thresholds are not live runtime policy. See [KB-06](06-execution-strategies-and-candidate-study.md) for the exact logic and the 7-to-39 competing-completion finding.
