<!-- [LAYER: UI] -->
# COMMISSION 4 — GALX
## Deep Systems Hardening, Architectural Refinement & Operational Excellence

### Mission

Inspect the complete current GALX implementation, with particular attention to the native Rust infrastructure, JoyRide execution-reuse engine, Token/Payload optimization, pre-execution interception, cache management, storage abstractions, and economic attribution introduced during Commission 3.

Do not treat the previous implementation as the ceiling.

The objective is to preserve everything that works, identify the remaining architectural and operational limitations, eliminate unnecessary complexity, and raise the implementation to the strongest technically justified standard.

**Do not merely finish the implementation. Find the ceiling, determine why it exists, and raise it.**

This is an engineering investigation and implementation commission—not a UI/UX redesign.

---

## 1. Scope and priorities

Concentrate on:

- Core correctness and deterministic behavior.
- Cache validity, identity, isolation, and invalidation.
- Concurrency, synchronization, and race conditions.
- Memory bounds, resource lifecycle, and backpressure.
- Failure recovery and degraded operation.
- Execution semantics and provider-call correctness.
- Data integrity and storage consistency.
- Security boundaries and secret handling.
- Compression correctness and actual token economics.
- Observability, diagnostics, and explainability.
- Performance under realistic and adversarial workloads.
- Test coverage, reproducibility, and operational confidence.
- Architectural simplification where existing abstractions create unnecessary complexity.

Explicitly exclude:

- UI redesign.
- UX redesign.
- Navigation restructuring.
- Visual polish.
- Cosmetic component changes.
- Superficial workspace beautification.
- Feature additions that do not improve a demonstrated capability or limitation.

Do not spend engineering time on UI/UX passes. Preserve existing interfaces unless an interface has a genuine correctness, security, or operational defect.

---

## 2. Begin with forensic inspection

Before modifying anything, inspect the actual repository and establish the current implementation.

Do not rely exclusively on the previous commission report.

Inspect:

- The complete JoyRide implementation.
- Cache admission and lookup paths.
- Cache identity and fingerprint generation.
- Invalidation and expiration.
- Eviction and memory accounting.
- Compression and payload transformation.
- Execution interception and `submit_run`.
- Provider and shard selection boundaries.
- Ledger and transactional outbox behavior.
- Storage and artifact handling.
- API endpoints for cache management.
- Shared state, locking, synchronization, and error handling.
- Existing tests, benchmarks, and diagnostics.
- Dependencies, feature flags, and configuration.
- Any remaining Node/Rust implementation divergence.

Trace the actual execution lifecycle from request admission through cache lookup, provider execution, result persistence, and cache population.

Identify which capabilities are genuinely active, which are partially implemented, and which are merely represented by types or interfaces.

Produce an evidence-based baseline before making changes.

Do not invent defects. Do not assume that an existing design is wrong merely because another architecture is fashionable.

---

## 3. Challenge execution reuse correctness

The most important requirement is that reuse must never return an incorrect result.

Investigate the current deterministic fingerprint:

`(tenant_id, model, input_messages)`

Determine whether it sufficiently identifies the complete execution.

Evaluate whether identity must account for:

- System instructions.
- Developer instructions.
- Tool definitions and tool versions.
- Model revision or provider-specific model identity.
- Sampling and generation parameters.
- Structured output constraints.
- Response format.
- Relevant authorization context.
- Tenant and workspace boundaries.
- Execution mode.
- External dependencies.
- Referenced files and artifacts.
- Runtime or environment configuration.
- Any other input capable of changing the result.

Do not blindly add every possible field to the fingerprint. Establish which inputs are semantically relevant and define a clear identity contract.

Implement a canonical, versioned execution identity.

Requirements:

1. Canonical serialization must be deterministic.
2. Equivalent inputs must produce equivalent identities.
3. Semantically different executions must not collide.
4. Identity format changes must be versioned.
5. Hashing must use an appropriate cryptographic digest.
6. Cache entries must retain sufficient metadata to explain their identity.
7. Identity must remain tenant-isolated.
8. Missing or ambiguous identity inputs must fail closed for reuse.

Investigate whether the current reuse mechanism can accidentally reuse results across different tool permissions, system instructions, or execution contexts.

Where correctness cannot be established, bypass reuse rather than guessing.

---

## 4. Establish explicit cache semantics

Treat cache correctness as a first-class architectural contract.

Define the semantics of each existing cache tier:

