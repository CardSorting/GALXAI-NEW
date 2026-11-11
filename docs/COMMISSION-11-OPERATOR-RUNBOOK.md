<!-- [LAYER: UI] -->
# Commission 11 Operator Runbook

## Reproduce the delivered artifacts

From the repository root:

```bash
bash bin/commission11-benchmark.sh
```

The script writes:

- `docs/COMMISSION-11-RESULTS.json` — seed 42, 100 requests per population, seven benchmark rows, 972 billing/spend sensitivity points, 21 transition rows, and the synthetic correctness suite.
- `docs/COMMISSION-11-TRACE.json` — 100-request highly repetitive Full GALX event trace.

To run the study with another seed or count and print JSON to stdout:

```bash
cargo run --quiet -- simulate --commission11-study --seed 42 --count 100 --json
```

For one ordinary simulation report with a per-request trace:

```bash
cargo run --quiet -- simulate --scenario mixed --strategy full --seed 42 --count 100 --json
```

## Change assumptions

`SyntheticInfrastructureProfile` is the source for request/provisioned/hybrid billing, minimum charges, capacity, provider, network, CPU, memory, storage, connection, tenant contention, and GALX overhead. `SyntheticWorkloadPopulation` defines the synthetic workload axes. Keep any new coefficients provider-neutral and label imported prices with their source and effective date before treating them as operationally useful.

The $100k envelope values are fixed experimental inputs in the study. Change them only in a separately named scenario so benchmark output remains comparable. Do not mix the unresolved 8–15% DB waste with the addressable amount.

## Local verification

```bash
cargo test
node bin/joy-check.mjs .
node bin/joy-check.mjs . --doctor
node bin/joy-trinity.mjs selftest
npm run verify
```

These commands are local. The benchmark script does not call external providers or cloud billing APIs. Before any controlled pilot, replace illustrative assumptions with measured, approved deployment inputs and validate the failure, durability, tenant, latency, and bypass gates in the [viability assessment](COMMISSION-11-PRODUCTION-VIABILITY-ASSESSMENT.md).
