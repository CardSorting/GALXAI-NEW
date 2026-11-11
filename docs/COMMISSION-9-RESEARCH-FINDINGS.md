<!-- [LAYER: UI] -->
# Commission 9 Research Findings

## Method

All values below come from local deterministic simulation runs with seed `42`,
100 requests, and the Balanced synthetic cost profile unless noted. Each
strategy receives the same generated requests and environmental settings.
The reported units are synthetic accounting units, not money. Direct Execution
is the baseline; Oracle is shown only as a future-informed upper bound.

The Balanced model charges 10,000 units per provider attempt, 2 per database
read, 10 per database row, 1 per database commit, 20 per object-storage write,
and synthetic costs for network, compute, memory-time, coordination, hashing,
cache work, buffering, and failure recovery. All cost coefficients and
resource/fault settings are present in JSON output.

## Results across workloads A–J

The “best implementable” column excludes Oracle and compares the fixed
mechanism strategies and Existing Adaptive. Net savings are measured against
Direct Execution. Small differences below one unit are rounded to one decimal;
where strategies are effectively tied, the listed winner has the lowest
unrounded cost in this deterministic run.

| Workload | Direct cost | Full GALX net savings | Best implementable | Best net savings |
| --- | ---: | ---: | --- | ---: |
| A — Uniform random | 1,004,030.4 | +9,860.4 | JoyRide only | +9,988.6 |
| B — Highly repetitive | 1,003,911.3 | +973,426.7 | JoyRide + Single-flight + BroccoliDB | +973,427.0 |
| C — Zipfian | 1,004,011.2 | +692,377.3 | JoyRide + Single-flight + BroccoliDB | +692,377.7 |
| D — Bursty | 1,004,211.6 | +802,969.1 | Full GALX | +802,969.1 |
| E — Concurrent hot keys | 1,004,011.5 | +953,346.0 | JoyRide + Single-flight + BroccoliDB | +953,346.3 |
| F — Multi-tenant | 1,004,211.3 | +953,350.8 | JoyRide + Single-flight + BroccoliDB | +953,351.1 |
| G — Large payload | 1,036,024.1 | +242,016.1 | Full GALX | +242,016.1 |
| H — High churn | 1,004,287.1 | −206.1 | Direct Execution | 0.0 |
| I — Mixed | 1,005,042.3 | +742,582.4 | Full GALX | +742,582.4 |
| J — Adversarial | 1,004,211.5 | +703,033.4 | Full GALX | +703,033.4 |

### 1. Which mechanism independently contributes the most value?

Single-flight has the largest single-workload standalone gain: +913,037.2 on
Concurrent Hot Keys. It also saves +862,871.9 on Highly Repetitive. JoyRide's
largest standalone gain is +772,570.1 on Highly Repetitive. The two mechanisms
reduce different kinds of repeated provider work: overlapping concurrent
requests and completed-result reuse.

| Mechanism alone | Positive workloads | Largest net gain | Worst net result |
| --- | ---: | --- | --- |
| JoyRide | 9/10 | +772,570.1, Highly Repetitive | −76.0, High Churn |
| Single-flight | 8/10 | +913,037.2, Concurrent Hot Keys | −10.1, Uniform Random / High Churn |
| BroccoliDB | 7/10 | +1,107.4, Concurrent Hot Keys | −118.7, High Churn |
| CAS | 9/10 | +1,934.2, Highly Repetitive | −1.3, High Churn |

BroccoliDB can be beneficial by itself, but its gains are small relative to
execution reuse. On Mixed it saves 332.3 units on its own. In the same workload,
JoyRide saves 461,498.1 and Single-flight saves 571,897.6. BroccoliDB is
therefore useful in some conditions, but it does not explain Full GALX's large
mixed-workload result.

### 2. Which mechanism introduces the greatest overhead?

BroccoliDB has the most negative standalone net result in low-locality tests:
−118.2 on Uniform Random and −118.7 on High Churn. Its buffer flushes,
deferred-write charge, and memory use outweigh the small number of rows or
commits saved there. JoyRide also loses on High Churn (−76.0), while CAS is
nearly neutral (−1.3) and Single-flight is −10.1. These are net standalone
results, which include both savings and all modeled operation costs; they are
not an isolated hardware overhead benchmark.

### 3. When are individual mechanisms beneficial?

- **JoyRide:** when reuse survives context validation and exceeds lookup,
  admission, memory-time, and maintenance costs. It is strongest on repetitive
  and skewed traffic. On High Churn, cache turnover makes Direct cheaper.
