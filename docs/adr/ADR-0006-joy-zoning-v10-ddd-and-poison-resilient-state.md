<!-- [LAYER: PLUMBING] -->

# ADR-0006: Joy-Zoning v10, DDD Specifications, JoyRide Cache & Poison-Resilient State

- **Status**: Accepted
- **Date**: 2026-11-07
- **Implementation**: [`spider.spec.json`](file:///Users/bozoegg/Desktop/GALXAI/spider.spec.json), [`stability.config.json`](file:///Users/bozoegg/Desktop/GALXAI/stability.config.json), [`src/plumbing/joy_zoning.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/joy_zoning.rs), [`src/plumbing/sync.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/sync.rs), [`src/domain/specifications.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/specifications.rs), [`src/core/joyride/`](file:///Users/bozoegg/Desktop/GALXAI/src/core/joyride/mod.rs)

---

## 1. Context

As `galxai` evolves from an initial prototype into a production multi-tenant inference fabric, three structural risks emerge:
1. **Architectural Drift**: Business rules (`Shard` eligibility, `RunStatus` transitions) becoming entangled with Axum HTTP handlers (`ui`) or lock/storage primitives (`infrastructure`).
2. **RwLock Poison Cascades**: In Rust, if any thread panics while holding a `std::sync::RwLock` write guard, the lock becomes poisoned and subsequent unguarded `.unwrap()` calls on lock guards panic across all tenants.
3. **Unbounded Hot-Path Memory Growth**: Caching hot execution artifacts, command outputs, or shard failure histories without strict byte budgets and deterministic invalidation causes OOM kills under sustained load.

---

## 2. Decision

1. **Joy-Zoning v10 Five-Layer Architecture**:
   - Enforce strict unidirectional layering across `plumbing` -> `domain` -> `core` -> `infrastructure` -> `ui` via [`validate_joy_zoning`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/joy_zoning.rs#L188-L295), configured in [`spider.spec.json`](file:///Users/bozoegg/Desktop/GALXAI/spider.spec.json) and [`stability.config.json`](file:///Users/bozoegg/Desktop/GALXAI/stability.config.json).
   - Require `[LAYER: TYPE]` header tags and prohibit I/O or lock primitives inside `src/domain/`.
2. **DDD Specifications & Domain Events**:
   - Encapsulate shard capability and admission rules in composable [`Specification<T>`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/specifications.rs#L12-L52) implementations (`ShardCapabilitySpecification`, `ShardAdmissionSpecification`) and emit immutable [`FabricDomainEvent`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/specifications.rs#L57-L100) records.
3. **Poison-Resilient `SharedState<T>` Wrapper**:
   - Provide [`SharedState<T>`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/sync.rs#L16-L70) in `src/plumbing/sync.rs`, which recovers inner lock guards via `PoisonError::into_inner()` while incrementing an atomic `poison_recoveries` counter for observability.
4. **Bounded JoyRide Execution Cache & Failure History**:
   - Implement [`src/core/joyride/`](file:///Users/bozoegg/Desktop/GALXAI/src/core/joyride/mod.rs) with canonical SHA-256 fingerprinting (`create_joyride_fingerprint`), 32 MiB default memory budgets (`JoyRideBudgetConfig`), and head/tail truncation (`summarize_joyride_command_output`).
   - Cap per-shard failure logs at [`MAX_SHARD_FAILURE_HISTORY`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L12) (`64` entries).

---

## 3. Consequences

- **Positive**:
  - Architectural boundaries and layer smells can be audited programmatically in unit tests via `validate_joy_zoning`.
  - Pure domain logic can be tested without spinning up async runtimes or mock databases.
  - Memory usage for failure histories and hot cache entries is deterministically bounded.
- **Negative / Trade-offs**:
  - Contributors must include `[LAYER: TYPE]` headers and respect unidirectional import rules when adding new modules.
