<!-- [LAYER: UI] -->
# AGENTS.md — Operational Acquisition Protocol for Coding Agents

This file is the direct operational entrypoint for any autonomous coding agent, pair-programming assistant, or automated workflow encountering **GALXAI (HEAV3NS Federated Inference Fabric)**.

You do **not** need a custom harness, MCP tool, or plugin to use Joyzoning in this repository. Follow the protocol below to maintain strict Joyzoning compliance across all tasks.

---

## Phase 1: Instant Mental Model (Read First)

Every source file in this Joyzoned project belongs to exactly **one of five architectural zones**:

1. **`DOMAIN` (`src/domain/`)**: Pure Domain-Driven Design aggregates, entities, value objects, specifications, domain events, and formal interfaces (`src/domain/interfaces/I*.rs`).
   - **Hard Invariant**: **0% I/O**. Never import networking, filesystem, runtime executors, or UI in `domain`. Never import from `infrastructure` or `ui`.
2. **`CORE` (`src/core/`, `src/execution.rs`, `src/federation.rs`)**: Application use-case orchestration, state machines, federation routers, JoyRide execution cache, and execution coordinator.
   - **Hard Invariant**: Coordinates `domain` logic and `infrastructure` ports. Never import `ui`. Low-level I/O is delegated to `infrastructure` via formal interfaces.
3. **`INFRASTRUCTURE` (`src/infrastructure/`, `src/crypto.rs`, `src/ledger.rs`, `src/providers.rs`, `src/storage.rs`)**: Concrete adapters for Cloudflare D1 ledger, R2 object store, tenant AES-256-GCM credential vault, and provider HTTP/streaming clients.
   - **Hard Invariant**: Implements interfaces defined in `src/domain/interfaces/` (`ID1Ledger`, `IR2ObjectStore`, `ICredentialVault`, `IProviderAdapterRegistry`). Never import `ui`. May only import types and interfaces from `domain` (`crate::domain::types` / `crate::domain::interfaces`), never concrete domain orchestrators.
4. **`UI` (`src/ui/`, `src/api.rs`, `src/main.rs`, `tests/`)**: HTTP endpoints (Axum router), Server-Sent Events (SSE) streaming delivery, CLI demonstration binary, and acceptance test suites.
   - **Hard Invariant**: Renders state and captures user intent, routing actions through `core` controllers. Never import directly from `infrastructure` (except inside designated composition roots such as `main.rs` and `acceptance.rs`).
5. **`PLUMBING` (`src/plumbing/`)**: Stateless, context-free helper functions, SHA-256 / AES-GCM primitives, poison-resilient synchronization (`SharedState<T>`), and architectural linters (`joy_zoning.rs`).
   - **Hard Invariant**: Leaf dependency layer. Must be completely stateless and must **never** import from `domain`, `core`, `infrastructure`, or `ui`.

---

## Phase 2: The Five Mandatory Coding Rules

Whenever you create or modify a file in this repository, enforce these 5 rules before concluding your turn:

### Rule 1: Top-of-File `[LAYER: <ZONE>]` Header Tag
Every source file must include its zone header within the first 10,000 characters:
- **Rust (`.rs`)**: `// [LAYER: <ZONE>]`
- **Markdown (`.md`)**: `<!-- [LAYER: <ZONE>] -->`
- **Shell / YAML / TOML (`.sh`, `.yml`, `.yaml`, `.toml`)**: `# [LAYER: <ZONE>]` (shell scripts put the tag after the shebang)

### Rule 2: Principle of Geographic Alignment (PGA)
A file's physical path must match its header tag according to `stability.config.json` and `spider.spec.json`:
- `src/domain/**` -> `[LAYER: DOMAIN]`
- `src/core/**`, `src/execution.rs`, `src/federation.rs` -> `[LAYER: CORE]`
- `src/crypto.rs`, `src/ledger.rs`, `src/providers.rs`, `src/storage.rs` -> `[LAYER: INFRASTRUCTURE]`
- `src/plumbing/**` -> `[LAYER: PLUMBING]`
- `src/ui/**`, `src/api.rs`, `src/main.rs`, `tests/**`, `runner.md` -> `[LAYER: UI]`
- `docs/**` and root documentation -> `[LAYER: UI]`
- `spec/**` -> `[LAYER: DOMAIN]`; `workflows/**` -> `[LAYER: CORE]`
- `Cargo.toml` and `.github/workflows/**` -> `[LAYER: INFRASTRUCTURE]`; `.github/**` issue templates and `bin/**` shell tools -> `[LAYER: UI]`

### Rule 3: Import Depth & Direction Discipline
- **Direction**: `ui` -> `core` -> `domain` <- `infrastructure`; `plumbing` imports nothing.
- **Max Relative Parent Traversal**: Never write `../../../../` (4 or more `../` segments). Max depth is 3.
- **No Circular Dependencies (`SPI-201`)**: Runtime cyclic dependencies are strictly forbidden.

