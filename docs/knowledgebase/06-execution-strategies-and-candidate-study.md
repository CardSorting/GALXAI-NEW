<!-- [LAYER: UI] -->
# KB-06: Execution Strategies and Candidate Study

This article links the strategy implementations to the findings in Commissions 7–15. The Rust code includes an in-process execution demo and deterministic study harnesses. It does not include deployed Cloudflare adapters or live-provider benchmark evidence; the Commission 12–13 capacity results are synthetic model outputs.

## Strategy implementations

`ExecutionStrategy` in [`src/domain/simulation/mod.rs`](../../src/domain/simulation/mod.rs) defines the mechanisms used by the simulation engine:

| Strategy | Implemented behavior in the study engine | Best-supported use case | Observed boundary |
|---|---|---|---|
| `DirectExecution` | Makes each logical request follow the provider path without GALX reuse mechanisms | Cold, high-churn, side-effecting, or unsafe-to-reuse requests | Can win when there is little reusable work or optimization overhead dominates |
| `JoyRideOnly` | Reuses completed results when the execution identity and safety rules permit | Stable, repeatable, read-only requests with bounded freshness | Reuse falls as identity churn rises; a hit is not valid if identity, freshness, tenant, or side-effect conditions differ |
| `SingleFlightOnly` | Coalesces concurrent identical misses while a leader request is in flight | Overlapping requests with identical safe identities | Serial repeats do not benefit from in-flight coalescing |
| `JoyRideSingleFlightOnly` | Combines completed-result reuse with concurrent miss coalescing | Workloads containing both serial repeats and concurrent duplicates | Commission 13's sequential repetitive target gains no extra provider reduction from single-flight over JoyRide alone |
| `FullGalx` | Enables the modeled full mechanism set, including optional write/storage mechanisms | Comparison baseline for mechanism ablations | Added memory, CPU, storage, and coordination cost can make it worse than Direct or a smaller composition |
| Selective candidate | Applies a workload-family bypass in the Commission 13 study; Commission 12 has a separate request-mix selector | Research comparison of direct bypass plus the JoyRide/single-flight pair | Selection is a study heuristic, not a production adaptive controller |

BroccoliDB/buffered writes and content-addressable storage are separate mechanisms. Their operation reduction does not establish lower billed spend or production durability. Commission 12 excludes them from the minimum candidate until their incremental value and persistence behavior clear separate gates.

## Commission 12 candidate selector

The selector in [`production_candidate/runner.rs`](../../src/core/simulation/production_candidate/runner.rs) operates over the supplied synthetic or normalized replay request set:

1. It counts only requests not marked side-effecting as cache-safe candidates.
2. It groups those requests by `(tenant_id, execution_identity)` and counts repeated identities after the first occurrence.
3. It enables the JoyRide/single-flight pair only when repeated safe requests are at least **5%** of all requests and cache-safe requests are at least **20%**. Otherwise it selects Direct.
4. Side-effecting requests are recorded as direct bypasses. For normalized replay, an input is reusable only when it is marked cache-safe, is not side-effecting, and its freshness class is `immutable`, `versioned`, or starts with `bounded_`; unknown freshness fails closed.
5. It evaluates the direct, JoyRide, single-flight, pair, Full GALX, and selective candidates against predeclared cost, latency, retry, memory, CPU, and optional-mechanism gates. If no candidate satisfies the gates, Direct is selected. Full GALX remains a reference candidate and its optional-mechanism durability gate is not waived.

These thresholds and gates are encoded study assumptions. They are not calibrated service policy, and the request mix is generated or normalized for offline comparison. The selector does not inspect production telemetry or dynamically route live API traffic.

The Commission 13 capacity study implements a distinct coarse policy in [`capacity_study/runner.rs`](../../src/core/simulation/capacity_study/runner.rs). For the selective candidate, constant-demand comparisons run the repetitive/target population through the pair when its workload family is eligible, while the competing/background population is run Direct. The target itself bypasses to Direct for `UniformRandom`, `HighChurn`, `LargePayload`, and `Adversarial` families; other target families run the pair. In increasing-demand studies, `strategy_for` applies that workload-family rule to the workload under test. This is a scenario-label rule, not the Commission 12 request-mix threshold selector and not per-request online inference.