- **Single-flight:** when identical requests overlap before completion. It is
  especially effective on concurrent hot keys. It does not help a stream with
  no duplicate overlap.
- **BroccoliDB:** when reads can be served from its read-through cache or
  repeated writes can be coalesced/batched enough to repay buffer memory and
  deferred-write costs. The gain is small under the Balanced profile and
  reverses under high churn or large payload pressure.
- **CAS:** when same-tenant blobs repeat and avoided object writes exceed
  hashing and metadata costs. Cross-tenant reuse is not allowed.

### 4. Which combinations are synergistic or antagonistic?

Interaction effects quantify the combined savings beyond the sum of standalone
savings. Positive values are synergistic; negative values are antagonistic.

- JoyRide + Single-flight is strongly antagonistic when both would avoid the
  same provider call: −662,203.6 on Highly Repetitive and −290,975.7 on Mixed.
  The combination remains profitable, but adding the two standalone savings
  would double-count overlapping execution reuse.
- JoyRide + Single-flight + BroccoliDB has a positive three-way residual on
  Highly Repetitive (+517.6), Zipfian (+220.0), Bursty (+219.9), Concurrent
  Hot Keys (+370.9), Multi-tenant (+223.5), and Mixed (+75.5). These are
  measured interaction residuals, not large enough to change the conclusion
  that provider-call reduction dominates total savings.
- JoyRide + Single-flight is synergistic on Large Payload (+19,779.7), where
  the combination reduces overlapping payload work in this model.
- BroccoliDB + CAS is additive to the 0.5-unit classification threshold in
  every A–J run. The model prices ledger and object-store work independently,
  so this is a structural assumption of the simulator, not proof that the two
  systems can never compete for real CPU or memory.
- Full GALX's residual is negative in nine workloads and positive on Large
  Payload (+19,330.6). Most of the negative residual reflects overlap between
  JoyRide and Single-flight savings, not a loss of the actual provider savings.

### 5–7. BroccoliDB value and Full GALX attribution

In the Mixed run, Direct made 100 provider attempts and cost 1,005,042.30.
Full GALX made 26 provider attempts, moved 46 requests to JoyRide, and avoided
28 additional duplicate leaders through Single-flight: 74 provider operations
avoided in total. That provider reduction accounts for 740,000 synthetic
units.

Non-provider costs fell from 5,042.30 to 2,459.92, a further net reduction of
2,582.38. Database reads fell from 100 to 24 (200 to 48 units), database rows
from 100 to 25, commit operations from 100 to 13, object-storage writes from
100 to 24, and egress cost from 500 to 315 units. Cache maintenance,
coordination, memory-time, and deferred writes
consume some of those savings. Overall, 99.65% of Full GALX's 742,582.38-unit
Mixed savings comes from fewer provider calls; persistence and data movement
make a modest net contribution under this profile.

BroccoliDB itself changes the Mixed cost by only +332.27 units in isolation.
Full GALX defers 25 logical writes, coalesces one write, and batches the
remaining buffer into 13 commit operations. The larger write-row reduction in
Full GALX also follows from avoided executions, so it should not be attributed
all to BroccoliDB.

### 8. Which resource dimension most often determines profitability?

Provider-call cost dominates the Balanced baseline: a call costs 10,000 units,
compared with 20 for a storage write and 10 for a database row. That makes
execution reuse the largest source of savings. At provider cost `0.0x`, the
Mixed Full GALX run still saves 2,582.38 because database, storage, egress, and
other modeled costs fall more than the added mechanism costs. Under the tested
10x database/storage profile, Full GALX saves 765,163.38.

Resource constraints can change the result without changing the price model.
With a 16 KiB memory limit, Full GALX still saves 672,520.14 on Mixed, but has
29 memory-exhaustion events and records a 19,072-byte peak. A hard memory SLO
could therefore reject that run even though its synthetic economic total is
below Direct Execution. Increasing memory to 512 MiB did not change the
workload's observed 580,328-byte peak or its cost. Limiting concurrency to two
reduced Full GALX savings to 371,548.96; allowing 64 made no difference because
this workload peaked at 10 concurrent executions.

In Mixed failure pressure, Direct costs 1,004,533.16 and Full GALX costs
342,382.93; Full has five failed requests and no reconciliations because this
generated workload carries no idempotency keys. A separate idempotency-enabled
Uniform Random run makes the recovery path observable: Full has six failed and
five recovered requests, records 11 recovery attempts, and charges 5.5 units
at 0.5 units per attempt. It saves 9,883.80 against a 1,003,540.76 direct
cost. This keeps a successful recovery distinct from an attempted recovery.

