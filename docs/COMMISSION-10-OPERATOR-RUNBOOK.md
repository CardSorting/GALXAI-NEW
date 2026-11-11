<!-- [LAYER: UI] -->
# Commission 10 Operator Runbook

All commands run the local deterministic simulator. They do not call cloud
providers, a live database, or object storage. Costs are synthetic units.
Run commands from the repository root.

## Reproduce the core studies

```sh
# A–J fixed configurations and adaptive policies
node bin/joy-sim.mjs --composition-study --seed 42 --count 100 --composition-window 20 --json

# Six mechanism pairs, selected triple, Full GALX, and ablations across A–J
node bin/joy-sim.mjs --mechanism-study --seed 42 --count 100 --json

# All ten workload transitions; 200 requests means 100 per phase
node bin/joy-sim.mjs --all-composition-transitions --seed 42 --count 200 --composition-window 20 --json

# One transition
node bin/joy-sim.mjs --composition-transition repetitive_to_uniform --seed 42 --count 200 --composition-window 20 --json

# Global, shared-mechanism tenant admission, and independent per-tenant policies
node bin/joy-sim.mjs --tenant-study --seed 42 --count 200 --json

# BroccoliDB recovery and CAS retrieval, integrity, references, and GC
node bin/joy-sim.mjs --correctness-study --seed 42 --json
```

The ten transition names are `repetitive_to_uniform`,
`uniform_to_repetitive`, `zipfian_to_high_churn`, `high_churn_to_zipfian`,
`bursty_to_steady`, `steady_to_bursty`, `single_tenant_to_multi_tenant`,
`tenant_dominance_shift`, `small_to_large_payload`, and
`low_concurrency_to_hot_keys`.

## Cost and resource sensitivity

Run the composition matrix under another synthetic cost profile with
`--cost-profile balanced|provider|network|storage|memory|compute|concurrency`.
The Commission 10 research run used Provider, Network, Storage, Memory, and
Concurrency profiles at seed 42 and 100 requests per workload.

```sh
# Resource and failure pressure for Mixed
node bin/joy-sim.mjs --scenario mixed --pressure-study --seed 42 --count 100 --json

# Matched Commission 7–9 provider-price reconstruction
node bin/joy-sim.mjs --scenario mixed --breakeven-study --seed 42 --count 100 --json

# Individual sensitivity parameters for a selected fixed composition
node bin/joy-sim.mjs --scenario mixed --strategy joyride_singleflight_broccolidb --sweep provider_cost --seed 42 --count 100 --json
node bin/joy-sim.mjs --scenario mixed --strategy joyride_singleflight_broccolidb --sweep storage_cost --seed 42 --count 100 --json  # database-row and object-store write prices
node bin/joy-sim.mjs --scenario mixed --strategy joyride_singleflight_broccolidb --sweep payload_size --seed 42 --count 100 --json
node bin/joy-sim.mjs --scenario mixed --strategy joyride_singleflight_broccolidb --sweep cache_capacity --seed 42 --count 100 --json
node bin/joy-sim.mjs --scenario mixed --strategy joyride_singleflight_broccolidb --sweep concurrency --seed 42 --count 100 --json
node bin/joy-sim.mjs --scenario mixed --strategy joyride_singleflight_broccolidb --sweep failure_rate --seed 42 --count 100 --json
```

To keep a JSON export, redirect stdout to a file:

```sh
node bin/joy-sim.mjs --composition-study --seed 42 --count 100 --json > /tmp/galxai-c10-composition.json
node bin/joy-sim.mjs --all-composition-transitions --seed 42 --count 200 --json > /tmp/galxai-c10-transitions.json
```

The `--composition-window` value sets the number of requests in each measured
decision segment. Changing it changes both decision frequency and the amount
of cold-start cost. Keep the seed, count, cost profile, resource settings, and
window size identical when comparing policies. The seed-42 measured summary
is available in [Commission 10 Results](COMMISSION-10-RESULTS.json).

## Reading reports

- Positive `net_savings` means the reported run cost less than Direct; a
  negative value means Direct was cheaper.
- `expected_net_benefit` is the controller's cost-model estimate from prior
  evidence. `actual_net_benefit` is measured from matched segment replay.
- `decision_cost` is included in total synthetic cost. Direct-First skips the
  first cold-start decision and executes directly while collecting evidence.
- Interaction residuals compare combined savings with the sum of standalone
  savings. Positive residuals are synergy; negative residuals indicate
  overlap or interference. `counterproductive` means the combined total cost
  is above Direct.
- Transition delay and missed-cost metrics use per-segment fixed-strategy
  replays as evaluator references. The deployable policy does not receive that
  best-strategy label.
- The shared tenant-admission run applies each tenant's selected mechanisms
  inside one simulator with a shared resource manager. Its strategy mapping is
  preconfigured from the synthetic workload profile. Per-tenant adaptive runs
  are separate replays with divided budgets and include their decision cost.

## Interpretation limits

All findings are synthetic. Composition candidates are replayed from fresh
state for every 20-request segment, so caches and buffers do not remain warm
across decision windows. The tenant-admission profile is known in advance and
the shared run has no tenant quota enforcement. BroccoliDB crash replay is an
in-memory harness; CAS reference updates are serialized. Read the
[architecture report](COMMISSION-10-ARCHITECTURE-REPORT.md) and
[research findings](COMMISSION-10-RESEARCH-FINDINGS.md) before using the
numbers to choose an operational policy.

## Verification

The repository's documented verification commands are:

```sh
cargo test
node bin/joy-check.mjs .
node bin/joy-check.mjs . --doctor
node bin/joy-trinity.mjs selftest
npm run verify
```
