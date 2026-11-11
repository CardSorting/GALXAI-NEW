<!-- [LAYER: UI] -->
# Getting Started

This walkthrough prepares a local GALXAI checkout, explains its architecture, and shows the standard verification path.

> **Scope:** The ledger, queue, artifact store, and provider implementation currently run in process; provider responses are simulated. The Commission studies are offline models, not production telemetry or live-provider tests.

## Prerequisites

- Rust stable with `rustfmt` and Clippy components.
- Node.js 20 or newer for the repository CLI tools.
- Git.

The verification tools use Node built-ins; no `npm install` is required.

## Build and verify

```bash
cargo build
npm run verify
```

To run a single layer of checks:

```bash
cargo fmt --all -- --check
cargo test
npm run lint:clippy
node bin/joy-check.mjs . --theme strict
npm run docs:check
node bin/joy-trinity.mjs selftest
```

## Read the system

1. Start with the [repository README](../README.md) and [documentation portal](README.md).
2. Read the [Constitution](CONSTITUTION.md) and [Project Map](PROJECT_MAP.md) for boundaries and ownership.
3. Follow the [system architecture](knowledgebase/01-system-architecture.md) and [domain model](knowledgebase/02-domain-model-and-state-machine.md).
4. Review the [API reference](knowledgebase/04-api-reference-and-delivery-modes.md) before changing HTTP behavior.
5. Use the [Code-to-Doc Map](CODE_TO_DOC_MAP.md) before editing an implementation area.

## Make a small change

Identify the owning zone, update its contract and tests, then update the matching documentation. New Markdown files use `<!-- [LAYER: UI] -->` unless they are under `spec/` or `workflows/`; see [Codebase Standards](CODEBASE_STANDARDS.md). Run `npm run docs:check` after documentation changes and `npm run verify` before a code change is considered ready.

## Explore the execution-strategy studies

```bash
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

These commands compare Direct, JoyRide, single-flight, Full GALX, and selective-bypass candidates using local synthetic inputs. They do not call live providers. Read [KB-06](knowledgebase/06-execution-strategies-and-candidate-study.md) before interpreting cost, throughput, or capacity values.