## What the studies found

### Reuse and in-flight consolidation are different

JoyRide prevents provider work for a valid completed-result repeat. Single-flight prevents duplicate work when identical misses overlap before a result exists. Commission 7 and Commission 12 provide separate examples of those mechanisms. In Commission 13's sequential repetitive-versus-cold-unique row, JoyRide alone and the pair have the same provider-attempt and completion results; this row demonstrates completed-result reuse, not additional single-flight benefit. See [Commission 15C's evidence review](../COMMISSION-15C-DECK-FINDINGS-REVIEW.md).

### Capacity reassignment is a matched synthetic finding

Commission 13's seed-42 `provider_limited` comparison includes 40 repetitive target requests and 40 cold-unique competitors:

| Configuration | Target completed | Cold competitors completed | Total completed | Provider attempts started | p95 |
|---|---:|---:|---:|---:|---:|
| Direct | 8/40 | 7/40 | 15/80 | 71 | 6,000 ms |
| Selective GALX | 40/40 | 39/40 | 79/80 | 68 | 5,110 ms |
| Full GALX | 40/40 | 39/40 | 79/80 | 68 | 5,142 ms |

The cold-unique population is explicitly Direct in the Commission 13 selective candidate; it receives no result reuse. Its completions rise from 7 to 39 while the repetitive target uses the JoyRide/single-flight pair on the same modeled, shared provider bottleneck. Selective and Full both complete 79 requests, while their modeled GALX charge is $0.003080 and $0.006160 respectively. This is a modeled cross-population capacity-reassignment result; it is not evidence of a real provider reservation or production throughput.

Selective did not pass the predeclared acceptance gates in this row: p95 was above the 3,000 ms limit, the failure-or-deadline rate was 1/80 (1.25%, above the 1% limit), and provider utilization was 93.96% (above the 85% ceiling). The run therefore shows additional successful completions in the simulation, but not accepted service under all gates.

### The result is conditional; Direct remains a valid outcome

In Commission 13's 175-point sweep per configuration, Direct passed 69 all-gate points, Selective 61, JoyRide plus single-flight 57, and Full GALX 44. Selective led the optimized configurations, but Direct passed more points overall. The constant-demand comparison also has Selective below Full on some workloads, including 62 vs. 65 completions for `bursty_vs_mixed` and 59 vs. 70 for `large_payload_vs_mixed`. Do not generalize the central matched row into a universal Selective win or a fixed “less than 5%” trade-off.

Commission 13's capacity output has two unresolved provenance limits: its metadata says a 60-second observation window, while the matched schedule plus request deadline yields an 85-second accounting horizon; and the prose release/reassignment values (80,251 / 68,568 slot-ms) differ from the saved JSON ledger (80,595.4 / 68,666.4 slot-ms). Both pairs remain attributed to their sources in [Commission 14's discrepancy record](../COMMISSION-14-LEDGER-DISCREPANCY.md); do not combine them.

## Evidence and implementation boundary

The built [17-slide Commission 15 deck](../../deliverables/THE-ZENITH-Selective-Capacity-Report.pptx) and its local build artifacts under `.commission15-build/` present the findings; the reproducible text and machine-readable evidence remains in the Commission 12–14 reports, profiles, results, traces, evaluator, and this repository's study code. Local build files are outputs, not source-of-truth inputs.

All capacity and economic values here are simulated, estimated, or assumed. Commission 13 reports **$0 realized savings**. The studies do not establish production SLO success, live-provider capacity release, invoice reduction, or persistence across process or infrastructure failure. See [final claim validation](../COMMISSION-15-FINAL-CLAIM-VALIDATION.md), [Commission 14 synthesis](../COMMISSION-14-RESEARCH-SYNTHESIS.md), and [ADR-0007](../adr/ADR-0007-selective-execution-with-direct-bypass.md).

## Reproduce the study harnesses

```bash
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

These commands run local deterministic/synthetic studies. They do not contact external providers or deploy a service.
