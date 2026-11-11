<!-- [LAYER: UI] -->
# Commission 12 Research Findings

1. **Is JoyRide plus single-flight sufficient for most measured value?** In the designed repeatable, Zipfian, concurrent duplicate, and burst cases it captures most of the modeled reduction. The evidence is synthetic and not a prevalence estimate.
2. **Does queue avoidance add value beyond fewer invocations?** The discrete-event model attributes shorter queue wait and lower service work when provider calls are avoided. It does not yet establish that a real provider’s shared queue behaves this way.
3. **Does GALX reduce bills or logical work?** Both are modeled at configured rates. Only published variable usage charges translate directly in the model. Real expenditure reduction remains unmeasured.
4. **When do operation reductions become bill reductions?** Provider token usage and D1 rows above included monthly quantities are variable. D1 capacity is scale-to-zero. Provisioned savings cannot be inferred from fewer operations without an actual tier change.
5. **Can GALX safely identify when direct is better?** The replay selector uses safe repeated-key share and side-effect/freshness eligibility. It selects direct for cold unique and high churn in this seed. It needs caller-specific signals and validation before deployment.
6. **Does the candidate remain effective under concurrency, failures, and tenant isolation?** Existing native tests cover JoyRide and single-flight coordination. The provider queue tests are deterministic simulations; account capacity and concurrent provider behavior remain unmeasured.
7. **Do BroccoliDB/CAS justify their complexity?** No current production evidence clears the $25 monthly incremental hurdle with durability validation. Full GALX can have the lowest raw modeled cost in a write-heavy case, but the margin is small and the durable gate is false.
8. **What is the minimum infrastructure?** An application-local JoyRide cache and single-flight coordinator with bounded memory, tenant-scoped keys, explicit expiration, metrics, and direct bypass. At this stage, use the existing app process; distributed shared state is not required by the evidence.
9. **What workloads should be targeted first?** Repetitive, Zipfian, and concurrent duplicate, read-only requests with stable identities and bounded freshness. Start with cold/high-churn bypass and only widen after trace and invoice validation.
10. **What evidence remains?** Consent-based workload traces; real provider adapter measurements; application-level result equivalence; measured billing exports; durable optional-store tests; production-like resource and tail-latency measurements; and a controlled canary with authoritative-path avoided-work accounting.

The $100,000 envelope remains hypothetical. Maximum addressable database spend is $22,500 and unresolved waste is $4,000–$7,500; Commission 12 reports zero realized savings against that envelope.
