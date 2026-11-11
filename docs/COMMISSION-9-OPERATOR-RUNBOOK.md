<!-- [LAYER: UI] -->
# Commission 9 Operator Runbook

All commands run the local deterministic simulator. They make no live provider
calls and use no production infrastructure. Results are synthetic units.

## Requirements

Run commands from the repository root with the existing Rust and Node toolchain
available. The wrapper is `bin/joy-sim.mjs`; the equivalent native command is
`cargo run -- simulate ...`.

## Reproduce the standard experiments

The default seed is 42 and request count is 100. Pass both explicitly when
comparing runs or saving a reproducible result.

```sh
# Full A–J mechanism ablation and interaction matrix
node bin/joy-sim.mjs --mechanism-study --seed 42 --count 100 --json

# Resource, price, payload, and failure-pressure variants for Mixed
node bin/joy-sim.mjs --scenario mixed --pressure-study --seed 42 --count 100 --json

# Commission 7/8 reconstruction and matched Commission 9 provider sweep
node bin/joy-sim.mjs --scenario mixed --breakeven-study --seed 42 --count 100 --json
```

To print comparative console tables, omit `--json`. To save a structured
result, redirect stdout to a file, for example:

```sh
node bin/joy-sim.mjs --mechanism-study --seed 42 --count 100 --json > /tmp/galx-c9-matrix.json
```

The same commands work through the Rust binary:

```sh
cargo run -- simulate --mechanism-study --seed 42 --count 100 --json
cargo run -- simulate --scenario mixed --pressure-study --seed 42 --count 100 --json
cargo run -- simulate --scenario mixed --breakeven-study --seed 42 --count 100 --json
```

## Run one workload or strategy

Use `--scenario` with `uniform`, `repetitive`, `zipf`, `bursty`, `hotkey`,
`multitenant`, `largepayload`, `highchurn`, `mixed`, or `adversarial`. A normal
single-strategy run looks like:

```sh
node bin/joy-sim.mjs --scenario mixed --strategy full --seed 42 --count 100 --json
node bin/joy-sim.mjs --scenario highchurn --strategy direct --seed 42 --count 100 --json
```

`--cost-profile` accepts `balanced`, `provider`, `network`, `storage`,
`memory`, `compute`, or `concurrency`. The provider break-even study uses the
Balanced profile and varies only provider cost; its JSON records each sampled
multiplier and the first sampled profitable point. A crossing at `0.0` means
the strategy was already cheaper at the lowest tested provider price.

## Read the output

Each strategy result contains:

- `scenario_name`, `strategy`, `workload`, `seed`, and `request_count`;
- the experiment configuration, including cost coefficients, resource limits,
  and fault rates, in the Commission 9 matrix JSON;
- operation and execution counts, including provider attempts, deferred writes,
  avoided commits, cache reuse, Single-flight joins/waits/bypasses, CAS hashes,
  recovery attempts, and recovered/failed requests;
- resource and latency metrics such as memory-time, peak memory, exhaustion,
  concurrency, queue depth, p95 latency, and throughput;
- `economics` and per-dimension `cost_breakdown`.

`cost_breakdown.total` is the total synthetic cost. Positive
`net_synthetic_savings` means the strategy cost less than Direct Execution.
Negative savings means Direct was cheaper. The interaction effect is positive
when a combination beats the additive sum of its standalone contributions and
negative when the combination is antagonistic. A separate
`counterproductive` classification means the combination costs more than
Direct regardless of the interaction residual.

Avoid treating buffer deferral as eliminated work: deferred writes remain
counted and charged. Provider calls avoided by both JoyRide and Single-flight
are not additive; the attribution formula shows the overlap. Oracle is
future-informed and should not be selected as an implementable winner.

## Verification

The repository's documented verification pipeline is:

```sh
cargo test
node bin/joy-check.mjs .
node bin/joy-check.mjs . --doctor
node bin/joy-trinity.mjs selftest
npm run verify
```

The sovereign validator treats missing layer headers as blocking violations.
The doctor can also report non-blocking architectural advisories and an overall
health grade; those advisories are separate from the strict blocking-violation
count.

## Interpretation limits

No result is a cloud bill or native performance benchmark. CAS storage reads,
integrity verification, and garbage collection are not exercised by the current
workload simulator. BroccoliDB process-crash replay is also outside the model.
Single-flight wait ticks are a latency metric and are not monetized. See the
architecture and research reports for the modeled coefficients and current
findings.
