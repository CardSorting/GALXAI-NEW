<!-- [LAYER: UI] -->

# GALX — MECHANISM-LEVEL ECONOMIC ATTRIBUTION
## Research Directive: Isolating Efficiency, Overhead, Interactions & Resource Consumption

### 1. Mission

Investigate where GALX creates measurable infrastructure efficiency, where its mechanisms consume resources without producing equivalent benefits, and where interactions between mechanisms amplify or diminish their individual value.

The objective is to establish an empirical accounting of GALX's efficiency.

Commission 7 demonstrated that GALX can produce substantial synthetic savings under favorable workload distributions, but can also introduce overhead that exceeds the work it avoids.

Commission 8 demonstrated that adding predictive economic intelligence did not consistently improve those outcomes. Existing adaptive heuristics outperformed the more sophisticated policies across most tested workloads.

We must now investigate the underlying mechanisms rather than introduce another optimization layer.

**Central research question:**

Which GALX mechanisms independently produce economic value, which introduce avoidable friction, and which combinations create benefits or costs that cannot be explained by examining the mechanisms individually?

### 2. Operating Constraints

Continue using the existing local synthetic infrastructure laboratory.

- No production traffic.
- No live provider calls.
- No external billing APIs.
- No live infrastructure.
- No production state mutation.
- No changes to production execution paths.
- No assumption that GALX must outperform Direct Execution.
- No predetermined success criteria based on percentage savings.

Preserve the existing Commission 7 and Commission 8 implementations and their verification suites.

This is an experimental investigation, not a feature-development exercise.

### 3. Establish the Baselines

Use identical logical request streams, seeds, cost profiles, and environmental configurations for every comparison.

Compare:

A. Direct Execution — no optimization mechanisms.

B. JoyRide only — execution caching and context validation.

C. Single-flight only — concurrent duplicate execution coordination.

D. BroccoliDB only — buffering, read-through, write coalescing, and batch flushing.

E. CAS only — content-addressed storage, deduplication, and reference management.

F. JoyRide + Single-flight.

G. JoyRide + BroccoliDB.

H. BroccoliDB + CAS.

I. JoyRide + Single-flight + BroccoliDB.

J. Full GALX — all mechanisms enabled.

K. Existing Adaptive — current adaptive heuristics.

L. Oracle — future-informed synthetic upper bound, retained only as a theoretical comparison.

If a mechanism requires another component to operate, represent that dependency explicitly rather than silently attributing its cost or benefit to the wrong component.

### 4. Individual Mechanism Attribution

For each mechanism, measure its contribution and its complete operational cost.

#### JoyRide

Investigate:

- Cache lookup costs.
- Context validation costs.
- Cache admission overhead.
- Hit and miss behavior.
- Memory-time consumption.
- LRU maintenance.
- Expiration and eviction.
- Key replacement.
- Hashing and serialization where applicable.
- Reuse benefits by locality distribution.

Determine exactly when execution reuse produces positive net value.

#### Single-flight

Investigate:

- Leader election overhead.
- Waiter registration.
- Lock acquisition and contention.
- Wait duration.
- Coalesced execution.
- Bypass execution.
- Duplicate execution following leader failure.
- Timeout and stale-flight behavior.
- Throughput effects under concurrency.

Distinguish execution savings from latency and availability trade-offs.

#### BroccoliDB

Investigate:

- Read-through behavior.
- Write buffering.
- Write coalescing.
- Batch flush operations.
- Commit reduction.
- Buffer memory-time.
- Flush scheduling overhead.
- Serialization costs.
- Durability exposure.
- Recovery and failure behavior.

Determine whether reduced database operations produce genuine net efficiency after buffering, memory, and durability costs are included.

#### CAS

Investigate:

- Content hashing.
- Deduplication rates.
- Blob reads and writes.
- Tenant-isolated storage.
- Reference management.
- Integrity verification.
- Garbage collection.
- Metadata overhead.
- Data movement avoided.

Distinguish avoided storage operations from additional hashing, verification, and reference-management work.

### 5. Interaction Effects

After individual mechanisms have been measured, investigate their interactions.

Do not assume that individually beneficial mechanisms remain beneficial when combined.

Investigate:

- JoyRide and single-flight interaction.
- JoyRide and BroccoliDB interaction.
- BroccoliDB and CAS interaction.
- Memory competition between caching and buffering.
- CPU competition between hashing, serialization, and execution.
- Lock contention introduced by combined coordination.
- Queue pressure and batch-flush interactions.
- Resource saturation under combined workloads.

Measure whether combined results are:

- Additive: combined benefits approximately equal individual benefits.
- Synergistic: combined benefits exceed individual contributions.
- Antagonistic: combined benefits are reduced by interaction costs.
- Counterproductive: combined mechanisms cost more than the direct baseline.

Quantify interaction effects rather than relying on descriptive observations.

