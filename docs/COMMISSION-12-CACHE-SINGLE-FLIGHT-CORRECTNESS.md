<!-- [LAYER: UI] -->
# Commission 12 Cache and Single-Flight Correctness

## Safety contract

Reuse is restricted to requests with stable tenant-scoped identities, no side effects, and explicit bounded freshness. The normalized replay adapter accepts `immutable`, `versioned`, or `bounded_<duration>` freshness classes. Unknown freshness is marked non-reusable. The simulator includes tenant pseudonyms and identity digests in the effective execution key. Input payloads are not part of the replay schema.

The production JoyRide implementation already validates execution identity and tenant scope, bypasses side-effecting work, enforces TTL and memory budgets, and supports invalidation. The existing acceptance suite covers tenant-isolated cache lookups, side-effect bypass, invalidation, stale state, pressure, and concurrent single-flight leader lifecycle. Commission 12 adds `test_84` for provider scheduling, `test_85` for candidate and bypass selection, and `test_86` for normalized replay fail-closed behavior.

## Existing native behavior coverage

Relevant existing acceptance coverage includes test 12 (tenant isolation), test 19 (cache pressure/TTL/LRU), test 24 (concurrent coalescing), test 25 (tenant cache scope), test 28 (side-effect bypass), tests 30–35 and 39–45 (leader failure, timeout, shutdown, late completion and bypass), test 47 (panic and memory pressure), test 55 (invalidation), test 56 (missing fingerprint fields), and test 61–62 (context drift and leader failover).

Commission 12 keeps those production tests and implementations unchanged. It adds no broader cache hit rule. The normalized replay loader hashes request, tenant, and identity labels again before writing report records, rejects duplicate request IDs, rejects unknown fields such as prompt text, and fails closed when freshness is not recognized.

## Remaining proof

The simulator cannot prove semantic equivalence for a specific application’s tool calls, authorization context, model version, hidden mutable state, or freshness promise. Before an opt-in canary, each caller must define its cache key contract and a direct execution comparison oracle for the result classes it wants to reuse.
