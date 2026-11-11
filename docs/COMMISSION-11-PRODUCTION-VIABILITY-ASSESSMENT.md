<!-- [LAYER: UI] -->
# Commission 11 Production Viability Assessment

## Verdict: **Not Yet Viable**

The simulator demonstrates useful mechanisms for bounded repetitive workloads. It does not yet establish that GALX is production viable or that the projected share of a real infrastructure bill can be realized. The verdict is about the current evidence and model fidelity, not a claim that the mechanisms cannot work.

| Criterion | Status | Evidence / gap |
|---|---|---|
| Positive net savings | **Modeled only** | 648/972 per-batch bill comparisons are positive; 804/972 spend-scaled projections are positive. The projection is highly sensitive to the illustrative provider price and other-spend assumptions; no real deployment prices or workload mix validate it. |
| Variable-cost savings | **Demonstrated synthetically** | Repetitive and Mixed cohorts reduce provider attempts and bill under configured request prices. |
| Fixed/provisioned cost treatment | **Modeled** | Capacity charges remain fixed unless downsize is enabled and a capacity tier boundary is crossed. No real resize control or measured utilization is exercised. |
| Workload fit | **Bounded** | Repetitive and Mixed help; cold-unique and multi-tenant/write-heavy inputs can lose after GALX overhead. |
| Latency/throughput | **Not established** | Existing ticks come from the legacy scheduler. Provider latency, rate limits, and capacity limits are diagnostics, not scheduling constraints. |
| Memory bounds | **Partially modeled** | Existing simulator caps memory; trace contains selected allocation deltas. Production concurrency, allocator behavior, and memory-time attribution remain unverified. |
| Failure recovery/durability | **Synthetic correctness only** | The in-memory BroccoliDB journal suite and serialized CAS interleaving pass. They are not production persistence, process crash, or native concurrency tests. |
| Tenant isolation | **Mechanism boundary tested; contention incomplete** | Tenant-scoped keys are covered by earlier tests; this study does not exercise production quotas or shared-resource noisy neighbors. |
| Observability/reproducibility | **Partially met** | Deterministic JSON benchmark and request-level trace are reproducible; several resource costs remain run-level. |

## Minimum candidate configuration

If evaluated in a future isolated pilot, begin with read-only, idempotent, stable-identity work and JoyRide plus single-flight. Keep direct bypass as the default for unique/high-churn, side-effecting, tenant-ambiguous, or low-reuse requests. Treat BroccoliDB and CAS as optional: the Mixed replay shows their standalone contribution is small and their extra durability/integrity surface has not been tested against production storage.

This is a candidate for measurement, not a production recommendation. No mechanism combination currently passes the Commission 11 production acceptance bar.

## Evidence required to change the verdict

1. Supply deployment-specific provider/database/network/compute prices, committed capacity, minimum charges, and actual resize rules.
2. Replay a redacted, consented workload sample with preserved request timing, tenant skew, key reuse, payload sizes, failures, and phase changes.
3. Enforce configured provider/database rates and concurrency in the event model, then compare tail latency and saturation to direct execution.
4. Measure cache/buffer memory-time, GC, queue delay, and tenant resource isolation under bounded memory and noisy-neighbor load.
5. Run persistence crash/restart and concurrent CAS tests against the intended durable adapter, with integrity and tenant-boundary checks.
6. Demonstrate positive bill reduction after GALX overhead under a predeclared sample, followed by a reversible shadow/canary pilot with bypass and rollback gates.