### Rule 4: Contractual Sovereignty (`I<ClassName>`)
When `core` depends on `infrastructure` capabilities (`D1Ledger`, `R2ObjectStore`, `CredentialVault`, `ProviderAdapterRegistry`), bind against formal `I<ClassName>` traits in `src/domain/interfaces/`.

### Rule 5: Module Size & Simplicity Caps
- Keep modules Small & Sharp (Tier 1: 0–800 lines).
- Avoid bloated domain aggregates (>3 structs/enums per file should be grouped into submodules or explicitly audited).

### Documentation and Change Record
- Use the taxonomy in [`docs/DOCS_GUIDE.md`](docs/DOCS_GUIDE.md): normative rules in `spec/`, methods in `workflows/`, durable decisions in ADRs, recovery steps in playbooks, incidents in post-mortems, stable behavior in the knowledgebase, and concepts in the wiki.
- Keep internal links repository-relative. Never commit `file:///Users/...` links.
- Update affected indexes and [`docs/CODE_TO_DOC_MAP.md`](docs/CODE_TO_DOC_MAP.md). Update `CHANGELOG.md` for behavior, command, API, or validation-policy changes.
- Use the templates in `docs/adr/0000-adr-template.md` and `docs/post-mortems/0000-postmortem-template.md`.
- `npm run docs:check` is a required gate for Markdown and docs changes.

---

## Phase 3: Execution Workflow for Tasks

1. **Pre-Implementation Triad Audit**:
   - **Architect**: Which zone owns each file? Are boundaries respected?
   - **Critic**: What are edge cases, empty values, poison-resilience requirements?
   - **SRE**: How are errors surfaced (`FabricError`)? Can runs be safely reconciled?
2. **Producer-Before-Consumer Order**:
   - `PLUMBING` -> `DOMAIN` interfaces & types -> `INFRASTRUCTURE` adapters -> `CORE` orchestrators -> `UI` / endpoints / tests.
3. **Documentation Impact Review**:
   - Use [`docs/CODE_TO_DOC_MAP.md`](docs/CODE_TO_DOC_MAP.md) to find affected pages.
   - Update source-linked docs, collection indexes, project maps, and changelog as applicable.
4. **Self-Verification**:
   ```bash
   cargo fmt --all -- --check                                       # Rust formatting
   cargo test                                                       # Rust unit and acceptance suite
   npm run lint:clippy                                               # Rust lint diagnostics (warnings are currently advisory)
   node bin/joy-check.mjs . --theme strict                          # architectural conformance
   npm run docs:check                                               # required docs, tags, links, indexes, and sections
   node bin/joy-trinity.mjs selftest                                # portable runtime primitives
   npm run verify                                                   # complete CI-equivalent gate
   ```

---

## Phase 4: Agent Self-Check Rubric (Zero-Tool Fallback)

- [ ] **1. Header Present**: Does the file start with a valid `[LAYER: <ZONE>]` comment?
- [ ] **2. Geographic Match**: Does `<ZONE>` match the configured zone mapping?
- [ ] **3. Domain Purity**: Does `domain` have zero I/O imports and zero infrastructure dependencies?
- [ ] **4. Plumbing Isolation**: Does `plumbing` have zero upward imports and zero mutable module state?
- [ ] **5. Contractual Sovereignty**: Are infrastructure dependencies bound to formal `I*` interfaces?
- [ ] **6. Documentation Synced**: Are mapped docs, indexes, relative links, and changelog current?
- [ ] **7. Green Verification**: Does `npm run verify` pass, or does the final report identify each failure and check not run?

---

## Phase 5: Operating the Portable Trinity (Any Harness)

Joyzoning also ships three zero-dependency operational primitives: **BroccoliQueue** (durable jobs), **BufferedDb** (write-behind tables), and **AgentSwarm** (specialist planning/dispatch). Operate them from any shell; no MCP, plugin, or install step is needed.

```bash
node bin/joy-trinity.mjs selftest                         # run first; exit 0 means queue + db + swarm work here
node bin/joy-trinity.mjs --help                           # complete command list; `<command> --help` for any command
node bin/joy-trinity.mjs doctor                           # diagnose environment and state directory
node bin/joy-trinity.mjs queue add <name> --data '<json>' [--key <idempotency-key>]
node bin/joy-trinity.mjs queue drain <name> --handler <module.mjs>   # default export: async (job) => result
node bin/joy-trinity.mjs queue list --state failed
node bin/joy-trinity.mjs db push <table> --data '<json>'  &&  node bin/joy-trinity.mjs db select <table> --where id=1
node bin/joy-trinity.mjs swarm classify --task "<what to do>"
```

