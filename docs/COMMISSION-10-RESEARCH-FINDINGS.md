<!-- [LAYER: UI] -->
# Commission 10 Research Findings

## Method

The A–J, interaction, cost-profile, tenant, and correctness runs use seed `42`.
Composition and interaction matrices use 100 requests per workload. Adaptive
composition uses five 20-request windows. Each transition uses 200 requests,
split into 100 requests per phase, with 20-request evaluation windows. All
costs are synthetic units under the named local cost model; they are not cloud
bills or production savings.

## A–J composition comparison

“Net savings” is Direct cost minus policy cost. Positive values mean the policy
cost less than Direct. The static configuration is selected from the
Commission 9 workload map before the run. “Adaptive Δ static” is Adaptive
Composition cost minus Static Best cost; a negative value means the adaptive
run was cheaper.

| Workload | Static configuration | Static net savings | Adaptive net savings | Direct-first net savings | Adaptive Δ static |
| --- | --- | ---: | ---: | ---: | ---: |
| A — Uniform random | JoyRide | −14.7 | −7.3 | −1.8 | −7.5 |
| B — Highly repetitive | JoyRide + Single-flight + BroccoliDB | 852,964.2 | 852,931.9 | 682,368.2 | +32.4 |
| C — Zipfian | JoyRide + Single-flight + BroccoliDB | 401,313.0 | 401,306.9 | 311,012.0 | +6.1 |
| D — Bursty | Full GALX | 561,886.5 | 561,873.7 | 451,511.3 | +12.8 |
| E — Concurrent hot keys | JoyRide + Single-flight + BroccoliDB | 883,078.6 | 883,044.4 | 702,444.8 | +34.1 |
| F — Multi-tenant | JoyRide + Single-flight + BroccoliDB | 752,598.5 | 752,572.1 | 602,075.6 | +26.3 |
| G — Large payload | Full GALX | 136,351.1 | 136,330.9 | 107,042.6 | +20.2 |
| H — High churn | Direct | 0.0 | −9.1 | −1.8 | +9.1 |
| I — Mixed | Full GALX | 471,531.7 | 471,517.1 | 351,118.8 | +14.7 |
| J — Adversarial | Full GALX | 632,499.7 | 632,345.2 | 532,013.9 | +154.5 |

Under Balanced costs, Adaptive Composition beat the prior static mapping on
only A, by 7.5 units, while both policies were more expensive than Direct.
On the other nine workloads the static mapping was cheaper, by 6.1–154.5
units. Adaptive Composition still saved substantially against Direct on the
eight workloads with reusable or concurrent work. High churn correctly made
Direct the best fixed choice, although the initial bounded probe left a 9.1
unit loss. Direct-First also retained Direct as an available choice, but its
cold-start cost was large on repetitive and concurrent traffic.

This run does not show a material economic case for continuous runtime
selection over a prior workload profile. The small adaptive/static differences
are much smaller than the modeled provider savings; they do not establish that
the same ranking holds with persistent warm state.

## Pair and selected composition interactions

Each cell is the interaction residual in synthetic units: combined savings
minus the additive expectation from standalone savings. Positive values are
synergistic; negative values indicate overlap or interference. The final
column is the four-mechanism Full GALX residual. “Counterproductive” in the
JSON means the combined configuration costs more than Direct, regardless of
whether its interaction residual is near zero.

| Workload | JoyRide + SF | JoyRide + DB | JoyRide + CAS | SF + DB | SF + CAS | DB + CAS | JoyRide + SF + DB | Full GALX residual |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Uniform random | +0.1 | +1.0 | −19.9 | +0.0 | −0.0 | −0.0 | −0.0 | −18.8 |
| Highly repetitive | −662,203.6 | −498.8 | −1,535.5 | −675.3 | −1,715.0 | −0.0 | +517.6 | −664,794.7 |
| Zipfian | −321,066.2 | −191.8 | −1,176.4 | −246.0 | −837.6 | +0.0 | +220.0 | −322,659.9 |
| Bursty | −311,028.1 | −179.8 | −1,176.4 | −377.7 | −1,036.7 | +0.0 | +219.9 | −312,960.7 |
| Concurrent hot keys | −361,201.4 | −362.5 | −797.4 | −936.6 | −716.9 | +0.0 | +370.9 | −362,926.2 |
| Multi-tenant | −602,002.7 | −201.8 | −1,495.3 | −296.1 | −1,594.7 | +0.0 | +223.5 | −604,171.2 |
| Large payload | +19,779.7 | +7.7 | −378.4 | +60.8 | −79.5 | +0.0 | −5.7 | +19,344.4 |
| High churn | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 |
| Mixed | −290,975.7 | −58.5 | −917.1 | −226.4 | −1,136.5 | +0.0 | +75.5 | −292,660.4 |
| Adversarial | −30,093.3 | +3.0 | −59.8 | −284.3 | −1,395.8 | +0.0 | −3.0 | −31,773.4 |

