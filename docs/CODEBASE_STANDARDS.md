<!-- [LAYER: UI] -->
# Codebase Standards

This is the concise contributor reference for the GALXAI Rust repository. The binding zone map lives in `stability.config.json` and `spider.spec.json`; the agent workflow is in [AGENTS.md](../AGENTS.md).

## Repository layout

| Path | Zone | Responsibility |
|---|---|---|
| `src/domain/` | `DOMAIN` | Pure domain types, aggregates, specifications, events, interfaces, and simulation records |
| `src/core/`, `src/execution.rs`, `src/federation.rs`, `src/lib.rs` | `CORE` | Use-case orchestration, execution state machines, routing, JoyRide, and simulation coordination |
| `src/crypto.rs`, `src/ledger.rs`, `src/providers.rs`, `src/storage.rs`, `Cargo.toml` | `INFRASTRUCTURE` | Concrete adapters and the Rust dependency manifest |
| `src/plumbing/` | `PLUMBING` | Stateless primitives and the architectural linter |
| `src/ui/`, `src/api.rs`, `src/main.rs`, `tests/`, `bin/` | `UI` | HTTP/CLI boundaries, user-facing output, acceptance tests, and tools |
| `spec/` | `DOMAIN` | Normative architectural rules |
| `workflows/` | `CORE` | Engineering procedures and cross-zone workflows |
| `docs/` and root Markdown | `UI` | Human-facing documentation and operational records |

## Dependency rules

- `DOMAIN` has no I/O, runtime executor, UI, or infrastructure dependencies.
- `PLUMBING` stays stateless and imports no higher-level zone.
- `CORE` uses domain contracts and does not depend on UI.
- Infrastructure implements contracts owned by `src/domain/interfaces/` and does not import concrete domain orchestrators.
- UI routes intent through core. Direct infrastructure use is limited to explicit composition roots.
- Relative parent traversal is at most three levels. Runtime dependency cycles are forbidden.
- Keep `stability.config.json`, `spider.spec.json`, this page, and `docs/PROJECT_MAP.md` synchronized when ownership changes.
- Tagged TOML, YAML, and shell files use their native comment syntax; shell scripts place the layer tag immediately after the shebang.

## Rust conventions

- Use `rustfmt`; four-space indentation is enforced for `.rs` files.
- Return typed `FabricError` values at domain/application boundaries; do not erase actionable failure context.
- Prefer explicit state transitions, bounded collections, deterministic inputs, and poison-resilient synchronization where shared state is required.
- Keep domain behavior independent of wall-clock, filesystem, network, and executor state; pass required values through arguments or interfaces.
- Put public API, state machine, security, and recovery changes under acceptance coverage.
- Keep modules cohesive. Split growing modules when their responsibilities can be named and tested independently; document an exception instead of hiding it.

## Documentation and evidence

Markdown zone tags, relative links, templates, indexes, and required documents are enforced by `npm run docs:check`. See [Documentation Guide](DOCS_GUIDE.md) and [Code-to-Doc Map](CODE_TO_DOC_MAP.md).

Research artifacts must state whether a value is observed, simulated, estimated, or assumed. Preserve seeds, profiles, commands, input files, output files, and discrepancies. Do not generalize a result beyond its tested workloads.
