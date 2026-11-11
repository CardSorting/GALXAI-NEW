<!-- [LAYER: UI] -->
<!-- @sovereign-ignore SPI-203 -->
# COMMISSION 7: SIMULATION OPERATOR RUNBOOK

## 1. Quick Start Guide

The GALX Synthetic Infrastructure Laboratory is entirely locally executable and requires zero external cloud accounts, API keys, or live infrastructure.

You can operate the simulation harness through Cargo, Node.js, or NPM:

```bash
# 1. Using Cargo directly
cargo run -- simulate --scenario mixed --compare

# 2. Using the Joy-Sim script
node bin/joy-sim.mjs --scenario mixed --compare

# 3. Using NPM scripts
npm run sim -- --scenario mixed --compare
```

---

## 2. Command Line Interface Reference

### Basic Syntax
```bash
cargo run -- simulate [OPTIONS]
```

### Options & Flags

| Flag | Parameter | Default | Description |
| :--- | :--- | :--- | :--- |
| `--scenario` | `<name>` | `mixed` | Workload pattern to simulate: `uniform` (A), `repetitive` (B), `zipf` (C), `bursty` (D), `hotkey` (E), `multitenant` (F), `largepayload` (G), `highchurn` (H), `mixed` (I), `adversarial` (J). |
| `--strategy` | `<name>` | `full` | Strategy to evaluate: `direct` (A), `joyride` (B), `singleflight` (C), `cas` (D), `full` (E), `adaptive` (F). |
| `--cost-profile` | `<name>` | `balanced` | Synthetic cost profile: `balanced`, `provider`, `network`, `storage`, `memory`, `compute`, `concurrency`. |
| `--compare` | none | `false` | Run all 6 execution strategies on the exact same generated workload and output comparative matrix. |
| `--all` | none | `false` | Run standard comparative evaluations across all 10 workload distributions sequentially. |
| `--sweep` | `<param>` | none | Run parameter sensitivity sweep: `provider_cost`, `cache_capacity`, `concurrency`, `storage_cost`, `failure_rate`. |
| `--seed` | `<u64>` | `42` | Explicit 64-bit seed for bit-exact reproducible execution. |
| `--count` | `<usize>` | `100` | Number of synthetic requests to simulate. |
| `--json` | none | `false` | Emit structured JSON output suitable for automated pipelines or graphing tools. |
| `--help`, `-h` | none | | Display operator help menu. |

---

## 3. Standard Operational Recipes

### Recipe 1: Evaluate All 10 Standard Workload Scenarios
Runs the complete comparative benchmark across Workloads A through J:
```bash
node bin/joy-sim.mjs --all --count 50
```

### Recipe 2: Run Direct vs GALX Comparison on a Specific Workload
Compares all 6 strategies on the Zipfian distribution:
```bash
node bin/joy-sim.mjs --scenario zipf --compare --count 100
```

### Recipe 3: Sensitivity Sweep on Provider Cost Multiplier
Discovers the empirical break-even point where caching overcomes validation and memory overhead:
```bash
node bin/joy-sim.mjs --scenario mixed --sweep provider_cost
```

### Recipe 4: Evaluate Behavior Under Different Cost Profiles
Compare Full GALX under the Memory-Constrained profile:
```bash
node bin/joy-sim.mjs --scenario mixed --strategy full --cost-profile memory --count 100
```

### Recipe 5: Export Machine-Readable JSON for Automated CI/CD
Exports full multi-dimensional accounting report in JSON:
```bash
node bin/joy-sim.mjs --scenario repetitive --strategy full --count 100 --json > benchmark_report.json
```

### Recipe 6: Verify Exact Deterministic Reproducibility
Run with identical seed twice and verify identical output:
```bash
node bin/joy-sim.mjs --scenario mixed --strategy full --seed 133742 --count 50 --json > run1.json
node bin/joy-sim.mjs --scenario mixed --strategy full --seed 133742 --count 50 --json > run2.json
diff run1.json run2.json   # Exits 0 with zero differences
```

### Recipe 7: Concurrency & Backpressure Parameter Sweep
Evaluate the effect of execution slot limits on p95 latency:
```bash
node bin/joy-sim.mjs --scenario mixed --sweep concurrency --count 100
```

---

## 4. Full Pipeline Verification

To execute the entire native GALX test suite, Joyzoning architectural linter, and Trinity self-test:
```bash
npm run verify
```
Expected output:
- `65 passed; 0 failed` in acceptance tests
- `9 passed; 0 failed` in library tests
- `HEAV3NS-JOY SOVEREIGN AUDIT REPORT — PASS (SOVEREIGN)` with 0 blocking violations
- `{"ok": true, "command": "selftest"}`

