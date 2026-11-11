<!-- [LAYER: UI] -->
# Commission 11 Causal Execution Trace

## Trace record

Every `SimulationReport` now contains `causal_trace` records with request ID, tenant, execution identity, simulated tick, operation, treatment, quantity, optional causal group, and explanation. Treatments distinguish executed, eliminated, deferred, consolidated, moved, and added work.

The trace is emitted in the discrete event loop at request arrival, database lookup, JoyRide lookup/admission, single-flight decision, provider completion/failure, CAS write/deduplication, database write/defer/coalesce/flush, and per-request resource allocation points. A cache hit exits before single-flight admission. A single-flight waiter is only recorded after a cache miss. This decision order prevents the same provider opportunity from being credited to both mechanisms.

`COMMISSION-11-RESULTS.json` also contains matched-run `mechanism_overlap` records. These identify request IDs that standalone JoyRide and standalone single-flight runs both marked as provider-avoided, then state which mechanism owns the avoided call in the combined replay. They are explicitly counterfactual records and are not added to the combined run's operation totals.

## Reproducible example

Run `bash bin/commission11-benchmark.sh`. The generated [trace JSON](COMMISSION-11-TRACE.json) contains 100 accepted requests and 1,133 events for the repetitive seed-42 run. It records 97 provider-avoided events, matching the report's 97 gross avoided operations. Of those, 77 were cache hits and 20 requests joined three active leaders. The matched-run evidence contains 15 exact overlap request records for repetitive traffic and 29 for the seeded Mixed replay. `test_81` protects the request and avoided-operation accounting equality.

## Interpretation rules

- `ProviderAvoided` is the causal operation credited as eliminated. Cache responses are marked moved to memory; single-flight waiters are marked consolidated with their leader.
- `WriteDeferred` is not a saving. A corresponding `WriteFlush` records eventual persistence. Replaced pending writes are marked consolidated.
- `CasDeduplication` eliminates an object write and `CasReferenceUpdate` records the metadata operation that replaces it.
- `MemoryRetention` records the allocation delta when a cache or buffered write is admitted. Integrated memory-time and some CPU totals are still run-level aggregates in `resources`.
- Queue, ingress, provider response, CPU and database events carry only the quantities the simulator measures at that point. The trace does not invent a per-request allocation for run-level totals.

The standalone correctness suite embedded in [results JSON](COMMISSION-11-RESULTS.json) verifies synthetic BroccoliDB recovery and CAS retrieval, integrity, tenant namespace, reference interleaving, and garbage-collection conditions. Those correctness cases are not part of the per-request execution trace because the main workload loop does not retrieve CAS objects or perform crash recovery.