The strongest overlap is JoyRide + Single-flight on repetitive traffic. Their
standalone savings cannot be added because both can avoid the same provider
work. The pair is synergistic on Large Payload (+19,779.7), a result that
does not generalize to other workloads. JoyRide + CAS and Single-flight + CAS
have non-positive residuals in every tested workload. BroccoliDB + CAS is
effectively additive in this simulator because database and object-store
resource contention is not coupled. The JoyRide + Single-flight + BroccoliDB
triple has positive residuals on several reusable workloads, while Full
GALX's large negative residual on Mixed is mainly the overlap between
JoyRide and Single-flight; Full GALX itself still saves 742,582.4 units there.

The A–J interaction JSON contains each strategy's provider, database, storage,
network, serialization, hashing, CPU, cache, memory-time, coordination,
buffering, reference, and recovery accounting. Mixed Direct costs 1,005,042.3
units (100 provider attempts); Full GALX costs 262,459.9 (26 attempts), for
742,582.4 units saved. BroccoliDB alone saves 332.3 and CAS alone saves
1,514.9. The largest benefit comes from avoiding provider invocations, not
from persistence.

## Workload transitions

The table reports Adaptive Composition and Static Best net savings, plus
adaptive detection/adaptation delay in requests. Missed and unnecessary costs
are evaluator estimates against each segment's best implementable fixed
configuration and Direct respectively. Detection is based on the 0.25 evidence
distance threshold. Recovery is measured as two consecutive selections that
match the segment-level best; otherwise it reaches the end of the phase.

| Transition | Static net | Adaptive net | Detect / adapt delay | Missed / unnecessary cost | Changes | Recovery requests |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Repetitive → Uniform | 862,848.3 | 852,895.5 | 20 / 60 | 10,065.3 / 36.4 | 4 | 80 |
| Uniform → Repetitive | −22.7 | 682,359.3 | 20 / 100 | 170,602.0 / 0.5 | 2 | 100 |
| Zipfian → High churn | 401,160.5 | 401,273.2 | 0 / 20 | 33.7 / 33.7 | 2 | 80 |
| High churn → Zipfian | 0.0 | 270,849.5 | 20 / 100 | 80,290.3 / 0.5 | 2 | 100 |
| Bursty → Steady | 571,768.9 | 561,837.3 | 20 / 60 | 10,065.3 / 36.4 | 4 | 80 |
| Steady → Bursty | 80,232.4 | 411,360.3 | 20 / 100 | 120,419.6 / 0.5 | 2 | 100 |
| Single tenant → Multi-tenant | −34.9 | −9.6 | 20 / 0 | 2.3 / 2.3 | 1 | 80 |
| Dominant tenant → Changing concentration | 642,047.2 | 622,072.1 | 20 / 20 | 20,094.7 / 36.8 | 4 | 100 |
| Small → Large payload | −2,846.4 | 96,979.2 | 20 / 100 | 53,638.5 / 1,544.8 | 2 | 100 |
| Low concurrency → Concurrent hot keys | −172.7 | 702,408.2 | 20 / 100 | 180,640.5 / 0.5 | 2 | 100 |

Several reverse transitions show the expected cold-start delay: the controller
does not reach the best configuration until much of the second phase has
elapsed. Direct-First is competitive when the first phase is low-locality, but
it gives up large first-phase savings when repetitive work is present from the
start. The low-concurrency phase now spaces requests 70 ticks apart; the hot
phase uses same-tick duplicate waves, so the scenario isolates the intended
concurrency change.

## Tenant composition and admission

The deterministic tenant workload contains 150 repetitive requests and 50
high-churn requests. The shared admission map selects JoyRide + Single-flight
+ BroccoliDB for the repetitive tenant and Direct for the high-churn tenant.
The shared mechanisms run in one simulator with tenant-key isolation.

| Model | Total cost | Net savings vs segmented Direct | Decision/bookkeeping cost |
| --- | ---: | ---: | ---: |
| Global Adaptive Composition | 783,849.4 | 1,224,173.1 | 4.7 |
| Shared mechanisms, tenant-specific profile admission | 783,785.1 | 1,224,237.4 | 0.0 runtime (preconfigured mapping) |
| Independent per-tenant Direct-First runs | 914,231.6 | 1,093,789.9 | 4.2 |

