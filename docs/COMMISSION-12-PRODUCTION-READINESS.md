<!-- [LAYER: UI] -->
# Commission 12 Production Readiness

## Predeclared gates and result

The candidate runner sets thresholds before running: p95 regression ≤5%, retry amplification ≤5%, memory ≤64 MiB/worker, GALX CPU ≤250 μs/request, and nonnegative modeled net savings for a reference million-request month. Optional mechanisms need ≥$25 incremental net savings and a production durability pass.

For seed 42, the selected configuration is JoyRide plus single-flight on repetitive, Zipfian, concurrent duplicate, and burst/transition workloads. Direct execution remains selected for cold unique and high churn. JoyRide is selected for write-heavy multi-tenant and large-payload profiles; single-flight alone is selected for the mixed synthetic case. Full GALX remains a reference and does not pass optional-mechanism admission because the durability gate is absent. Workload-aware selection follows the synthetic reuse and safety threshold and bypasses unsuitable classes.

Under the configured one-million-request monthly profile, the model reports positive net savings for selected optimization workloads and zero savings for direct bypass workloads. These are monthly profile projections scaled from 100-request samples, not observed customer spend. The 45% database coverage estimate and 8–15% unresolved waste remain unproven, separate assumptions. No savings are applied to the $100,000 envelope.

## Gate review

- **Correctness:** Existing production acceptance tests cover tenant isolation, cache invalidation and expiry, concurrency, side-effect bypass, timeouts, shutdown and late completion. New replay loading fails closed on unknown freshness. A caller-specific semantic equivalence proof remains outstanding.
- **Performance:** Provider queue metrics improve sharply for repetitive/concurrent workloads under the configured capacity limits. The model uses seeded parameters, not measured service behavior. Per-profile p50/p95/p99 values and queue cancellations are in the JSON.
- **Economics:** Published token and D1/R2 usage prices are used. Provider limits, row conversion, workload volume, and GALX infrastructure expenses remain assumptions. No invoice delta or production bill reduction has been demonstrated.
- **Operability:** CLI profile override, replay input, trace output, and direct bypass selection exist in the research harness. A production adapter, deployment toggle, shadow service, canary control, and rollback automation are not implemented.
- **Durability:** Optional BroccoliDB/CAS remain in-memory correctness harnesses without a durable production boundary. They are excluded from the minimum candidate.

## Verdict

**Not Yet Viable.** The evidence supports an isolated JoyRide plus single-flight candidate for high-reuse, cache-safe workloads, with direct bypass for cold and high-churn traffic. It does not establish production deployment readiness or measured economic value.
