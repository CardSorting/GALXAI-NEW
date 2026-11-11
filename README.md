<!-- [LAYER: UI] -->
# GALXAI: Selective Inference Reuse and Capacity Studies

**Objective:** learn when safely reusing a completed inference result can avoid duplicate provider work, help complete distinct requests, and justify its overhead—and when requests should run Direct instead.

GALXAI is a Rust demonstration and offline research workspace. It models an inference execution path and compares Direct execution with completed-result reuse, concurrent duplicate consolidation, Full GALXAI, and selective bypass. The aim is to show benefits, costs, and counterexamples together.

<details>
<summary>Read this overview in another language</summary>

- <span lang="zh-CN">[简体中文](docs/i18n/README.zh-CN.md)</span>
- <span lang="ja-JP">[日本語](docs/i18n/README.ja-JP.md)</span>
- <span lang="vi">[Tiếng Việt](docs/i18n/README.vi.md)</span>
- <span lang="id">[Bahasa Indonesia](docs/i18n/README.id.md)</span>
- <span lang="ko-KR">[한국어](docs/i18n/README.ko-KR.md)</span>
- <span lang="es-419">[Español (Latinoamérica)](docs/i18n/README.es-419.md)</span>
- <span lang="pt-BR">[Português (Brasil)](docs/i18n/README.pt-BR.md)</span>
- <span lang="ru">[Русский](docs/i18n/README.ru.md)</span>
- <span lang="uk">[Українська](docs/i18n/README.uk.md)</span>
- <span lang="fr">[Français](docs/i18n/README.fr.md)</span>
- <span lang="de">[Deutsch](docs/i18n/README.de.md)</span>
- <span lang="zh-TW">[繁體中文](docs/i18n/README.zh-TW.md)</span>
- <span lang="hi">[हिन्दी](docs/i18n/README.hi.md)</span>
- <span lang="tr">[Türkçe](docs/i18n/README.tr.md)</span>
- <span lang="it">[Italiano](docs/i18n/README.it.md)</span>
- <span lang="pl">[Polski](docs/i18n/README.pl.md)</span>
- <span lang="ar" dir="rtl">[العربية](docs/i18n/README.ar.md)</span>
- <span lang="ca">[Català](docs/i18n/README.ca.md)</span>

</details>

## Start here

You need Rust stable and Node.js 20 or newer. You do not need provider credentials or `npm install` to run the local demo or studies.

```bash
cargo build
cargo run
```

The demo creates a sample run, processes it with a generated local provider response, and prints its status, events, and result. It does not contact an external model provider.

To run the offline strategy studies:

```bash
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

These commands produce synthetic research reports, not production measurements. The [Getting Started guide](docs/GETTING_STARTED.md) walks through the results.

## The question in plain language

Inference requests use provider capacity. If a safe, identical request has already completed, GALXAI models reusing that result instead of making another provider call. If identical requests arrive at the same time, single-flight models letting them share one in-progress request.

The research asks whether this avoided work can help a shared, constrained provider complete more distinct requests without adding too much latency, failure risk, or infrastructure cost.

### Strategies compared

- **Direct:** Send every request through the provider path. It is the baseline and can be best for cold, changing, side-effecting, or unsafe-to-reuse work.
- **JoyRide:** Reuse a completed result when the request identity, tenant, side-effect rules, and freshness conditions allow it.
- **Single-flight:** Share one in-progress request among concurrent identical misses. It does not help a repeat that arrives after the first request has completed.
- **JoyRide + single-flight:** Combine completed-result reuse with concurrent duplicate consolidation.
- **Full GALX:** Enable the full modeled mechanism set; extra mechanisms can cost more than they save.
- **Selective GALX:** Apply a study policy to eligible work and send other requests Direct. The Commission 12 and 13 policies are separate offline rules, not live adaptive routing.

See [KB-06: Execution Strategies and Candidate Study](docs/knowledgebase/06-execution-strategies-and-candidate-study.md) for policy details.

## What the evidence shows

### A conditional capacity result

In one matched seed-42 synthetic Commission 13 case, 40 repeated target requests and 40 cold-unique requests shared a modeled provider bottleneck:

- **Direct:** 8 of 40 target requests and 7 of 40 competitors completed; 15 of 80 completed overall.
- **Selective GALX:** 40 of 40 targets and 39 of 40 competitors completed; 79 of 80 completed overall. Modeled GALX charge: **$0.003080**.
- **Full GALX:** the same 79 of 80 completed; modeled GALX charge: **$0.006160**.

The selective policy sent cold-unique competitors Direct. Their completions rose from **7 to 39** while repeated target work used result reuse. Full GALX matched Selective’s completions in this case at twice the modeled GALX charge.

The run **failed its service gates**: p95 latency was 5,110 ms against a 3,000 ms limit, the failure/deadline rate was 1.25% against a 1% limit, and provider utilization was 93.96% against an 85% ceiling. This is modeled capacity reassignment, not measured provider capacity or production throughput. Commission 13 reports **$0 realized savings**.

### A counterexample for Direct bypass

In a separate matched Commission 7 high-churn case, Full GALX cost 302,512 modeled units, compared with 301,196 for Direct. Direct cost 1,316 units (0.4%) less. In Commission 13's 175-point sweep, Direct passed 69 all-gate points; Selective passed 61 and Full passed 44. The results are workload-dependent, not a universal performance or savings claim.

Read the [Commission 15 claim validation](docs/COMMISSION-15-FINAL-CLAIM-VALIDATION.md) and [Commission 15C evidence review](docs/COMMISSION-15C-DECK-FINDINGS-REVIEW.md) for methods, caveats, and source records.

## What is implemented

- A local Rust model of tenant, shard, pool, run, queue, event, and result flows.
- An Axum HTTP router and event delivery that run in the local process.
- In-process ledger, queue, stream hub, and artifact-store models.
- Generated provider responses and injectable faults; no live provider HTTP calls.
- Deterministic and synthetic studies for reuse, workload selection, capacity, and modeled cost.

The names D1, R2, Durable Object, and provider shard describe modeled roles and intended adapter boundaries. The repository does **not** contain deployed Cloudflare adapters, distributed persistence, live credentials, or production security certification. See [System Architecture and Current Implementation Boundary](docs/knowledgebase/01-system-architecture.md).

## Architecture at a glance

Source ownership follows the five-zone map in `stability.config.json` and `spider.spec.json`:

- **DOMAIN** — `src/domain/`, `spec/`: pure entities, policies, lifecycle rules, interfaces, and constraints.
- **CORE** — `src/core/`, `src/execution.rs`, `src/federation.rs`, `workflows/`: execution, routing, reuse, and study orchestration.
- **INFRASTRUCTURE** — `src/crypto.rs`, `src/ledger.rs`, `src/providers.rs`, `src/storage.rs`: in-process adapters.
- **PLUMBING** — `src/plumbing/`: stateless primitives and architecture checks.
- **UI** — `src/ui/`, `src/api.rs`, `src/main.rs`, `tests/`, `bin/`: CLI, HTTP routes, acceptance coverage, and repository tools.

The dependency direction is `UI → CORE → DOMAIN`; infrastructure implements domain-owned contracts, and plumbing is a leaf layer. See [AGENTS.md](AGENTS.md), the [Constitution](docs/CONSTITUTION.md), and the [Project Map](docs/PROJECT_MAP.md) for the full rules.

## Verify the workspace

```bash
npm run verify
```

This runs formatting, Rust tests, Clippy, the strict Joyzoning audit, documentation checks, and the portable Trinity self-test. For documentation-only changes, run:

```bash
npm run docs:check
node bin/joy-check.mjs . --theme strict
```

## Documentation and project guides

- [Getting Started](docs/GETTING_STARTED.md) — build, demo, studies, and first change.
- [Documentation Portal](docs/README.md) — architecture, APIs, operations, decisions, and research records.
- [Project Map](docs/PROJECT_MAP.md) — source paths and zone ownership.
- [KB-06](docs/knowledgebase/06-execution-strategies-and-candidate-study.md) — strategy implementations and study interpretation.
- [ADR-0007](docs/adr/ADR-0007-selective-execution-with-direct-bypass.md) — why Direct bypass remains part of the design.
- [Contributing](CONTRIBUTING.md) and [Code-to-Doc Map](docs/CODE_TO_DOC_MAP.md) — change and documentation workflow.
