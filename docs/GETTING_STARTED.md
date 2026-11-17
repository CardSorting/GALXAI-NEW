<!-- [LAYER: UI] -->
# Getting Started

GALXAI asks whether reusing safe, repeated inference work can reduce provider demand enough to help distinct requests—and where the added machinery makes Direct execution the better choice. This guide gets you from a local run to the evidence behind that question.

> **Current scope:** This is an in-process Rust demonstration and an offline study harness. Provider responses are generated locally; the ledger, queue, stream hub, and artifact store are in memory. The studies are synthetic or normalized models, not live-provider tests or production telemetry.

## 1. Prepare the workspace

Install Rust stable with `rustfmt` and Clippy, Node.js 20 or newer, and Git. The repository checks use Node built-ins, so you do not need to install npm packages.

```bash
cargo build
```

## 2. Run the local demonstration

```bash
cargo run
```

The program registers sample tenant and provider-shard data, submits one run, processes it, then prints the generated response, run events, and result manifest. The sample credentials are placeholders used by the local model; no external provider is contacted.

## 3. Run the strategy studies

```bash
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

Commission 12 compares candidate execution strategies on a synthetic request mix. Commission 13 models competing requests sharing constrained resources. Both commands emit JSON for inspection; all reported costs, capacity, and performance values are model outputs.

The clearest capacity example is a matched Commission 13 provider-limited case: Direct completed 7 cold-unique competing requests, while Selective completed 39; total completions rose from 15 to 79 of 80. Full GALX also completed 79 and had twice Selective’s modeled GALX charge in that case. The run still missed its latency, failure/deadline, and provider-utilization gates. A separate [Commission 7 high-churn comparison](COMMISSION-7-RESEARCH-FINDINGS.md) showed Full GALX costing more than Direct. Read the [strategy study guide](knowledgebase/06-execution-strategies-and-candidate-study.md) for the comparisons, methods, and limits before drawing conclusions.

## 4. Follow the code and evidence

1. Read the [repository README](../README.md) for the project objective and current implementation boundary.
2. Use the [system architecture reference](knowledgebase/01-system-architecture.md) and [project map](PROJECT_MAP.md) to find code ownership.
3. Read [KB-06](knowledgebase/06-execution-strategies-and-candidate-study.md), then the [final claim validation](COMMISSION-15-FINAL-CLAIM-VALIDATION.md) for research results and counterexamples.
4. Check the [Code-to-Doc Map](CODE_TO_DOC_MAP.md) before changing code, then update the matching docs and tests.

The [documentation portal](README.md) links to API, domain, operations, ADR, and commission records. The [engineering wiki](wiki/Home.md) explains system concepts and current implementation boundaries.

## 5. Verify a change

Run the full workspace checks before submitting an implementation change:

```bash
npm run verify
```

To run the local API persistence suite or the 10-stage Chromium + Rust full-stack end-to-end user journey evaluation (requires built `frontend/dist` and Playwright Chromium):

```bash
npm run verify:frontend
npm run test:local
npm run test:journey
```

For documentation-only edits, run the focused documentation and architecture checks:

```bash
npm run docs:check
node bin/joy-check.mjs . --theme strict
git diff --check
```

Markdown documents use a `<!-- [LAYER: UI] -->` header. See [Codebase Standards](CODEBASE_STANDARDS.md) and [Contributing](../CONTRIBUTING.md) for the repository rules and review workflow.
