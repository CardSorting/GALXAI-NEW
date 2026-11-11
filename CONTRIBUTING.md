<!-- [LAYER: UI] -->
# Contributing to GALXAI

This guide defines the change, review, and verification path for the HEAV3NS Federated Inference Fabric. Read the [Code of Conduct](CODE_OF_CONDUCT.md), [Security Policy](SECURITY.md), [Agent Instructions](AGENTS.md), and [Documentation Guide](docs/DOCS_GUIDE.md) before making a substantial change.

## Before editing

1. Read the owning module and its nearest tests and documentation.
2. Identify the architectural zone and any contracts the change crosses. Use [Codebase Standards](docs/CODEBASE_STANDARDS.md) and the [Project Map](docs/PROJECT_MAP.md).
3. Record behavior changes in the relevant ADR, API/reference page, playbook, or research report. Use the [Code-to-Doc Map](docs/CODE_TO_DOC_MAP.md).
4. Keep changes scoped. Do not weaken a validator or delete evidence to make a check pass.

## Development setup

Prerequisites: stable Rust with `rustfmt` and Clippy, and Node.js 20 or newer. The Node tools in `bin/` use built-in modules; no `npm install` is required.

```bash
git clone <repository-url>
cd GALXAI
cargo build
npm run verify
```

For focused work, use the corresponding checks:

```bash
cargo fmt --all -- --check
cargo test
npm run lint:clippy
node bin/joy-check.mjs . --theme strict
npm run docs:check
node bin/joy-trinity.mjs selftest
```

## Architecture and file rules

- Every Rust source file starts with its mapped `// [LAYER: ZONE]` header. Every Markdown document starts with `<!-- [LAYER: UI] -->`, except `spec/**` (`DOMAIN`) and `workflows/**` (`CORE`).
- Keep `DOMAIN` free of I/O and runtime concerns. Keep `PLUMBING` pure and dependency-free. Route infrastructure capabilities through domain interfaces. Keep UI code out of core and adapters.
- Follow the path mappings in `stability.config.json` and `spider.spec.json`; update both together when a zone moves.
- Prefer focused modules. When a touched module exceeds its configured size tier, split cohesive responsibilities or document a justified exception.
- Do not add a dependency without recording the operational and supply-chain reason and updating `Cargo.toml`, `Cargo.lock`, and the dependency notes.

## Documentation changes

Use the correct document type: normative rules in `spec/`, implementation workflows in `workflows/`, decisions in ADRs, recovery procedures in playbooks, incidents in post-mortems, stable technical reference in the knowledgebase, and conceptual explanation in the wiki. Use the templates in `docs/adr/` and `docs/post-mortems/`.

All internal links must be relative. Avoid machine-specific `file:///` links. Keep directory indexes complete, update `docs/PROJECT_MAP.md` and `docs/CODE_TO_DOC_MAP.md` when structure or ownership changes, and update `CHANGELOG.md` when user-visible behavior or commands change.

## Pull request checklist

- [ ] The change follows zone ownership and formal interface boundaries.
- [ ] Tests cover changed behavior, including failure and edge cases where relevant.
- [ ] `cargo fmt --all -- --check` passes.
- [ ] `cargo test` passes.
- [ ] `npm run lint:clippy` completes; review and reduce any reported warnings.
- [ ] `node bin/joy-check.mjs . --theme strict` passes.
- [ ] `npm run docs:check` passes.
- [ ] `node bin/joy-trinity.mjs selftest` passes when portable Trinity behavior changes.
- [ ] Documentation, indexes, ADRs, and changelog are updated as applicable.
- [ ] No credentials, customer data, local paths, or generated scratch artifacts are included.

## Review expectations

Describe the user or operator impact, the evidence supporting the change, the checks run, and any known limitation. Keep simulations and projections labeled as modeled; do not present them as production measurements.