The independent model costs about 16.6% more than the shared admission run in
this scenario. It preserves a useful behavior: the high-churn tenant stays on
Direct while the repetitive tenant enables reuse mechanisms. Its bookkeeping
cost is small; separate budgets and simulator state explain more of the gap.
This is not evidence that global decisions always win. The shared map knows
the synthetic tenant profiles before the run, uses a global budget, and has no
tenant quota enforcement. The independent adaptive runs divide the default
memory and concurrency budgets and replay each tenant separately.

## Cost and resource sensitivity

The composition matrix was repeated under Provider, Network, Storage, Memory,
and Concurrency cost profiles. Adaptive Composition was cheaper than Direct
on 8/10 workloads for Provider, Network, Storage, and Concurrency, and 7/10
under the Memory profile. It beat the Commission 9 prior static mapping on
1/10 workloads for four profiles, 2/10 under Memory, and 1/10 under
Concurrency. The largest adaptive-over-static penalty ranged from 150.7 units
to 1,652.7 units; the Storage profile produced the largest. These profile runs
reinforce that high churn can reject reuse, while payload and memory price
changes can alter the preferred composition.

Additional Mixed-workload sweeps used the
JoyRide + Single-flight + BroccoliDB composition:

| Sweep | Tested range | Low/high endpoint result |
| --- | --- | --- |
| Provider price | 0×–10× | Savings 2,542.8 at 0×; 7,402,542.8 at 10×; sampled break-even 0× |
| Database-row and object-store write price | 0.1×–10× | Savings 740,535.8–762,612.8; sampled break-even 0.1× |
| Payload size | 128 B–64 KiB | Savings 762,650.7–762,517.4; p95 latency 45–77 ticks |
| JoyRide cache capacity | 4–256 MiB | No change in cost or reuse for this trace; peak cache use was about 566 KiB |
| Max concurrency | 1–32 | Savings 178,892.6–742,542.8; p95 latency 3,933–47 ticks |
| Failure rate | 0–40% | Savings 742,542.8–732,953.7; p95 latency rises to 100 ticks at 40% |

The write-price sweep changes database row-write and object-store write costs.
The Commission 9 pressure matrix separately multiplies database and
object-store read and write costs by 10. It also adds 16 KiB and 512 MiB memory limits, 2 and
64 concurrent slots, provider cost 0× and 0.08×, 10× database/storage cost,
10% provider/storage failures, and large-payload pressure. On Mixed, Full GALX
saves 672,520.1 under 16 KiB but has 29 memory-exhaustion events and reaches
19,072 bytes peak use. With two slots it saves 371,549.0 and p95 latency rises
from 47 to 1,445 ticks. At zero provider price it still saves 2,582.4 units.

The matched provider-price reconciliation finds a sampled zero-price break-even
for every mechanism in this Mixed/Balanced run, because non-provider savings
remain. That is workload- and model-specific; it does not establish a universal
provider break-even threshold.

## BroccoliDB and CAS correctness

| Mechanism | Result |
| --- | --- |
| BroccoliDB read-through and latest-write coalescing | Pass |
| Flush sequence ordering | Pass |
| Crash exposure and restart/replay restore latest value | Pass; 6 exposure ticks and 2 replayed records |
| Duplicate flush prevention and failed-flush atomicity | Pass |
| CAS retrieval and hash integrity check | Pass |
| Tenant isolation | Pass; cross-tenant lookup returns not found |
| Serialized reference changes | Pass; 5 updates in the trace |
| Orphan retrieval before GC, collection, failed-GC atomicity | Pass; one orphan collected |

These correctness results are separate from cost. BroccoliDB recovery uses an
in-memory journal harness, and CAS reference operations are serialized rather
than stressed with native concurrent threads. No real database or object store
was exercised.

## Findings

- The best economic choice remains workload-dependent. High churn selects
  Direct; repetitive and concurrent duplicate traffic benefits from reuse.
- JoyRide and Single-flight have substantial overlap on repetitive work, yet
  can be synergistic for large payloads. Do not carry one interaction label
  across workloads.
- The adaptive controller learns Direct fallback, but its bounded cold-start
  probe and 20-request windows can make it slower to capture reverse
  transitions than a static prior profile.
- Under this matched synthetic setup, continuous adaptive composition rarely
  beats the static prior mapping by enough to justify a new production policy.
- Tenant-specific admission can preserve the high-churn fallback while sharing
  mechanism state, but this result uses a known synthetic tenant profile and a
  global resource budget.
- No result is a production saving, reliability, fairness, or latency claim.
