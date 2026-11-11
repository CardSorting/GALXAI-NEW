<!-- [LAYER: UI] -->
# The Zenith Report — Commission 13

## Verdict

**Not Yet Demonstrated.** The matched synthetic model shows that avoided provider work can be reassigned to competing useful requests under a provider-limited, repetitive workload. It does not establish a calibrated production improvement, and the SLO gate is missed by most saturation points.

## Answers to the commission

1. **Redundant work eliminated:** in the provider-limited repetitive comparison, the minimum pair made 17 fewer initial provider requests (80 → 63); redundant provider consumption fell from 134,269 to 17,271 slot-ms in the checked-in benchmark.
2. **Capacity released:** the pair ledger reports 80,595 provider slot-ms released before additional work, under the profile's 85-second observation window.
3. **Capacity reused:** 32 additional competing logical requests completed versus the all-direct counterfactual for the pair in this benchmark run. Those requests consumed 68,666 provider slot-ms; the exact rerun values are in [results](COMMISSION-13-RESULTS.json).
4. **Sustainable throughput:** the profile-derived repetitive estimate reaches 7.44 useful RPS for the pair versus 2.35 for direct execution. This is a synthetic single-unit estimate, not an observed maximum. The pair passes the predeclared gate at only one offered point in this five-rate curve, and only 341/1,050 total curve points pass every gate.
5. **Workloads that benefited:** repetitive and some Zipfian/concurrent-duplicate populations when provider capacity is the active constraint.
6. **Workloads to bypass:** cold unique, high churn, large payload, adversarial, side-effecting, or otherwise cache-unsafe work unless separate evidence shows a benefit.
7. **Expansion:** horizontal/vertical scenarios model eight provider-limited units for direct versus three for the pair at peak demand; that is $600/month of modeled capacity cost difference. No real capacity purchase or invoice was changed.
8. **Economic value:** the hypothetical capacity value and provider costs are estimates. The study claims **$0 realized savings**.
9. **Required next:** consented replay, calibrated staging resources, operational failure/correctness testing, autoscaler validation, and invoice reconciliation.

**THE ZENITH IS NOT JUST LESS WORK. IT IS MORE USEFUL WORK FROM THE SAME CAPACITY — a plausible model result here, but not yet a production finding.**
