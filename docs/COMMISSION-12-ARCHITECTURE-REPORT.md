<!-- [LAYER: UI] -->
# Commission 12 Architecture Report

## Candidate boundary

Commission 12 adds an offline research harness in `src/core/simulation/production_candidate/`. It reuses the existing JoyRide and single-flight simulator paths, then feeds each provider attempt into a separate deterministic queue model. No production request path, credentials, provider adapter, D1 account, or R2 account is changed.

The primary candidate is JoyRide plus single-flight, guarded by tenant-scoped request identity, read-only and repeatable semantics, bounded freshness, and explicit direct bypass. Full GALX remains a comparison row. BroccoliDB and CAS stay independent options and are excluded from the minimum candidate unless their incremental net value clears the predeclared $25/month hurdle and their production durability gate passes.

| Configuration | Included mechanisms |
| --- | --- |
| A | Direct execution |
| B | JoyRide only |
| C | Single-flight only |
| D | JoyRide plus single-flight |
| E | Full GALX reference |
| F | Workload-aware selection with direct bypass |

## Predeclared acceptance gates

The runner records its thresholds before producing results: no more than 5% p95 regression, retry amplification at or below 5%, peak memory below 64 MiB per worker, GALX CPU below 250 microseconds per request, and nonnegative modeled net savings at the configured million-request month. Optional mechanisms need at least $25 additional modeled monthly savings and a production durability pass. The current code does not pass that durability gate.

## Execution path

1. Generate matched workload requests or load normalized replay metadata.
2. Run A–E through the existing event simulator with identical requests.
3. Select F from the measured safe reuse share and side-effect fraction; unsupported workloads route to direct execution.
4. Convert provider-attempt events into a shared FIFO provider queue across tenant pseudonyms.
5. Apply sourced token prices, D1 row prices, R2 operation prices, and explicit GALX/network assumptions.
6. Report logical operations, provider requests actually started in the model, cancellations, retries, cost, and trace events separately.

The provider simulator is deterministic and uses configured capacity, rate, latency, throttling, timeout, and retry distributions. It is not a cloud emulator or an observation of an external provider.

## Code and artifacts

- Domain configuration and normalized metadata: `src/domain/commission12.rs`.
- Candidate runner, provider queue, and cost reconstruction: `src/core/simulation/production_candidate/`.
- CLI: `--commission12-study`, `--commission12-profile`, and `--commission12-replay`.
- Reproducible profile and benchmark: `docs/COMMISSION-12-PROFILE.json`, `bin/commission12-benchmark.sh`.
- Machine output: `docs/COMMISSION-12-RESULTS.json` and `docs/COMMISSION-12-EXECUTION-TRACE.json`.

The public application composition and existing provider/storage implementations remain intact. No production deployment or live integration was performed.
