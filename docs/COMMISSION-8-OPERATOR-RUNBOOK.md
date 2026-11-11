<!-- [LAYER: UI] -->
# Commission 8: Operator and Researcher Runbook

All commands run the local synthetic lab. They do not contact providers or cloud services.

## Quick start

```bash
# Compare the six Commission 8 strategies on Workload I.
node bin/joy-sim.mjs --scenario mixed --predictive-compare --seed 42 --count 100

# Emit a structured predictive comparison.
node bin/joy-sim.mjs --scenario repetitive --predictive-compare --seed 42 --count 100 --json

# Compare all six strategies across Workloads A–J (one JSON object per line with --json).
node bin/joy-sim.mjs --all-predictive --seed 42 --count 100 --json

# Run a deterministic workload transition.
node bin/joy-sim.mjs --transition repetitive_to_uniform --seed 42 --count 100 --json
```

The Rust CLI is also available as `cargo run -- simulate ...`, and `npm run sim -- ...` forwards arguments to it.

## Commission 8 options

| Option | Description |
| --- | --- |
| `--predictive-compare` | Compare Direct, Fixed Full GALX, Existing Adaptive, Predictive Economic, Predictive with Hysteresis, and Oracle. |
| `--all-predictive` | Run that comparison for all ten standard workloads. JSON mode emits JSON Lines. |
| `--transition <name>` | Run one deterministic transition: `repetitive_to_uniform`, `zipfian_to_high_churn`, `bursty_to_steady`, `hot_keys_to_cold`, `cold_to_hot_keys`, `multi_tenant_drift`, or `adversarial_oscillation`. |
| `--window <n>` | Observation window size; clamped by the classifier to 5–500 requests. |
| `--confidence-threshold <0..1>` | Hysteresis confidence hurdle. |
| `--cooldown-ticks <n>` | Minimum interval between policy state changes. |
| `--switching-cost <units>` | Expected-gain hurdle for enabling a mechanism. |
| `--drift-threshold <0..1>` | Feature-distance threshold for drift detection. |
| `--sweep <name>` | `provider_cost`, `payload_size`, `cache_capacity`, `concurrency`, `storage_cost`, `failure_rate`, `observation_window`, `confidence_threshold`, or `switching_cost`. |
| `--scenario <name>` | Workload A–J name or alias. |
| `--cost-profile <name>` | `balanced`, `provider`, `network`, `storage`, `memory`, `compute`, or `concurrency`. |
| `--seed <u64>` / `--count <n>` | Reproducible workload seed and request count. |
| `--json` | Emit structured reports. `--all-predictive --json` emits one JSON object per line. |

## Useful research recipes

```bash
# Reproduce strategy results across every standard workload.
node bin/joy-sim.mjs --all-predictive --seed 42 --count 100 --json

# Investigate policy delay during a cold-to-hot change.
node bin/joy-sim.mjs --transition cold_to_hot_keys --window 10 --confidence-threshold 0.5 --cooldown-ticks 20 --seed 42 --count 200

# Derive a provider-cost break-even range rather than assuming the Commission 7 threshold.
node bin/joy-sim.mjs --scenario mixed --strategy predictive --sweep provider_cost --seed 42 --count 100 --json

# Sweep payload size while preserving the logical request distribution.
node bin/joy-sim.mjs --scenario largepayload --strategy predictive --sweep payload_size --seed 42 --count 100 --json

# Compare observation-window sizes under identical request generation.
node bin/joy-sim.mjs --scenario mixed --sweep observation_window --seed 42 --count 100 --json

# Check deterministic JSON output by running the same command twice and diffing the files.
node bin/joy-sim.mjs --scenario mixed --predictive-compare --seed 133742 --count 50 --json > /private/tmp/predictive-a.json
node bin/joy-sim.mjs --scenario mixed --predictive-compare --seed 133742 --count 50 --json > /private/tmp/predictive-b.json
diff /private/tmp/predictive-a.json /private/tmp/predictive-b.json
```

## Reading reports

- `decision_trace` contains individual mechanism predictions, economic estimates, confidence, and the final hysteresis decision.
- `workload_classification` contains probabilities and the features for the last observation window.
- `decision_overhead` and `economics.decision_overhead_cost` include synthetic observation, prediction, evaluation, classifier memory-time, and state-transition costs.
- Transition reports include drift detection and adaptation latency, unnecessary and missed optimization intervals, policy changes, and post-transition classification accuracy.
- `oracle_*` fields are comparisons against a future-informed experimental ceiling. They are not production performance claims.
- Cost and savings values are synthetic units. They are not measured bills or real-world savings.

## Verification

```bash
cargo test
node bin/joy-check.mjs .
node bin/joy-check.mjs . --doctor
node bin/joy-trinity.mjs selftest
npm run verify
```
