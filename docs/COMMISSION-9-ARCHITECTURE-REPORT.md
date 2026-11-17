<!-- [LAYER: UI] -->
# Commission 9 Architecture and Methodology

## Scope

Commission 9 adds a reproducible, local experiment harness for measuring the
economic contribution of JoyRide, Single-flight, BroccoliDB buffering, and CAS.
It does not add a live provider call, a production execution hook, a cloud
resource, or a production state mutation. Existing Commission 7 and Commission
8 paths remain available.

Each experiment uses one generated request vector and replays clones of that
vector through every strategy. The workload, seed, cost model, resource limits,
and fault configuration are shared across the compared strategies. The reports
include these inputs so a JSON result can be traced back to its exact setup.

## Architecture changes

| File | Zone | Responsibility |
| --- | --- | --- |
| `src/domain/mechanism_attribution/` | DOMAIN | Focused experiment configuration, contribution, interaction, matrix, and provider-sweep contracts. |
| `src/domain/simulation/mod.rs` | DOMAIN | Fixed mechanism combinations, resource and operation counters, synthetic cost coefficients, and per-resource cost breakdown. |
| `src/core/simulation/mechanism_attribution.rs` | CORE | Replays matched requests, calculates ablations and interactions, builds the A–J matrix, and creates pressure and provider-cost sweeps. |
| `src/core/simulation/cost_model.rs` | CORE | Converts operation/resource counts to synthetic costs and calculates totals and avoided-cost accounting. |
| `src/core/simulation/reporting.rs` | CORE | Finalizes metrics, separates deferred/moved/avoided/additional/duplicate work, and assembles each report. |
| `src/core/simulation/events.rs` | CORE | Discrete-event dispatch, single-flight timeout wakeups, and BroccoliDB read setup. |
| `src/ui/simulation_cli.rs` and `src/ui/simulation_cli_helpers.rs` | UI | Parses simulation options and prints JSON or comparative console output. |
| `src/main.rs` | UI | Dispatches `simulate` commands to the extracted CLI module. |

The source files follow the repository's Joyzoning path and `[LAYER: ...]`
header rules. The extracted CLI keeps `src/main.rs` below the 800-line module
cap. No Commission 9 module exceeds that cap.

## Strategy matrix

The A–J workload matrix compares Direct Execution, each mechanism alone, the
requested mechanism pairs, JoyRide + Single-flight + BroccoliDB, Full GALX,
Existing Adaptive, and Oracle. A separate Single-flight + BroccoliDB strategy
is also run so the JoyRide/Single-flight/BroccoliDB three-way interaction can
be calculated by inclusion-exclusion. Oracle is a theoretical reference and
is excluded when reporting the best implementable strategy.

For each fixed strategy, the simulator enables only its named mechanisms.
`DirectExecution` bypasses the write buffer as well as cache, single-flight,
and CAS. This prevents buffered database behavior from being silently charged
to the direct baseline.

## Cost accounting

`SimulationReport` contains operation counts, resource/performance metrics,
execution outcomes, economic totals, and a `CostBreakdown`. The breakdown
covers provider calls; database reads, writes, and commits; storage reads and
writes; ingress and egress; serialization; generic CPU; hashing; cache lookup,
validation, and maintenance; CAS metadata; memory retention; queue and
coordination; deferred writes; decision work; and failure recovery.

The cost model uses integer micro-cost coefficients and converts to synthetic
units at `1,000,000` micro-units per unit. Representative Balanced coefficients
are 10,000 units per provider call, 2 per database read, 10 per database row,
1 per commit, 20 per object-storage write, 1/5 per KiB of network ingress/
egress, 0.1 per KiB hashed, 0.05 per cache lookup, 0.02 per validation, and
0.5 per idempotency-recovery attempt. These are explicit model inputs, not
provider prices or a cloud bill.

Provider invocations count attempted calls, including calls that time out or
fail after dispatch. A recovery attempt is counted when a timed-out request has
an idempotency key; the result can still be unrecovered. The recovery charge is
shown separately in `cost_breakdown.failure_recovery`.

The simulator keeps these operation categories separate:

- **Avoided**: provider work avoided by cache reuse or single-flight, writes
  coalesced, commits saved by batching, and CAS duplicate uploads avoided.
- **Deferred**: writes held in the BroccoliDB buffer; they remain logical work
  and incur a deferred-write charge.
- **Moved**: cache-served executions moved from provider execution to memory.
- **Additional**: lookups, validation, hashing, serialization, lock/queue work,
  cache maintenance, and metadata work introduced by mechanisms.
- **Duplicated**: work that still executes after a bypass, leader failure, or
  direct repeated request.

The report's total cost is the sum of the cost breakdown. Latency, throughput,
wait ticks, and availability outcomes are reported separately; they are not
converted into money in this model.

## Interaction calculation

For a pair `A+B`, the effect is:

`(direct cost - combined cost) - (A's standalone savings + B's standalone savings)`

Positive means savings beyond the standalone sum; negative means the combined
mechanisms interfere or add cost. For the JoyRide + Single-flight + BroccoliDB
triple, the harness uses the three pair results and the three singleton
results in the standard inclusion-exclusion equation. Full GALX is also
compared with the sum of all four singleton contributions. A Full GALX residual
is therefore an aggregate residual, not a claim that one pair caused all of
the interaction.

Effects with absolute magnitude under 0.5 synthetic units are classified as
additive. A combination whose total cost exceeds Direct Execution is marked
counterproductive, regardless of the interaction residual's sign.

## Reproduction and verification

The UI command is available through both the Node wrapper and native binary:

```sh
node bin/joy-sim.mjs --mechanism-study --seed 42 --count 100 --json
cargo run -- simulate --mechanism-study --seed 42 --count 100 --json
```

The pressure and provider sweeps use `--pressure-study` and
`--breakeven-study`. See the operator runbook for all commands. Structured
output contains the configuration alongside each result.

## Model boundaries

CAS simulation counts hashing, duplicate blobs, writes, and reference updates,
but it does not perform object reads, integrity-verification reads, or garbage
collection during these workloads. Those operation categories are present in
the report and remain zero when the simulation does not execute them. BroccoliDB
models buffering, reads, coalescing, flushes, memory, and durability exposure;
it does not simulate process-crash replay. Lock checks, wait ticks, CPU, and
memory-time use synthetic counters rather than native benchmarks. Fault
recovery behavior uses deterministic synthetic injection and the stated
reconciliation coefficient.
