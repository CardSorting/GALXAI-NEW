<!-- [LAYER: UI] -->
# Getting Started and Developer Guide

GALXAI explores a specific systems question: can safe reuse of repeated inference work free a constrained provider to complete more distinct requests, and when should requests bypass that optimization and run Direct?

The evidence is mixed by design. One synthetic Commission 13 case moves cold-unique competitor completions from 7 to 39, while Selective and Full GALX both complete 79 of 80 requests; Selective has half the modeled GALX charge in that row. The run misses its service gates, other workloads favor Direct or Full GALX, and a separate Commission 7 high-churn case makes Full GALX more costly than Direct. These findings motivate further measurement; they do not establish production capacity or savings.

## Get running

Follow the canonical [Getting Started guide](../GETTING_STARTED.md) to build the workspace, run the local demonstration, execute both strategy studies, and check the results. The short version is:

```bash
cargo build
cargo run
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

The demo uses generated provider responses. Ledger, queue, streaming, and artifact objects are in memory. The study commands use synthetic or normalized inputs; they do not call live providers.

## Find your way around

| Goal | Start here |
|---|---|
| Understand what is actually implemented | [System architecture](../knowledgebase/01-system-architecture.md) |
| Locate a module and its architectural zone | [Project Map](../PROJECT_MAP.md) |
| Understand Direct, JoyRide, single-flight, Full, and Selective | [Execution strategy study](../knowledgebase/06-execution-strategies-and-candidate-study.md) |
| Review evidence, caveats, and counterexamples | [Commission 15 claim validation](../COMMISSION-15-FINAL-CLAIM-VALIDATION.md) |
| Understand the direct-bypass decision | [ADR-0007](../adr/ADR-0007-selective-execution-with-direct-bypass.md) |
| Find documentation affected by a code change | [Code-to-Doc Map](../CODE_TO_DOC_MAP.md) |

## Make a change

1. Identify the file’s zone and owning contract in the [Project Map](../PROJECT_MAP.md).
2. Check the [Code-to-Doc Map](../CODE_TO_DOC_MAP.md) and relevant architecture or strategy reference.
3. Change the implementation, its tests, and the supporting documentation together.
4. Keep module boundaries and Markdown layer tags aligned with [Codebase Standards](../CODEBASE_STANDARDS.md).
5. Run `npm run verify` before submitting the change. For documentation-only changes, use `npm run docs:check`, `node bin/joy-check.mjs . --theme strict`, and `git diff --check`.

Read [Contributing](../../CONTRIBUTING.md) for the complete review workflow. Browse the [wiki home](Home.md) for federation, execution recovery, and workload-aware strategy explanations.