### 9. Could mechanism-level admission improve on broad heuristics?

The ablations support simple cost gates as a research direction: admit JoyRide
when measured reuse exceeds lookup/validation/memory cost; Single-flight when
there are overlapping duplicates; BroccoliDB when write/read savings exceed
deferred and memory cost; and CAS when duplicate bytes repay hashing and
metadata. This run does not validate a new policy. Existing Adaptive is
slightly more expensive than Full GALX on nine A–J workloads and slightly
cheaper on Uniform Random, while a single JoyRide-only choice is best there.
Avoiding optimization on High Churn is better than adding another prediction
layer: Direct is the best strategy in the matrix.

### 10. When is Direct Execution superior?

Among the A–J Balanced runs, Direct is the lowest-cost implementable strategy
on High Churn. The reuse mechanisms add lookup, coordination, buffering, or
metadata cost without enough reuse to repay it. A strict resource limit can
also make Direct operationally preferable even when an optimization has a
lower modeled cost, as shown by the 16 KiB memory run.

Single-flight also has a latency trade-off separate from the cost total. On
Concurrent Hot Keys, Single-flight lowers p95 latency from 71 to 49 ticks and
records 4,459 waiter ticks, while throughput is unchanged at 26.18 requests per
100 ticks. On Mixed, it lowers p95 from 152 to 47 ticks and raises throughput
from 26.11 to 30.21, with 1,422 waiter ticks. Wait duration and failures are
reported, but wait ticks do not receive an invented monetary value.

### 11. Commission 7 / Commission 8 break-even discrepancy

The provider sweep samples multipliers `0, 0.01, 0.025, 0.05, 0.075, 0.08,
0.1, 0.15, 0.25, 0.5, 1.0`. Under the current Balanced coefficients, all
compared strategies that have a crossing are already profitable at the lowest
sampled multiplier, `0.0`. For 100 Mixed requests at zero provider cost,
Direct costs 5,042.30 and Full GALX costs 2,459.92. At `0.08x`, those costs are
85,042.30 and 23,259.92. Existing Adaptive costs 2,686.88 at `0.0x`; the two
predictive policies cost 2,691.90 and 3,289.74.

The prior Commission 7 and Commission 8 workload tables both label Mixed,
Balanced, seed 42, and 100 requests, so their nominal workload settings match.
The Commission 7 sensitivity finding does not include its raw points, exact
strategy, or a coefficient snapshot. Its report's 100-request Direct cost is
about 301,111 units; Commission 8 reports about 1,004,941 for the same nominal
case, roughly 3.3 times higher. This is evidence that the accounting boundary,
coefficients, or provider-attempt count changed, but it does not identify which
one.

The run also includes a 40-request Commission 7 sensitivity-harness
reconstruction. Under the current model, Direct costs 2,108.52 and Full GALX
costs 1,243.47 at zero provider cost; Full remains cheaper at `0.08x`. The
100-request Commission 7 documented-matrix reconstruction, Commission 8
reconstruction, and Commission 9 matched mechanism set use the same generated
Mixed request stream and current cost model. Their fixed Full results are
identical.

This does not reproduce the Commission 7 report's stated `0.08x` crossing.
The current code includes explicit database, storage, network, commit, CPU,
memory-time, cache-maintenance, CAS-metadata, and recovery costs. Its
non-provider costs alone make Full GALX cheaper at zero provider cost. The
evidence establishes that `0.08x` is not a universal threshold; missing raw
sweep inputs prevent identifying the exact historical coefficient or
accounting change that produced Commission 7's value. Neither prior report
needs to be declared incorrect to reach that conclusion.

## Limits and research position

These are cost-model results, not production measurements. In the CAS
simulation, storage reads, integrity-verification reads, and garbage collection
are not executed; their report counters remain zero. BroccoliDB crash/replay is
not simulated. Recovery uses synthetic timeout/idempotency outcomes and a
0.5-unit charge per recovery attempt. The model therefore supports claims
about the operations it represents, but not a full comparison of object-store
read integrity or crash durability.

The evidence supports conditional mechanism use and keeping Direct Execution
as an explicit option. JoyRide and Single-flight justify their overhead when
reuse or concurrent duplication exists. BroccoliDB has measurable but modest
independent benefits on seven workloads and deserves targeted follow-up only if
read-through and commit costs matter in the intended deployment. CAS shows
small benefits in this balanced model and needs read/verification/GC workloads
before stronger claims are justified. The objective remains to account for the
work each optimization adds as well as the work it avoids.
