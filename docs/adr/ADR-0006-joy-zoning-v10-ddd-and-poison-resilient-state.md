<!-- [LAYER: UI] -->

# ADR-0006: Joy-Zoning v10, DDD Specifications, JoyRide Cache & Poison-Resilient State

- **Status**: Accepted
- **Date**: 2026-11-07
- **Implementation**: [`spider.spec.json`](../../spider.spec.json), [`stability.config.json`](../../stability.config.json), [`src/plumbing/joy_zoning.rs`](../../src/plumbing/joy_zoning.rs), [`src/plumbing/sync.rs`](../../src/plumbing/sync.rs), [`src/domain/specifications.rs`](../../src/domain/specifications.rs), [`src/core/joyride/`](../../src/core/joyride/mod.rs)

---

## Status

Accepted. Revisit this decision if its stated constraints or assumptions change. The architecture and lint rules are enforced in this repository; passing them is not a deployment or production-readiness certification.

## Context

As the `galxai` Rust workspace evolves, three structural risks need explicit controls:
1. **Architectural Drift**: Business rules (`Shard` eligibility, `RunStatus` transitions) becoming entangled with Axum HTTP handlers (`ui`) or lock/storage primitives (`infrastructure`).
2. **RwLock Poison Cascades**: In Rust, if any thread panics while holding a `std::sync::RwLock` write guard, the lock becomes poisoned and subsequent unguarded `.unwrap()` calls on lock guards panic across all tenants.
3. **Unbounded Hot-Path Memory Growth**: Caching hot execution artifacts, command outputs, or shard failure histories without strict byte budgets and deterministic invalidation causes OOM kills under sustained load.

---

## Decision

1. **Joy-Zoning v10 Five-Layer Architecture**:
   - Enforce strict unidirectional layering across `plumbing` -> `domain` -> `core` -> `infrastructure` -> `ui` via [`validate_joy_zoning`](../../src/plumbing/joy_zoning.rs#L188-L295), configured in [`spider.spec.json`](../../spider.spec.json) and [`stability.config.json`](../../stability.config.json).
   - Require `[LAYER: TYPE]` header tags and prohibit I/O or lock primitives inside `src/domain/`.
2. **DDD Specifications & Domain Events**:
   - Encapsulate shard capability and admission rules in composable [`Specification<T>`](../../src/domain/specifications.rs#L12-L52) implementations (`ShardCapabilitySpecification`, `ShardAdmissionSpecification`) and emit immutable [`FabricDomainEvent`](../../src/domain/specifications.rs#L57-L100) records.
3. **Poison-Resilient `SharedState<T>` Wrapper**:
   - Provide [`SharedState<T>`](../../src/plumbing/sync.rs#L16-L70) in `src/plumbing/sync.rs`, which recovers inner lock guards via `PoisonError::into_inner()` while incrementing an atomic `poison_recoveries` counter for observability.
4. **Bounded JoyRide Execution Cache & Failure History**:
   - Implement [`src/core/joyride/`](../../src/core/joyride/mod.rs) with canonical SHA-256 fingerprinting (`create_joyride_fingerprint`), 32 MiB default memory budgets (`JoyRideBudgetConfig`), and head/tail truncation (`summarize_joyride_command_output`).
   - Cap per-shard failure logs at [`MAX_SHARD_FAILURE_HISTORY`](../../src/domain/shard.rs#L12) (`64` entries).

---

## Consequences

- **Positive**:
  - Architectural boundaries and layer smells can be audited programmatically in unit tests via `validate_joy_zoning`.
  - Pure domain logic can be tested without spinning up async runtimes or mock databases.
  - Memory usage for failure histories and hot cache entries is deterministically bounded.
- **Negative / Trade-offs**:
  - Contributors must include `[LAYER: TYPE]` headers and respect unidirectional import rules when adding new modules.

## Verification

The decision is covered by `cargo test` (test_18_documentation_knowledgebase_wiki_adrs_postmortems_playbooks_integrity plus the strict Joyzoning audit) and the applicable architecture checks. Run `npm run verify` before changing this decision or its implementation.