- HotExecution
- TaskLocal
- WorkspaceIndex
- Verification
- ScratchArtifact

For every tier, establish:

- What may be stored.
- Who may access it.
- What constitutes a valid hit.
- Expiration behavior.
- Invalidation behavior.
- Maximum memory consumption.
- Eviction priority.
- Whether entries survive process restart.
- Whether entries may be shared across execution boundaries.
- Whether reuse is safe for the artifact's intended purpose.

Investigate stale results, invalidation races, partial writes, cache poisoning, and entries that outlive their dependencies.

Distinguish carefully between:

- A result cache.
- An execution cache.
- An artifact cache.
- A verification cache.
- A temporary workspace cache.

These are not interchangeable.

Do not reuse side-effecting operations as though they were pure computations.

Explicitly classify execution operations by reuse safety. Side effects, external writes, stateful tools, and non-idempotent operations must not be bypassed without a separately established correctness contract.

Implement explicit admission policies rather than relying on informal assumptions.

---

## 5. Concurrency and synchronization

Challenge the implementation under concurrent execution.

Investigate:

- Lock contention.
- Lock ordering.
- Deadlock potential.
- Poisoned lock recovery.
- Concurrent cache misses.
- Duplicate execution races.
- Simultaneous invalidation and lookup.
- Eviction during reads.
- Partial cache population.
- Shared mutable state.
- Cross-tenant contention.
- Queue and coordinator interaction.

Determine whether concurrent requests for identical work can trigger unnecessary duplicate provider calls.

Where appropriate, implement single-flight execution or an equivalent coordination mechanism.

The mechanism must:

- Avoid duplicate work without creating global serialization.
- Handle cancellation and waiter departure.
- Propagate failures correctly.
- Avoid permanently stuck in-flight entries.
- Distinguish retryable failures from terminal failures.
- Respect tenant and execution isolation.
- Avoid deadlocks and unbounded waiting.

Prefer narrowly scoped synchronization and explicit state transitions.

Do not introduce locks or coordination layers without demonstrating their necessity.

---

## 6. Memory discipline and resource lifecycle

The cache must remain predictable under sustained workloads.

Audit the complete memory lifecycle.

Investigate:

- Actual allocation behavior.
- Entry-size accounting.
- Metadata overhead.
- Temporary allocations.
- Unbounded collections.
- Retained references.
- Oversized artifacts.
- Eviction effectiveness.
- Memory pressure response.
- Concurrent insertion and eviction.
- Long-running process behavior.

Ensure configured memory budgets correspond to real resource consumption as closely as practical.

An entry-count limit is not a memory limit.

Implement or improve:

- Explicit per-tier budgets.
- Global memory ceilings.
- Oversized-entry rejection.
- Bounded metadata.
- Predictable eviction.
- Backpressure under pressure.
- Safe cleanup of expired entries.
- Protection against adversarial cache churn.

Investigate whether the existing priority-ranked LRU policy behaves correctly under realistic mixed workloads.

Do not replace it merely for novelty. Benchmark alternatives if the current approach has demonstrated weaknesses.

Ensure that memory pressure degrades performance gracefully rather than destabilizing execution.

---

## 7. Compression correctness and economic validity

Investigate the current Token/Payload optimization implementation.

The existing implementation estimates token savings using `ceil(chars / 4)`. Treat this as a heuristic, not authoritative token accounting.

Determine whether compression changes the semantic meaning of inputs.

Preserve:

- Tool-call structures.
- Structured payloads.
- Markdown and code semantics.
- Message boundaries.
- Control and execution metadata.
- Any model-specific protocol envelopes.
- Exact content where transformations are not proven safe.

Do not modify opaque or structured content using broad textual substitutions.

Separate:

1. Lossless transport or serialization optimization.
2. Lossless textual normalization.
3. Potentially lossy semantic compression.
4. Model-tokenizer-aware optimization.

Give each transformation an explicit safety contract.

Add round-trip and semantic-preservation tests where applicable.

Measure actual bytes before and after transformation.

Where tokenizer libraries or provider usage data are available, use them for actual token measurements. Otherwise label estimates honestly.

Economic reporting must distinguish:

- Bytes avoided.
- Bytes reduced.
- Operations avoided.
- Provider calls avoided.
- Tokens actually saved.
- Tokens estimated to be saved.
- Estimated financial savings.
- Confirmed financial savings.

Never present an estimate as realized savings.

