<!-- [LAYER: UI] -->
# Commission 11 Research Findings

## Reconstructed Commission 10 Mixed workload

Seed 42, 100 generated Mixed requests, and the new default synthetic hybrid profile produce:

| Strategy | Modeled batch bill | Provider attempts | p95 simulator ticks |
|---|---:|---:|---:|
| Direct | 1.832033 | 100 | 152 |
| JoyRide only | 1.011484 | 54 | — |
| Single-flight only | 0.813470 | 43 | — |
| JoyRide + Single-flight | 0.507453 | 26 | — |
| BroccoliDB only | 1.839495 | 100 | — |
| CAS only | 1.839533 | 100 | — |
| Full GALX | 0.507441 | 26 | 47 |
| Existing adaptive | 0.507444 | 26 | — |

The table's batch bills are synthetic profile currency units. It supports the prior mechanism ordering for this Mixed seed: provider avoidance dominates. BroccoliDB reduces some read/write activity, but the modeled provisioned DB capacity and minimum charge remain; CAS adds hashing/reference/storage work without changing provider calls. Their measured batch bills are slightly above direct under the configured overhead.

## Interaction and static/adaptive behavior

In the repetitive population, JoyRide alone reduces calls 100→56, Single-flight 100→70, and their combination 100→44. The combination's 56 avoided calls are less than the sum of the standalone 44 and 30. Matched causal traces identify 15 exact request IDs that both standalone mechanisms avoid; the remaining difference reflects schedule changes in the combined replay and is not labeled as exact event overlap. Bills are 1.834563 direct, 1.050017 JoyRide, 1.302032 single-flight, and 0.834004 combined. Cache-first execution assigns each combined replay's avoided call to one mechanism.

The large-payload burst population does not reproduce synergistic improvement: Single-flight-only and JoyRide+Single-flight cost about 1.75435, while JoyRide-only costs 1.84435. Large ingress payload costs remain even when provider work is avoided; under this profile the additional cache path does not buy enough to offset its cost. The earlier Commission 10 synergy result is therefore condition-specific rather than stable across this upgraded population/profile.

Among the measured strategies, direct wins for cold-unique and write-heavy multi-tenant cohorts. Static Full GALX is best for repetitive, expensive/faulted, phase-transition, and seeded Mixed cohorts. Adaptive's batch cost tracks Full GALX closely in these samples; this is not evidence that policy adaptation is universally superior.

## Transition reconstruction

The report runs the Commission 10 abrupt repetitive-to-uniform transition through the existing composition harness. It includes 21 strategy/policy rows recalculated with the new bill translator. Adaptive-composition and direct-first rows report a 30-request adaptation delay; the static-best and existing-adaptive rows report 50 in this scenario. Their `commission10_*_units` fields are retained in the old cost model's synthetic units; they are not dollars or the new profile bill. The new `synthetic_bill` is calculated from each strategy's segment reports.

## Separation of evidence

- **Demonstrated in this simulator:** request/operation counts, deterministic costs under declared coefficients, cache/single-flight causal attribution, and standalone in-memory correctness checks.
- **Modeled projection:** resource bills, capacity saturation, $100k attribution, GALX overhead allocation, tenant contention surcharge, and profile sensitivity.
- **Assumptions:** all prices, one-million-request reference month, 100 ticks/second and one-millisecond CPU unit calibration, provider limits, and the hypothetical expenditure split.
- **Unresolved:** real billable savings, provider queue effects, production latency, database resizeability, tenant contention, durable recovery, and population prevalence.

The machine-readable evidence is [here](COMMISSION-11-RESULTS.json), with the event trace [here](COMMISSION-11-TRACE.json).
