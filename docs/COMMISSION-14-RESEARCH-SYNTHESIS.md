<!-- [LAYER: UI] -->
# Commission 14 Research Synthesis

## Executive finding

The strongest evidence supports **selective JoyRide reuse for stable, read-only, repeatable requests with bounded freshness**, adding **single-flight when identical requests arrive concurrently**. Keep direct execution for cold, high-churn, side-effecting, unsafe, or unvalidated work. This is a research recommendation, not production authorization.

The deterministic studies show that the mechanisms can prevent repeated provider work and can make some provider capacity available to competing requests. Commission 13's provider-limited repetitive-versus-cold case completed 32 additional cold-unique competing requests. The same case missed the predeclared latency gate. No production deployment, calibrated capacity multiplier, infrastructure reduction, or invoice reduction has been demonstrated. The verdict is **Not Yet Demonstrated**.

## Evidence boundary and source precedence

The workspace contains primary Commission 3–13 reports and artifacts. No Commission 1 or Commission 2 source file or benchmark artifact is present, so this synthesis does not infer their findings. All quantitative results below are synthetic unless explicitly described otherwise. No production telemetry or invoice data was supplied.

For Commission 13, the machine-readable [results ledger](COMMISSION-13-RESULTS.json) is used for exact run values. Its repetitive-versus-cold row records 80,595.4 slot-ms released and 68,666.4 slot-ms consumed by additional competing work. The prose [research findings](COMMISSION-13-RESEARCH-FINDINGS.md) and the Commission 14 brief state 80,251 and 68,568. The saved result artifact does not reconcile to those prose values, and no run identifier ties the prose pair to a separate result file. The presentation preserves both sets with their source labels and does not combine them. See the [discrepancy appendix](COMMISSION-14-LEDGER-DISCREPANCY.md).

## Smallest defensible set of findings

### 1. Mechanism efficacy

- **JoyRide** prevents provider work when a result has a valid reusable identity and remains within freshness limits. High-reuse simulations show large savings; cold and high-churn runs show flat or negative value. Sources: Commission 7 research findings; Commission 9 research findings; Commission 12 representative replay.
- **Single-flight** consolidates concurrent identical misses. Commission 4–6 correctness work addresses atomic admission, leader failure, waiter timeouts, and tenant isolation. Commission 12's concurrent duplicate replay reduced 100 logical provider submissions to five optimized submissions in the configured run.
- **JoyRide plus single-flight** covers both completed-result reuse and simultaneous misses. It is the smallest general candidate when both patterns appear. Commission 13's sequential repetitive case shows no provider-capacity increment from adding single-flight to JoyRide; Commission 11 and 12 show value under concurrent duplicates.
- **BroccoliDB / buffered writes** can reduce or coalesce database operations in simulations. Commission 11 found little bill impact under provisioned capacity and minimum charges. Commission 12 did not clear the optional mechanism's incremental threshold with its durability requirement. Keep it independent from the provider-reuse decision.
- **CAS** can avoid duplicate immutable object uploads, while adding hashing, reference, and storage work. Its value depends on duplicate object prevalence and storage economics. The available studies do not show a generally positive production bill effect.
- **Full GALX** does not win every workload. Added mechanisms create CPU, memory, storage, and coordination costs. Commissions 8–13 repeatedly show direct execution or a smaller composition winning selected cases.
- **Selective composition** is the strongest general policy hypothesis because it can keep direct behavior for unsuitable work. It is not a proven optimal policy: adaptive/predictive selection sometimes adds cost or trails a static mapping. Commission 8's oracle is a future-information upper bound, not an implementable result.

### 2. Workload suitability

| Workload | Research recommendation | Evidence and boundary |
| --- | --- | --- |
| Stable, repetitive, read-only, bounded freshness | JoyRide; add single-flight for concurrent misses | Strongest cross-commission provider reuse evidence, still synthetic |
| Concurrent duplicate requests | Single-flight or the pair | Correctness tests and matched replay; provider behavior remains simulated |
| Zipfian or high-reuse populations | Selective optimization | Positive in matched studies; gains depend on skew and identity reuse |
| Cold unique requests | Direct | Cache and coordination overhead can exceed avoided work |
| High churn | Direct | No useful reuse in measured samples; negative or flat results |
| Large payloads | Require workload-specific evidence | Payload and cache-path overhead can erase reuse gains |
| Adversarial, unsafe freshness, or side effects | Direct bypass | Reuse must fail closed; side-effecting calls are excluded unless separately proven safe |
| Database-heavy traffic | Evaluate buffering/persistence independently | Operation reduction is not proof of lower provisioned spend; durability gate remains open |
| CPU, network, memory, or storage constrained | Optimize the active resource | Provider work reduction does not imply application throughput improvement |

