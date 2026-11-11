<!-- [LAYER: UI] -->

# PB-005: Joy-Zoning Architectural Audit & JoyRide Cache Operations

- **Playbook ID**: PB-005
- **Related ADR / Post-Mortem**: [ADR-0006](../adr/ADR-0006-joy-zoning-v10-ddd-and-poison-resilient-state.md), [PM-004](../post-mortems/PM-004-leaked-shard-leases-and-rwlock-poison-cascade.md)
- **Target Audience**: Core Maintainers / Architecture Governance

---

## Triage at a glance

| Signal | Required safety invariant |
|---|---|
| The Joyzoning audit fails, lock recoveries rise, or cache budgets are under pressure. | Do not bypass an architectural boundary to silence a finding; keep cache and output budgets bounded. |

## Remediation steps

Follow the ordered procedure in this playbook. Record the affected tenant and run identifiers, inspect persisted evidence before mutation, and stop if the provider outcome or ownership boundary is ambiguous.

## 1. Auditing Joy-Zoning v10 Compliance (`validate_joy_zoning`)

Whenever adding or refactoring modules under `src/`, run [`validate_joy_zoning`](../../src/plumbing/joy_zoning.rs#L188-L295) to verify layer sovereignty:

```rust
use galxai::plumbing::joy_zoning::validate_joy_zoning;

let content = std::fs::read_to_string("src/domain/shard.rs")?;
let report = validate_joy_zoning("src/domain/shard.rs", &content);
if !report.success {
    for err in &report.errors {
        eprintln!("Joy-Zoning violation: {err}");
    }
}
```

### Resolving Common Joy-Zoning Errors
| Violation Message | Resolution |
| :--- | :--- |
| `Missing mandatory [LAYER: TYPE] header tag.` | Prepend `// [LAYER: DOMAIN]` (or `CORE`, `INFRASTRUCTURE`, `PLUMBING`, `UI`) to line 1 of the `.rs` file, or `<!-- [LAYER: ...] -->` to `.md` files. |
| `Geographic Misalignment — Tag [LAYER: X] does not match path layer 'y'.` | Move the file to the matching directory (`src/domain/`, `src/core/`, `src/plumbing/`, etc.) or align the header tag. |
| `Domain layer cannot import from infrastructure layer.` | Extract a pure trait or DTO into `src/domain/` and implement the adapter in `src/infrastructure/` or `src/core/`. |
| `Forbidden I/O or lock primitive 'RwLock' in Domain layer.` | Move stateful synchronization out of `src/domain/`; keep Domain types pure value/entity structs. |
| `Reliability Smell — raw RwLock unwrap detected; use SharedState for poison resilience.` | Replace `Arc<RwLock<T>>` and unguarded lock `.unwrap()` calls with [`galxai::plumbing::sync::SharedState<T>`](../../src/plumbing/sync.rs#L16-L70). |

---

## 2. Monitoring `SharedState<T>` Poison Recoveries

If a worker thread panics while holding a write lock on a `SharedState<T>` instance, `SharedState` recovers the guard automatically rather than crashing subsequent requests, and increments its atomic recovery counter:

```rust
let count = shared_state.poison_recovery_count();
if count > 0 {
    eprintln!("WARNING: SharedState recovered from {count} poisoned lock event(s); inspect panic logs.");
}
```

---

## 3. Operating the JoyRide Execution Cache (`src/core/joyride/`)

### Generating Deterministic Cache Keys
Use the canonical SHA-256 key builders in [`galxai::core::joyride::keys`](../../src/core/joyride/keys.rs):

```rust
use galxai::core::joyride::create_run_hot_cache_key;

let key_mat = create_run_hot_cache_key("tenant_A", "run_01", "manifest");
println!("Key: {} (SHA-256: {})", key_mat.key, key_mat.fingerprint);
```

### Summarizing Large Command / Execution Outputs
Before caching diagnostic or tool output in `JoyRideCacheKind::HotExecution` or `ScratchArtifact`, bound its size with [`summarize_joyride_command_output`](../../src/core/joyride/summaries.rs#L15-L54):

```rust
use galxai::core::joyride::summarize_joyride_command_output;

let summary = summarize_joyride_command_output(&raw_output, 4096);
if summary.truncated {
    println!(
        "Compressed output from {} bytes to {} bytes",
        summary.original_bytes, summary.summary_bytes
    );
}
```

## Verification

Confirm the original symptom is absent, state and leases are consistent, and no unsafe provider attempt was added. Regression coverage: `test_18_documentation_knowledgebase_wiki_adrs_postmortems_playbooks_integrity and test_19_joyride_engine_budget_pressure_lru_and_invalidation` in [`tests/acceptance.rs`](../../tests/acceptance.rs).