---

## 8. Failure recovery and degraded operation

Exercise the system as though dependencies will fail.

Investigate behavior during:

- Process termination.
- Restart during cache population.
- Restart during execution.
- Memory exhaustion.
- Lock poisoning.
- Storage failures.
- Ledger failures.
- Queue failures.
- Provider timeouts.
- Partial responses.
- Cancellation.
- Duplicate submissions.
- Invalid cache metadata.
- Corrupt artifacts.
- Unexpected serialization input.

Establish explicit recovery semantics.

The system must distinguish between:

- A valid cache miss.
- An invalid cache entry.
- A transient infrastructure failure.
- A terminal execution failure.
- An ambiguous provider outcome.
- An incomplete result.
- A recoverable interruption.

Never convert uncertainty into an apparently successful cache hit.

Never blindly retry a potentially completed paid or side-effecting provider operation.

Preserve the existing execution and ledger invariants. If an execution outcome is ambiguous, retain that ambiguity and use appropriate reconciliation rather than inventing certainty.

The cache should be disposable infrastructure: losing it must not compromise the correctness or integrity of the underlying execution system.

---

## 9. Security and isolation

Perform a dedicated security review of the reuse and artifact paths.

Investigate:

- Cross-tenant cache leakage.
- Workspace boundary violations.
- Secret-bearing cache keys.
- Sensitive payload retention.
- Accidental credential logging.
- Cache poisoning.
- Untrusted metadata.
- Hash collision assumptions.
- Authorization changes after cache population.
- Artifact access after permission revocation.
- Timing and information leakage where relevant.

The existing secret-safe admission gate is a starting point, not proof of comprehensive security.

Do not rely on string-pattern detection as the only protection against secret retention.

Prefer explicit data classification, secure handling boundaries, and conservative admission policies.

Verify that cache identity and authorization checks cannot be separated in a way that permits unauthorized reuse.

Apply data minimization and retention limits.

Do not introduce cryptographic complexity without a concrete threat model.

---

## 10. Storage and artifact integrity

Review the relationship between the current R2ObjectStore abstraction, ledger, outbox, and JoyRide artifacts.

Determine whether the current path-addressed storage model is appropriate for each artifact class.

Investigate whether content-addressable storage would materially improve:

- Deduplication.
- Integrity verification.
- Reuse.
- Storage efficiency.
- Artifact identity.
- Retrieval performance.

Do not implement content-addressable storage simply because the name sounds superior.

If justified, establish:

- Canonical content hashing.
- Tenant isolation.
- Integrity verification.
- Atomic publication.
- Reference lifecycle.
- Garbage collection.
- Safe deletion.
- Collision handling.
- Metadata consistency.

Preserve the distinction between logical artifact identity and physical storage location.

Audit the ledger/outbox relationship for atomicity and recovery. Clearly distinguish guarantees of an in-memory simulation from guarantees of durable production infrastructure.

---

## 11. Observability and explainability

Make the system explain its own behavior.

Improve existing diagnostics so an operator can determine:

- Why an execution was reused.
- Why it was not reused.
- Which identity version was used.
- Which cache tier supplied the result.
- Whether an entry was expired or invalidated.
- Whether a miss was caused by identity mismatch.
- Whether admission was rejected.
- Whether memory pressure caused eviction.
- Whether execution was coordinated with another request.
- How much work was actually avoided.
- Whether savings are measured or estimated.

Introduce structured, bounded, low-overhead instrumentation.

Avoid high-cardinality metrics that create a new operational problem.

Never expose secrets, sensitive payloads, or raw credentials through diagnostic endpoints.

Keep diagnostics useful without making instrumentation itself a significant source of memory or performance overhead.

---

## 12. Testing: prove the implementation

Expand testing beyond happy-path unit tests.

Create a layered test strategy:

**Correctness**
- Canonical identity.
- Cache validity.
- Invalidation.
- Tenant isolation.
- Admission policy.
- Compression preservation.
- Artifact integrity.

**Concurrency**
- Simultaneous identical submissions.
- Concurrent cache population.
- Invalidation during lookup.
- Eviction during reads.
- Cancellation.
- Single-flight failure recovery.

**Resource limits**
- Memory budget enforcement.
- Oversized entries.
- Adversarial churn.
- Sustained insertion.
- Expiration cleanup.
- Pressure recovery.