### 3. Mechanism overlap and adaptive selection

Commission 10's repetitive matched study attributes some avoided calls to both JoyRide and single-flight; it explicitly avoids adding standalone savings as if they were independent. Commission 11 identifies 15 request IDs avoided by both mechanisms in a different run. Commission 13's sequential repetitive pair matches JoyRide's provider results, while its concurrent hot-key population is where single-flight has a distinct role. The minimum effective set is therefore workload-dependent.

Static workload maps often beat adaptive or predictive policies by small amounts because decision costs and noisy short windows matter. Adaptive selection remains attractive as a safety and bypass policy, especially for cold and high-churn requests, but its economic superiority is not established.

### 4. Capacity liberation demonstration

Commission 13 compares 40 repetitive target requests plus 40 cold-unique competing requests in a synthetic provider-limited profile:

| Ledger measure | Direct | JoyRide and pair | Interpretation |
| --- | ---: | ---: | --- |
| Logical requests received | 80 | 80 | 40 target plus 40 competing |
| Initial provider requests | 80 | 63 | 17 initial dispatches prevented |
| Provider attempts started | 71 | 68 | Net attempt count is only 3 lower because retries vary |
| Redundant provider slot-time | 134,269 ms | 17,271 ms | Provider slot-time attributed to redundant execution |
| Target completions | 8 | 40 | Reuse lifts target completions within the model |
| Competing completions | 7 | 39 | 32 additional cold-unique requests complete |
| Total successful logical completions | 15 | 79 | Failed/deadline requests fall from 65 to 1 |
| Request p95 | 6,000 ms | 5,111 ms | Still above the 3,000 ms gate |

The machine ledger reports 80,595.4 slot-ms released and 68,666.4 slot-ms consumed by additional useful work. The remainder by subtraction is 11,929.0 slot-ms. This is a modeled attribution, not an observed provider reservation. Provider retry/backoff still creates attempts; those are consumed work, not eliminated work. The pair adds 14.4 CPU-ms of lookup work and 29,491,200,000 byte-ms of modeled cache-memory time in this run. Provider-slot-time overhead is recorded as zero in that resource ledger.

Operations are classified as follows: reusable provider calls are **eliminated**; concurrent misses are **consolidated** by single-flight; retry/backoff work is **deferred and retried**, not eliminated; capacity allocated to 32 more competing requests is **reassigned**; provider retries remain **duplicated attempts** in the service ledger; cache lookup and retained entries are **optimization overhead**. The exact per-attempt causal identity between direct and optimized counterfactuals is not fully paired, so the provider-attempt difference should not be treated as 17 individually matched attempt IDs.

### 5. Capacity boundary

Commission 13 includes 1,050 saturation points across seven synthetic capacity profiles, five workload families, six configurations, and five offered rates. The acceptance gates were p95 ≤ 3,000 ms, error rate ≤ 1%, and resource utilization ≤ 85%; 341 of 1,050 points pass all three.

For the provider-limited repetitive profile, the profile-derived useful-rate estimate is 2.35 RPS for direct and up to 7.44 RPS for JoyRide plus single-flight. These are arithmetic estimates from configured resource capacities, not observed maximum sustainable throughput. The discrete rate sweep is noisy: the pair passes the gates at one of five offered loads for this curve, while direct passes none. Across all profiles and workloads, direct passes 69 of its 175 points, the pair 57, selective 61, and full GALX 44. Optimized execution is not a universal winner.

CPU, database, network, memory, and storage each become the limiting resource in their corresponding profiles. Provider work reduction can expose one of those other limits without increasing application throughput. Useful capacity exists only when the released resource matches a real workload and the rest of the system can serve it.

### 6. Economics

