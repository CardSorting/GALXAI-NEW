<!-- [LAYER: UI] -->
# Commission 13 Architecture Report

## Scope

Commission 13 adds an offline capacity layer around Commission 12's causal candidate runs. The execution path is: synthetic request population → candidate causal trace → CPU/database/network admission stages → shared multi-pool provider scheduler → resource conservation ledger → saturation and scaling reports.

The code lives in `src/core/simulation/capacity_study/`. The CLI is `cargo run -- simulate --commission13-study`; it never constructs a production provider client. `--commission13-profile` changes only synthetic capacities and assumptions.

## Candidate set

The report compares direct execution, JoyRide, Single-flight, JoyRide plus Single-flight, Full GALX, and workload-level selective GALX with direct bypass. The selective candidate uses direct execution for cold unique, high-churn, large-payload, and adversarial populations. Side-effecting requests in the multi-tenant write-heavy population are marked ineligible by the existing simulation engine.

## Outputs

- [Machine-readable study results](COMMISSION-13-RESULTS.json)
- [Provider attempt trace](COMMISSION-13-EXECUTION-TRACE.json)
- [Saturation points and predeclared SLOs](COMMISSION-13-SATURATION-CURVES.json)
- [Synthetic profile](COMMISSION-13-PROFILE.json)

The checked-in result is deterministic synthetic output, seed 42, 40 requests per population. It is a reproducible model run, not an observed service benchmark.
