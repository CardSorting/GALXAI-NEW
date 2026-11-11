<!-- [LAYER: UI] -->

# GALX — Adaptive Mechanism Composition & Workload-Aware Optimization
## Research Directive: Discovering When, Where, and How Infrastructure Mechanisms Should Cooperate

### 1. Research Objective

Commission 9 established that GALX is not a single optimization. It is a collection of mechanisms with distinct economic boundaries, overlapping effects, and workload-dependent interactions.

The next experiment must determine whether those mechanisms can be composed intelligently.

The central research question:

**Can GALX identify which mechanisms a workload benefits from, select the smallest effective combination, and adapt that composition as workload conditions change—while accounting for the cost of making those decisions?**

This is not an attempt to prove that adaptive composition is inherently superior. Direct execution, fixed configurations, and individual mechanisms remain legitimate outcomes.

The objective is to discover the conditions under which composition is beneficial, neutral, or counterproductive.

### 2. Established Evidence

Use Commission 9 as the starting evidence, not as a conclusion to be assumed.

Key observations:

- JoyRide and Single-flight have substantial independent benefits, but their savings overlap. Their interaction can be strongly antagonistic on repetitive workloads.
- Their combination can be synergistic on other workloads, including Large Payload.
- BroccoliDB's independent economic contribution is small in the tested Balanced Mixed workload. Its persistence benefits must be attributed separately from provider calls avoided by other mechanisms.
- CAS showed limited independent savings in the tested scenarios. Its full value remains uncertain because important read, integrity, and garbage-collection behavior has not been exercised.
- Single-flight has benefits beyond aggregate cost: on Mixed, it improved p95 latency from 152 to 47 ticks and throughput from 26.11 to 30.21 requests per 100 ticks.
- Direct Execution remains the rational choice for at least some high-churn workloads.
- The existing predictive policy and hysteresis experiments did not justify expanding those policies into production.

All prior results are synthetic. They must not be presented as production savings or guarantees.

### 3. Experimental Environment

Continue using the deterministic, local synthetic infrastructure laboratory.

Requirements:

- No production traffic, external providers, live databases, or cloud billing.
- Reproducible seeds and identical logical request streams across strategies.
- Virtualized resource and operation costs.
- Explicit separation of avoided, deferred, moved, duplicated, and additional operations.
- Preserve the existing A–J workload suite.
- Introduce new workloads only when they isolate a specific behavior not adequately represented by the existing suite.

Every strategy must execute equivalent logical work.

### 4. Strategy Matrix

Compare the following configurations:

**A. Baselines**
- Direct Execution.
- JoyRide only.
- Single-flight only.
- BroccoliDB only.
- CAS only.

**B. Fixed compositions**
- JoyRide + Single-flight.
- JoyRide + BroccoliDB.
- BroccoliDB + CAS.
- JoyRide + Single-flight + BroccoliDB.
- Full GALX.

**C. Selection strategies**
- Existing Adaptive.
- Static Best Configuration: the best fixed configuration selected using prior workload knowledge.
- Adaptive Composition: a runtime policy that selects mechanisms based on observed workload characteristics.
- Direct-First Adaptive: begins with Direct Execution and enables mechanisms only when measured evidence supports doing so.
- Oracle Upper Bound: an explicitly non-deployable reference with advance knowledge of the workload's best configuration.

The Static Best Configuration is important: adaptive composition must beat a realistic fixed configuration, not merely Direct Execution, to demonstrate that adaptation is worthwhile.

Do not reintroduce the previous predictive economic or hysteresis policy unchanged. They may serve as comparison baselines, but their decision overhead and previously observed weaknesses must remain visible.

### 5. Research Track One — Mechanism Interaction

Measure the economic interaction between every relevant mechanism pair and selected three-way compositions.

For each workload, report:

- Independent mechanism savings.
- Combined savings.
- Expected additive savings.
- Actual combined savings.
- Interaction residual.
- Resource overhead introduced by composition.

Classify interactions as:

- Synergistic: combined benefit exceeds independent additive expectations.
- Antagonistic: mechanisms overlap or interfere, reducing combined benefit.
- Neutral: interaction is negligible.
- Counterproductive: composition costs more than its benefit justifies.

Do not assume an interaction observed on one workload generalizes to another.

Identify whether negative interactions arise from duplicate work avoidance, cache lookup overhead, contention, buffering, memory-time, queueing, or another measurable cause.

### 6. Research Track Two — Adaptive Composition

Implement an explainable composition controller.

The controller may select among:

- Direct Execution.
- JoyRide.
- Single-flight.
- BroccoliDB.
- CAS.
- Supported combinations of these mechanisms.

Its decision inputs may include:

- Observed key reuse.
- Temporal locality.
- Duplicate concurrent requests.
- Key concentration.
- Request arrival rate.
- Payload size.
- Read/write ratio.
- Tenant concentration.
- Cache hit and miss behavior.
- Memory pressure.
- Queue depth.
- Persistence and flush frequency.
- Recent mechanism-attributed cost.

The controller must account for the cost of collecting these signals and making decisions.

It must be able to disable a mechanism when its observed benefit no longer justifies its overhead.

**Direct Execution must remain an available and valid policy outcome.**

Record every composition decision, its evidence, its expected benefit, its actual benefit, and the resource cost of making that decision.