The retained hypothetical envelope is $100,000: $50,000 database and $50,000 other infrastructure. The proposed maximum addressable database amount is 45% of database spend, or $22,500. Separate unresolved waste outside that coverage is 8–15% of original database spend, or $4,000–$7,500. These are hypotheses, not measured savings.

Commissions 11–13 show why modeled economics move with cost assumptions. Commission 11's provider-heavy hybrid profile projected roughly $36,997 monthly net savings from a synthetic scale-up. Commission 12 used published usage prices and configured monthly volumes and reported selected modeled gains of roughly $81–$2,580. Commission 13 keeps provider charges, reassigned capacity value, and modeled expansion deferral in separate ledgers. None is an invoice result. Fixed provisioned capacity, minimum charges, thresholds, and GALX overhead can prevent operation reductions from becoming a cash reduction. **Realized production savings: $0.**

### 7. Evidence scorecard

| Claim | Classification | Limit |
| --- | --- | --- |
| Redundant execution elimination | Demonstrated in matched synthetic comparison | Workload and identity dependent |
| Provider capacity liberation | Demonstrated through causal ledger attribution | Deterministic provider model, not an observed quota |
| Reassignment to useful competing work | Demonstrated in deterministic simulation | One modeled profile adds 32 completions; not a production rate |
| Throughput improvement | Contradicted or workload-dependent | Profile-derived estimates; other resources can bind |
| Workload-aware selection | Demonstrated in matched synthetic comparison | Selector costs and policy stability remain open |
| Database operation reduction | Demonstrated in synthetic simulation | Provisioned spend impact and durable persistence not established |
| Correctness and durability | Demonstrated for bounded cases; durability incomplete for optional stores | Native correctness tests do not prove distributed production durability |
| Production scalability | Not demonstrated | No staging, shadow, or canary observation |
| Infrastructure expansion avoidance | Modeled but not empirically calibrated | Capacity units are not real machines or reservations |
| Invoice reduction | Not demonstrated | No measured invoice reduction; $0 realized |

## Final verdict

**Not Yet Demonstrated.** The mechanism evidence is strong enough to justify a narrow, measured pilot hypothesis for stable, read-only, high-reuse work with bounded freshness and explicit direct bypass. The current studies do not authorize deployment or support a universal throughput or savings claim. The best general policy is selective composition. The minimum useful mechanism is JoyRide for repeat reads, adding single-flight when identical misses overlap. BroccoliDB, CAS, and full composition require separate workload and durability evidence.

## Evidence map

| Research question | Commission sources |
| --- | --- |
| Architecture, identity, isolation, failure handling | Commissions 3–6 reports and acceptance tests; `src/core/joyride/` |
| Reuse economics and negative workload results | [Commission 7](COMMISSION-7-RESEARCH-FINDINGS.md), [Commission 8](COMMISSION-8-RESEARCH-FINDINGS.md), [Commission 9](COMMISSION-9-RESEARCH-FINDINGS.md), [Commission 10](COMMISSION-10-RESEARCH-FINDINGS.md) |
| Provider and database economic sensitivity | [Commission 11](COMMISSION-11-RESULTS.json), [attribution](COMMISSION-11-ECONOMIC-ATTRIBUTION.md) |
| Matched selection and correctness limits | [Commission 12 results](COMMISSION-12-RESULTS.json), [minimum candidate](COMMISSION-12-THE-ZENITH-REPORT.md), [durability validation](COMMISSION-12-DURABILITY-CONCURRENCY-VALIDATION.md) |
| Capacity, competition, saturation, and expansion model | [Commission 13 results](COMMISSION-13-RESULTS.json), [saturation curves](COMMISSION-13-SATURATION-CURVES.json), [provider trace](COMMISSION-13-EXECUTION-TRACE.json) |

## Future validation

Run a consented, representative replay with production-safe identity and freshness rules. Measure cache and single-flight hit rates, provider attempts and retries, per-resource utilization, p50/p95/p99 latency, fairness, memory-time, and bypass behavior. Validate optional shared-state durability and tenant isolation under restart and concurrent failure. Compare against real provider capacity limits, cloud configuration thresholds, GALX operating cost, and reconciled invoices. Advance only if the candidate preserves correctness and freshness while reducing the resource or spend line that actually constrains the service.