**Failure injection**
- Interrupted writes.
- Storage failures.
- Queue failures.
- Provider timeouts.
- Restart scenarios.
- Corrupt metadata.
- Ambiguous execution outcomes.

**Regression**
- Existing execution behavior.
- Existing provider routing.
- Existing tenant isolation.
- Existing ledger invariants.
- Existing API compatibility.

Use property-based testing, fuzzing, deterministic concurrency tests, and fault injection where they provide meaningful coverage.

Do not write tests that merely confirm the implementation's assumptions. Test the invariants independently.

Every fixed critical weakness must receive a regression test.

---

## 13. Benchmark the actual ceiling

Do not claim performance improvements based solely on theoretical complexity.

Build reproducible benchmarks covering:

- Cache hit latency.
- Cache miss overhead.
- Concurrent identical requests.
- Concurrent unrelated requests.
- Memory consumption.
- Eviction behavior.
- Compression throughput.
- Serialization overhead.
- Sustained workloads.
- Degraded operation under pressure.

Compare the implementation before and after changes where a baseline is available.

Measure whether the cache actually reduces upstream work and whether the overhead of identity calculation, validation, coordination, and memory management remains justified.

Identify the bottlenecks that remain after the first optimization pass.

Do not optimize a subsystem at the expense of the complete execution lifecycle.

---

## 14. Architectural simplification

After the forensic and implementation passes, examine the resulting architecture again.

Ask:

- Which abstractions genuinely earn their complexity?
- Which mechanisms overlap?
- Which responsibilities are incorrectly coupled?
- Which state can be derived instead of stored?
- Which synchronization boundaries are unnecessarily broad?
- Which configuration options create more ambiguity than value?
- Which compatibility layers are no longer necessary?
- Which components should remain independent?
- Which capabilities are still represented but not operational?

Remove unnecessary complexity where safe.

Prefer familiar, well-established engineering patterns when they fit the actual problem.

Do not introduce distributed infrastructure, external dependencies, additional daemons, or elaborate frameworks without a demonstrated requirement.

Preserve the native Rust architecture and existing working behavior unless evidence establishes a compelling reason to change them.

---

## 15. Implementation rules

This is an implementation commission, not a report-only audit.

For every significant weakness:

1. Establish the evidence.
2. Explain the failure mode.
3. Identify the underlying cause.
4. Select the smallest sound architectural correction.
5. Implement the correction.
6. Add regression coverage.
7. Run relevant tests.
8. Measure the impact.
9. Document remaining limitations.

No monkey patches.

No superficial defensive conditionals that conceal broken invariants.

No speculative rewrites.

No unnecessary feature expansion.

No claiming completion when a critical path remains unverified.

Preserve existing functionality and avoid breaking compatibility without a demonstrated justification.

When a production-grade guarantee cannot be provided by the current in-memory architecture, explicitly identify the boundary rather than pretending the guarantee exists.

---

## 16. Final verification and deliverables

At completion, provide:

### A. Implementation summary
What materially changed and why.

### B. Critical findings
The weaknesses discovered, their underlying causes, and the corrections applied.

### C. Architecture
The resulting execution-reuse and infrastructure-efficiency architecture, including relevant state transitions and boundaries.

### D. Correctness guarantees
Precisely describe what is safe to reuse, what is rejected, and what remains outside the guarantees.

### E. Test evidence
Actual commands, results, test counts, and any skipped or failing tests.

Reconcile test counts against actual runner output. Never report a test count based on test names or assumptions.

### F. Performance evidence
Before/after measurements where available, including methodology and workload characteristics.

### G. Economic attribution
Separate measured savings from estimates and explain how avoided operations translate into potential customer value.

### H. Remaining limitations
List genuine unresolved weaknesses, their severity, and why they remain unresolved.

### I. Completion state
Distinguish:
- Implemented and verified.
- Implemented but not fully verified.
- Investigated but intentionally not implemented.
- Deferred because the current architecture cannot provide the guarantee.

---

## Governing principle

**The most efficient infrastructure operation is the one that never needed to happen.**

But avoiding work is only valuable when the result remains correct, isolated, recoverable, and explainable.

GALX should not merely perform fewer operations. It should know which operations are safe to eliminate, prove why they are unnecessary, and preserve the integrity of everything that remains.

Find the ceiling. Raise it. Measure the difference. Then challenge the new ceiling.

**No UI/UX passes. No cosmetic completion. No artificial scope expansion. Engineering excellence, demonstrated in the implementation.**