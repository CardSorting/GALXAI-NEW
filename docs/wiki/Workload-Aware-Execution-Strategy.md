<!-- [LAYER: UI] -->
# Workload-Aware Execution Strategy

This page explains the execution choices in the local study harness and what Commissions 7–15 support. For exact code paths and gate definitions, see the [execution strategy reference](../knowledgebase/06-execution-strategies-and-candidate-study.md).

## Choose mechanisms by request shape

| Request pattern | Candidate behavior | Why |
|---|---|---|
| Stable repeat, safe identity, bounded freshness | JoyRide reuse | A completed result can avoid repeating provider work |
| Same safe request arrives concurrently before completion | Single-flight | Waiters can share one in-flight leader result |
| Both patterns occur | JoyRide plus single-flight | Covers serial reuse and overlapping misses |
| Cold unique, high churn, side effects, unknown freshness, or unvalidated payload | Direct bypass | Reuse may not help or may be unsafe; coordination overhead can exceed modeled savings |

The Commission 12 offline selector uses request counts and safety flags, with explicit 5% repeated-safe and 20% cache-safe thresholds. The Commission 13 constant-demand selective candidate is population-aware: it applies the pair to an eligible target workload and Direct to the competing/background population; it also bypasses the target to Direct for uniform-random, high-churn, large-payload, and adversarial families. Neither selector is an online production router.

## The capacity-reassignment example

In one matched synthetic, provider-limited Commission 13 case, the model scheduled 40 repetitive target requests alongside 40 cold-unique competitors. Under Direct, 7 competitors and 15 requests overall completed. Under Selective, 39 competitors and 79 requests overall completed. Full GALX also completed 79, with twice Selective's modeled GALX charge in that row.

This matters because the cold competitors ran Direct and did not receive cache hits: the modeled benefit moved from optimized repetitive work to a different request population sharing the constrained provider pool. It is evidence of modeled capacity reassignment, not evidence that a real provider quota was released or that production throughput rose.

The Selective result still missed the study's latency, failure/deadline, and utilization gates. Elsewhere, Direct passed more saturation points overall than any optimized configuration, and Selective lost to Full in some workload rows. A favorable matched case should be read with those counterexamples.

## What is implemented here

- The workspace contains Rust strategy enums, JoyRide and single-flight mechanisms, deterministic provider queue/capacity models, and candidate-selection/reporting code.
- The API, ledger, queue, event hub, object store, and provider adapters are in-process demonstration or test implementations. The store called `R2ObjectStore` uses a process-local map; the provider registry returns generated responses and injected faults. They are not Cloudflare or live-provider integrations.
- The candidate study labels reports synthetic, keeps modeled cost separate from realized savings, and reports zero realized savings.
- No production deployment, account-specific provider quota, production shadow/canary run, or reconciled invoice result is in this workspace.

See [Commission 15C's deck review](../COMMISSION-15C-DECK-FINDINGS-REVIEW.md) for the ranked findings and slide assessment, and [Commission 14's synthesis](../COMMISSION-14-RESEARCH-SYNTHESIS.md) for the cross-commission evidence boundary.
