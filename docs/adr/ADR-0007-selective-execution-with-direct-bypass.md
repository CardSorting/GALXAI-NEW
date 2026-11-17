<!-- [LAYER: UI] -->
# ADR-0007: Selective Execution with Explicit Direct Bypass

- **Status**: Accepted for the offline study harness; not production authorization
- **Date**: 2026-11-11
- **Implementation**: [`production_candidate/runner.rs`](../../src/core/simulation/production_candidate/runner.rs), [`capacity_study/runner.rs`](../../src/core/simulation/capacity_study/runner.rs), [`ExecutionStrategy`](../../src/domain/simulation/mod.rs)

## Status

This decision records the current research-harness strategy and the candidate policy supported by the available simulations. It does not select a live API default or authorize a production rollout. The repository has no deployed Cloudflare persistence/queue adapters or live-provider benchmark path.

## Context

Commissions 7–14 show two different duplicate-work patterns: JoyRide can reuse a valid completed result, while single-flight can consolidate concurrent identical misses. Their value depends on repeat frequency, freshness, side effects, concurrency, and the resource that limits the workload. Full GALX does not win all workloads, and adding write buffering or content-addressable storage introduces separate cost and durability questions.

Commission 13's matched provider-limited simulation is the clearest capacity-reassignment example: with 40 repetitive target requests and 40 cold-unique competitors, Direct completed 7 competitors and 15 requests total; Selective and Full each completed 39 competitors and 79 total. Selective's modeled GALX charge was half Full's in that row. The case still missed its latency, failure/deadline, and provider-utilization acceptance gates. Direct passed 69 of 175 saturation points overall, versus 61 for Selective, 57 for the pair, and 44 for Full.

## Decision

1. Keep Direct execution as a first-class strategy and fallback; do not assume that optimization is always beneficial.
2. Use JoyRide for safe completed-result reuse and add single-flight when identical misses can overlap. Apply tenant, identity, side-effect, and freshness checks before permitting reuse.
3. Keep the Commission 12 selector and Commission 13 population/workload-family bypass as separate offline research policies. The Commission 12 selector enables the pair when repeated cache-safe identities are at least 5% of the sample and at least 20% of requests are cache-safe; otherwise it selects Direct. Side-effecting requests bypass. Unknown freshness in normalized replay fails closed. In Commission 13 constant-demand comparisons, the eligible target uses the pair while the competing/background population uses Direct; unsupported target workload families also bypass.
4. Select a non-Direct candidate in the Commission 12 study only when it passes the configured latency, retry, memory, CPU, net-savings, and applicable optional-mechanism gates. If none pass, report Direct. Keep Full GALX as a comparison reference; do not waive its durability/incremental-value gate.
5. Keep optional BroccoliDB and CAS mechanisms out of the minimum candidate until their incremental value and production persistence semantics are independently demonstrated.
6. Report modeled capacity, modeled costs, and realized savings separately. Current realized savings remain $0.

## Consequences

- The study can represent positive, neutral, and negative workloads without hiding Direct's wins.
- The policy distinguishes completed-result reuse from concurrent miss consolidation and avoids attributing the sequential Commission 13 result to single-flight.
- Thresholds are assumptions in a deterministic study harness, not calibrated production cutoffs. The Commission 13 selector is coarse by workload family; neither selector has been validated against production traffic.
- The central 7-to-39 competing-completion result is a conditional model finding, not a throughput multiplier. The result fails the configured service gates, and Commission 13's horizon and ledger discrepancies remain open as documented in Commissions 14–15.

## Verification

Relevant coverage includes `test_85_commission12_selects_the_small_candidate_and_preserves_direct_bypass`, `test_86_commission12_normalized_replay_fails_closed_on_unknown_freshness`, `test_87_commission13_conserves_capacity_and_separates_realized_value`, and the Commission 13 deterministic capacity-study tests in `tests/acceptance.rs`. See [KB-06](../knowledgebase/06-execution-strategies-and-candidate-study.md), [Commission 15 final claim validation](../COMMISSION-15-FINAL-CLAIM-VALIDATION.md), and [Commission 15C deck findings review](../COMMISSION-15C-DECK-FINDINGS-REVIEW.md).
