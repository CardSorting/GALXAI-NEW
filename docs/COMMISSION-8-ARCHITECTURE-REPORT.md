<!-- [LAYER: UI] -->
# Commission 8: Adaptive Economic Intelligence Architecture

## Mission and boundary

Commission 8 adds a deterministic research layer to the Commission 7 synthetic laboratory. It estimates whether existing GALX mechanisms are worth activating, measures the cost of making those decisions, and compares the policies against direct execution and a clairvoyant reference.

The work stays in local simulation code. It adds no live provider calls, production execution hooks, cloud resources, external datasets, or billing integrations. Production provider execution code is unchanged.

## Module map

| Zone | Files | Responsibility |
| --- | --- | --- |
| `DOMAIN` | `src/domain/predictive/mod.rs`, `src/domain/simulation/mod.rs` | Workload features, probability reports, mechanism decisions, transition metrics, sensitivity DTOs, and synthetic cost profiles. |
| `CORE` | `src/core/simulation/classifier.rs` | Bounded observation window and feature extraction for reuse, locality, concentration, payload repetition, tenant mix, burstiness, concurrency, payload size, and faults. |
| `CORE` | `economic_predictor.rs`, `adaptive.rs` | Explainable per-mechanism estimates and the existing Commission 7 heuristic baseline. |
| `CORE` | `hysteresis.rs`, `workload_transition.rs` | Drift detection, confidence and cooldown controls, switching hurdles, and deterministic workload changes. |
| `CORE` | `engine.rs`, `oracle.rs` | Six-policy comparisons, request-level mechanism admission, accounting, transition metrics, and clairvoyant reference analysis. |
| `CORE` | `sensitivity.rs`, `cost_model.rs` | Parameter sweeps and synthetic cost accounting, including decision CPU, tracked memory-time, policy evaluations, and state changes. |
| `UI` | `src/main.rs`, `bin/joy-sim.mjs` | Local CLI, JSON output, comparative reports, transition scenarios, and sensitivity entry points. |

## Decision flow

1. A predictive run records arrivals in a bounded sliding window (5–500 requests).
2. Feature extraction estimates reuse, temporal locality, key concentration, payload repetition, tenant concentration, arrival burstiness, likely same-key overlap, payload size, and observed faults.
3. A probabilistic classifier scores Workloads A–J. Its probability distribution and feature values are included in the report.
4. Predictors separately estimate JoyRide, single-flight, write-buffering, and CAS value. A decision can be `enabled`, `disabled`, or a bounded `probe`. Direct execution is the result when a mechanism is disabled.
5. The hysteresis policy applies confidence, cooldown, and switching-gain hurdles. Reports retain the final decision and explain when hysteresis held the current state.
6. The engine charges synthetic CPU, evaluation, memory-time, and state-transition costs to the decision process. Existing Commission 7 heuristic evaluations are also traced and charged in the adaptive baseline.

The classifier and economic predictors use transparent statistics and equations; there are no ML dependencies. Exact payload reuse uses a stable non-cryptographic fingerprint for simulation estimates. CAS itself continues to use the existing content-addressed simulation.

## Comparative strategies

Commission 8 compares equivalent generated request streams under these strategies:

| Strategy | Behavior |
| --- | --- |
| A — Direct Execution | Bypasses cache, single-flight, CAS, and write buffering. |
| B — Fixed Full GALX | Activates the full optimization set. |
| C — Existing Adaptive Heuristics | Uses Commission 7's deterministic admission heuristics. |
| D — Predictive Economic Policy | Independently admits mechanisms based on estimated net synthetic value. |
| E — Predictive Policy with Hysteresis | Adds confidence, cooldown, drift, and switching-gain controls. |
| F — Oracle Upper Bound | Uses future request knowledge to avoid needless lookups and admit mechanisms only where the request sequence indicates value. It is an experimental ceiling, not an implementable policy. |

The older `--compare` path remains available for the Commission 7 mechanism matrix. `--predictive-compare` runs the six Commission 8 strategies.

## Economic accounting

All costs use synthetic micro-cost coefficients. The model keeps provider calls, database reads and writes, object storage, ingress and egress, serialization, hashing, cache validation, memory-time, coordination, deferred writes, and decision overhead as separate dimensions.

Buffered writes remain deferred work until flush. They are not counted as avoided solely because they are pending. Decision overhead includes observation and feature CPU, probabilistic classification, economic policy evaluation, tracked classifier memory-time, and hysteresis state transitions. Output labels explicitly call these costs synthetic.

## Reproducibility and limitations

Every workload is generated from an explicit seed and compared using the same request sequence. Classifier frequency features are calculated in stable order; JSON maps are ordered. Transition generators use the local deterministic PRNG.

The model estimates costs using assumptions rather than production measurements. The classifier is global to a simulation run; tenant concentration is observed, but the experiment does not claim to provide a production tenant-specific controller. Concurrency overlap is inferred from repeated arrivals within a modeled execution window as well as observed in-flight joins. Oracle results use future knowledge by design. These limitations are included in the research findings.