### 6. Workload Coverage

Run the complete A–J workload matrix.

Pay particular attention to:

- Uniform random access.
- Highly repetitive workloads.
- Zipfian distributions.
- Bursty traffic.
- Concurrent hot keys.
- Multi-tenant workloads.
- Large payloads.
- High churn.
- Mixed workloads.
- Adversarial workloads.

Include resource-pressure variations:

- Constrained memory.
- Increased memory capacity.
- Limited concurrency.
- High concurrency.
- Different payload sizes.
- Different provider-cost multipliers.
- Different storage and database cost multipliers.
- Different failure rates.

Identify whether each mechanism's economic behavior changes as workload characteristics and resource constraints change.

### 7. Resource-Level Accounting

For every experiment, produce an attributable cost breakdown.

At minimum, account for:

- Provider operations.
- Database reads.
- Database writes.
- Storage reads.
- Storage writes.
- Ingress bytes.
- Egress bytes.
- CPU consumption.
- Hashing.
- Serialization.
- Cache lookups.
- Context validation.
- Memory-time.
- Locking and coordination.
- Queue operations.
- Buffer flushing.
- Garbage collection.
- Duplicate execution.
- Failure recovery.

Separate:

1. Avoided operations.
2. Deferred operations.
3. Moved operations.
4. Additional operations.
5. Duplicated operations.

Report both operation counts and their modeled economic costs.

A reduction in one resource dimension must not conceal an increase in another.

### 8. Reconcile Commission 7 and Commission 8

Investigate the discrepancy between the previously reported 0.08x provider-cost break-even observation and Commission 8's finding of positive predictive-strategy savings at zero provider cost on the mixed workload.

Determine:

- Whether the same logical workload was used.
- Whether cost profiles were identical.
- Whether the same mechanisms were active.
- Whether database, storage, and network costs explain the difference.
- Whether the strategies used equivalent accounting boundaries.
- Whether decision overhead was included consistently.
- Whether the original threshold was specific to a different configuration.

Reproduce both experimental conditions where possible.

Do not assume either report is incorrect.

Establish precisely what each result demonstrates and under which assumptions.

### 9. Research Questions

The final report must answer:

1. Which mechanism independently contributes the greatest net economic benefit?
2. Which mechanism introduces the greatest overhead?
3. Which mechanisms are beneficial only under specific workload conditions?
4. Which combinations produce measurable synergy?
5. Which combinations produce antagonistic effects?
6. Does BroccoliDB create benefits independently or primarily through interaction with other mechanisms?
7. How much of Full GALX's performance comes from execution reuse versus data movement and persistence optimization?
8. Which resource dimension most frequently determines whether an optimization is profitable?
9. Can the existing adaptive heuristics be improved through simpler mechanism-level admission decisions?
10. Under what conditions is Direct Execution the objectively superior strategy?
11. What explains the Commission 7 and Commission 8 break-even discrepancy?

### 10. Required Deliverables

Integrate experiments into the existing native Rust simulation architecture.

Produce:

- Mechanism ablation harness.
- Combination and interaction experiments.
- Attributable resource-cost accounting.
- Workload-specific mechanism comparisons.
- Resource-pressure experiments.
- Break-even sensitivity sweeps.
- Reproducible scenario definitions.
- Structured JSON output.
- Comparative console reporting.
- Architecture and methodology report.
- Research findings report.
- Reproduction instructions.

Every result must be traceable to its configuration, workload, strategy, and random seed.

Preserve existing benchmark commands and verification suites wherever practical.

Do not introduce machine-learning dependencies, predictive controllers, or additional production features.

### 11. Acceptance Criteria

The investigation is complete when:

- Each mechanism has been evaluated independently.
- Relevant combinations have been evaluated.
- Direct Execution remains the baseline.
- Logical workloads are equivalent across comparisons.
- All cost dimensions are accounted for.
- Interaction effects are quantified.
- Resource constraints are represented.
- Break-even conditions are reproducible.
- The Commission 7/8 discrepancy has been investigated.
- Negative results remain visible.
- Existing functionality and verification suites remain intact.
- Results are deterministic under identical seeds and configurations.

### 12. Final Research Position

Do not attempt to prove that GALX is efficient.

Determine precisely:

- What GALX makes more efficient.
- What it makes less efficient.
- Why those differences occur.
- Which mechanisms justify their overhead.
- Which combinations are economically rational.
- Which capabilities should remain independent.
- Which optimizations should be conditional.
- Which operations are better left to direct execution.

Do not recommend architectural expansion merely because an opportunity exists.

The research must establish the evidence necessary to decide what should be improved next, including whether BroccoliDB warrants further refinement.

**THE OBJECTIVE IS NOT TO MAXIMIZE OPTIMIZATION.**

**THE OBJECTIVE IS TO UNDERSTAND THE TRUE COST OF ACHIEVING THE SAME WORK.**
