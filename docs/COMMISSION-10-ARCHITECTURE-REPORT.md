<!-- [LAYER: UI] -->
# Commission 10 Architecture and Implementation Report

## Scope

Commission 10 adds deterministic workload-aware composition research to the
local synthetic infrastructure laboratory. It compares standalone mechanisms,
fixed combinations, the existing adaptive policy, a static workload profile,
two adaptive composition policies, and an oracle reference. It also adds
transition, tenant-admission, cost-sensitivity, and mechanism-correctness
experiments.

All results are synthetic accounting units. The implementation makes no live
provider, database, or object-storage calls.

## Code map

| Area | Implementation |
| --- | --- |
| Composition contracts and decision records | `src/domain/composition/` |
| Mechanism configuration and pair/triple attribution | `src/domain/simulation/mod.rs`, `src/core/simulation/mechanism_attribution.rs` |
| A–J composition matrix, transitions, and tenant studies | `src/core/simulation/composition_study.rs` |
| Window evidence, scoring, overhead, and transition metrics | `src/core/simulation/composition_policy.rs` |
| BroccoliDB replay and CAS retrieval/GC traces | `src/core/simulation/correctness.rs`, `src/core/simulation/cas_sim.rs` |
| Deterministic transition workloads | `src/core/simulation/workload_transition.rs` |
| JSON and console entrypoints | `src/ui/simulation_cli.rs`, `src/ui/simulation_cli_helpers.rs`, `bin/joy-sim.mjs` |

The composition implementation is split into two focused modules; both remain
below the repository's 800-line module cap.

## Composition strategies

The fixed comparison includes Direct, JoyRide, Single-flight, BroccoliDB,
CAS, all six mechanism pairs, JoyRide + Single-flight + BroccoliDB, Full GALX,
Existing Adaptive, and Oracle. Oracle is future-informed and is an evaluation
bound only. The six measured pairs are:

- JoyRide + Single-flight
- JoyRide + BroccoliDB
- JoyRide + CAS
- Single-flight + BroccoliDB
- Single-flight + CAS
- BroccoliDB + CAS

The selected three-way composition is JoyRide + Single-flight + BroccoliDB.
Full GALX adds CAS to that set. The supported composition configurations are
explicit in `ExecutionStrategy`; the controller only considers implementable
configurations and retains Direct as its zero-value fallback.

`StaticBestConfiguration` uses the workload-to-strategy mapping established
from Commission 9. The mapping is chosen before the current request sequence
and does not use its future requests. It is deliberately a prior-profile
baseline, not a per-cost-profile oracle.

## Adaptive decision flow

The controller observes windows of 20 requests by default. Its evidence record
contains request count, key reuse, duplicate overlap, payload reuse, hot-key
share, tenant concentration, mean payload size, volatility, memory pressure,
and queue depth. It estimates mechanism value using the configured synthetic
cost model and rejects buffered or single-flight configurations when their
observed pressure exceeds the current guardrails. When no implementable
configuration has positive estimated value, it selects Direct.

`AdaptiveComposition` starts with a bounded JoyRide + Single-flight probe.
`DirectFirstAdaptive` starts with Direct and then uses the preceding
observation window. Neither selection path uses the next window's request
features. Each decision record includes the chosen strategy and mechanisms,
the preceding evidence, estimated benefit, measured segment benefit, a plain
explanation, and decision cost.

Decision overhead is added to the selected segment's synthetic cost. In the
Balanced A–J matrix (100 requests, five 20-request windows), the adaptive
composition decisions cost 2.376 units per workload. The direct-first policy
costs 1.836 units because its initial direct cold-start window skips one
decision. Those amounts are small next to provider costs in repetitive traffic,
but they matter when the workload offers little reuse.

The score is a simple mechanism-level estimate, not a calibrated predictor.
Measured actual benefit comes from replaying the same request segment through
the selected configuration and Direct. Expected and actual benefit are kept
separate in the JSON record.

## Fairness and state boundaries

Every candidate receives the same logical requests, seed, cost model, and
resource limits. For adaptive comparison, each 20-request segment is replayed
from a fresh simulator state so the study can measure its candidates against
the same segment. This resets cache, buffering, CAS, and in-flight state at
window boundaries. The reported adaptive total is therefore a sequence of
matched segment replays, not one uninterrupted stateful production execution.
This makes the controller's startup and window costs visible, but does not
measure cache warmth carried between live windows.

The transition experiments apply the same segmentation to the full two-phase
request stream. Detection uses a 0.25 evidence-distance threshold. Adaptation
delay reports the first post-transition segment where the selected strategy
matches that segment's measured best implementable strategy. That best
strategy is an evaluator reference; the controller itself does not see it.

## Tenant models

The tenant study compares three models:

1. One global adaptive composition controller.
2. One shared simulator and resource manager with tenant-key isolation and a
   preconfigured strategy per tenant profile (Direct for high churn and the
   Commission 9 repetitive profile for the repetitive tenant).
3. Independent per-tenant Direct-First Adaptive runs with divided memory and
   concurrency limits, including their decision bookkeeping.

The shared admission experiment exercises tenant-specific JoyRide,
Single-flight, buffering, and CAS gates within one engine, cache, coordinator,
and resource manager. Its profile mapping is known before execution and has no
runtime inference cost. The independent runs do online evidence-driven
selection, but have separate mechanism state. The report makes these distinct
trade-offs visible rather than treating them as the same policy.

The shared run uses a global resource limit; the independent runs divide the
default memory and concurrency budgets between tenants. The latter cannot
reproduce cross-tenant contention under shared quotas. Neither comparison
models real scheduling or production tenant fairness.

## Correctness coverage

The BroccoliDB trace exercises the actual synthetic buffer for read-through
and write coalescing, plus a deterministic journal/recovery harness for flush
ordering, crash exposure, replay, duplicate flush prevention, and atomic
pre-commit failure. The journal harness is not a disk or database integration.

The CAS trace checks tenant-scoped retrieval, SHA-256 integrity detection,
reference updates, orphan retrieval before collection, successful GC, and
atomic behavior under an injected pre-commit failure. Reference updates are a
deterministic serialized interleaving, not a native concurrent stress test.

These checks are reported separately from cost outcomes. The correctness suite
must pass before interpreting a mechanism as an acceptable optimization.

## Reproduction and verification

See [the operator runbook](COMMISSION-10-OPERATOR-RUNBOOK.md) for the exact
commands used to generate the A–J matrix, ten transitions, tenant comparisons,
correctness report, pair interactions, and sensitivity runs. JSON output is
available for every study. The measured summary is in
[Commission 10 Research Findings](COMMISSION-10-RESEARCH-FINDINGS.md).

The implementation was checked with `cargo check`, `cargo fmt`, targeted
Commission 10 acceptance cases, and the repository verification pipeline.
The compact machine-readable export is
[Commission 10 Results](COMMISSION-10-RESULTS.json).