Do not use future workload knowledge in the deployable adaptive strategies.

### 7. Research Track Three — Workload Transitions

Static workloads are insufficient to establish whether adaptive composition has practical value.

Introduce deterministic transition scenarios:

1. Highly Repetitive → Uniform Random.
2. Uniform Random → Highly Repetitive.
3. Zipfian → High Churn.
4. High Churn → Zipfian.
5. Bursty → Steady.
6. Steady → Bursty.
7. Single-Tenant → Multi-Tenant.
8. One dominant tenant → changing tenant concentration.
9. Small Payload → Large Payload.
10. Low Concurrency → Concurrent Hot Keys.

For every transition, measure:

- Detection delay.
- Adaptation delay.
- Cost incurred before adaptation.
- Missed optimization opportunities.
- Unnecessary optimization overhead.
- Number of policy changes.
- Time spent in suboptimal configurations.
- Recovery time after a policy change.

Determine whether adaptation produces a net benefit over the entire transition, not just after the controller has settled.

### 8. Research Track Four — Tenant-Scoped Composition

Commission 9 identified a potential gap between multi-tenant workload signals and run-wide policy decisions.

Test whether a shared controller makes the wrong decision when tenants have materially different behavior.

Compare:

- Global composition policy.
- Per-tenant composition policy.
- Shared mechanisms with tenant-specific admission decisions.
- Tenant-specific budgets and resource limits.
- Direct Execution fallback for tenants with insufficient evidence of benefit.

Measure cross-tenant interference, resource allocation, isolation, and total cost.

Do not assume per-tenant adaptation is better. Include the additional memory, bookkeeping, and coordination overhead it introduces.

### 9. Research Track Five — Mechanism Correctness and Missing Execution Paths

Economic results are incomplete if mechanisms have untested correctness boundaries.

Complete targeted synthetic execution coverage for:

**BroccoliDB**
- Read-through behavior.
- Write coalescing.
- Flush ordering.
- Crash during buffered writes.
- Restart and replay.
- Duplicate flush prevention.
- Explicit durability exposure.

**CAS**
- Content retrieval.
- Reference integrity.
- Tenant isolation.
- Concurrent reference changes.
- Garbage collection.
- Orphaned content handling.
- Failure during collection.

Report correctness separately from economic performance.

A mechanism that saves resources but violates its required correctness or durability behavior must not be classified as an acceptable optimization.

### 10. Economic Attribution

Preserve the multidimensional cost model.

Track at minimum:

- Provider invocations and synthetic provider cost.
- Database reads and writes.
- Storage reads and writes.
- Ingress and egress.
- Serialization and hashing.
- CPU work.
- Cache lookup and context validation.
- Memory-time.
- Locks and coordination.
- Queue operations and waiting.
- Buffering and flush operations.
- CAS reference management and garbage collection.
- Duplicate execution.
- Recovery and replay.

Report both aggregate cost and mechanism-attributed cost.

Reconcile the Commission 7 provider-cost break-even observation with Commission 8's finding that savings could remain positive at zero provider cost. Treat break-even as a function of workload, mechanism combination, and cost profile—not a universal constant.

Include sensitivity sweeps for provider cost, database cost, storage cost, memory capacity, concurrency, payload size, failure rate, and workload locality.

### 11. Required Deliverables

1. Architecture and implementation report.
2. Mechanism interaction matrix.
3. Per-workload configuration comparison.
4. Adaptive composition controller implementation.
5. Explainable decision and attribution logs.
6. Workload transition benchmark results.
7. Tenant-scoped composition results.
8. BroccoliDB correctness and durability results.
9. CAS retrieval, integrity, and GC results.
10. Resource and economic attribution tables.
11. Sensitivity analysis.
12. Reproducible CLI scenarios and JSON exports.
13. Research findings and operator runbook.
14. Explicit limitations and unresolved questions.

### 12. Acceptance Criteria

The pass is successful when:

- Every mechanism can be evaluated independently.
- Relevant pairwise and selected multi-mechanism interactions are measured.
- Fixed and adaptive configurations use equivalent workloads.
- Adaptive decision overhead is included in total cost.
- Workload transitions are measured over their full duration.
- Direct Execution remains a valid controller decision.
- Tenant-scoped behavior is tested against global policy.
- BroccoliDB and CAS missing correctness paths receive explicit coverage.
- Results are deterministic and reproducible.
- Existing production-oriented verification suites remain unaffected.
- Synthetic results remain clearly distinguished from production evidence.

No minimum savings percentage is required.

A finding that adaptive composition is not worth its overhead is a valid result.

### 13. Final Research Question

At the end of this pass, we should be able to answer:

- Which mechanisms solve which infrastructure problems?
- Which mechanisms overlap?
- Which combinations create genuine synergy?
- Which combinations should never be enabled together under particular workload conditions?
- When is a fixed configuration preferable to adaptation?
- When does adaptation repay its own decision overhead?
- Does tenant-specific behavior justify tenant-specific composition?
- When should GALX deliberately do nothing and execute directly?

**The objective is not to make GALX use every mechanism. It is to discover the smallest economically rational infrastructure configuration for the work actually being performed.**

The system should not optimize because optimization is available.

It should optimize because the evidence says it is worth doing.
