<!-- [LAYER: UI] -->
# Commission 8: Research Findings and Economic Analysis

## Scope and method

This report summarizes local synthetic runs using seed `42`, the `Balanced` cost profile, and 100 requests per workload unless a sweep states otherwise. No production traffic or billing data was used. Each cost is a model output in synthetic units, not measured money or a claim about real deployments.

The Commission 8 matrix compares Direct Execution, Fixed Full GALX, Existing Adaptive Heuristics, Predictive Economic Policy, Predictive Policy with Hysteresis, and the future-informed Oracle Upper Bound on the same generated request stream.

## Strategy costs across Workloads A–J

Lower cost is better. Values are rounded to the nearest synthetic unit.

| Workload | Direct | Fixed Full GALX | Existing Adaptive | Predictive Economic | Predictive + Hysteresis | Oracle |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A — Uniform Random | 1,003,929 | 995,304 | 995,339 | 1,004,104 | 1,004,104 | 993,900 |
| B — Highly Repetitive | 1,003,810 | 30,483 | 30,499 | 50,615 | 190,986 | 30,482 |
| C — Zipfian | 1,003,910 | 311,743 | 311,764 | 351,993 | 402,191 | 311,622 |
| D — Bursty | 1,004,110 | 201,389 | 201,409 | 241,706 | 312,036 | 201,387 |
| E — Concurrent Hot Keys | 1,003,910 | 50,663 | 50,682 | 60,808 | 211,493 | 50,663 |
| F — Multi-Tenant | 1,004,110 | 50,864 | 50,881 | 101,224 | 221,409 | 50,864 |
| G — Large Payload | 1,035,922 | 911,840 | 911,882 | 925,920 | 967,688 | 894,752 |
| H — High Churn | 1,004,186 | 1,006,810 | 1,006,845 | 1,004,361 | 1,004,361 | 1,004,186 |
| I — Mixed | 1,004,941 | 262,519 | 262,539 | 292,785 | 683,539 | 262,429 |
| J — Adversarial | 1,004,110 | 301,188 | 301,210 | 331,564 | 541,828 | 301,175 |

Predictive Economic was more expensive than Existing Adaptive on nine of the ten stable workloads. On High Churn, prediction reduced the cost relative to both fixed and existing adaptive optimization by choosing fewer optimizations, but it still cost about 175 units more than Direct Execution. This is the one workload where the new admission policy improved on the previous policies, and it also shows that identifying a better optimization policy is not enough when decision overhead remains avoidable. Hysteresis made costs materially worse in high-locality workloads because it delayed admitting profitable mechanisms and sometimes retained a policy after its estimated value changed. Overall, the predictive layer does not justify replacing the simpler policy.

The `High Churn` row is the clearest case for deliberate direct execution. Direct cost is 1,004,186 units; Predictive Economic and Predictive + Hysteresis cost about 175 units more after their decision work is included. Fixed optimization costs about 2,624 units more and Existing Adaptive about 2,659 units more.

The Oracle is only marginally cheaper than Full GALX on several workloads because the fixed stack already performs well in those synthetic distributions. Its advantage comes from future knowledge that removes some unnecessary cache checks and other admissions. It is not deployable and should not be read as a realistic forecast.

## Decision overhead and transition behavior

Across the ten 100-request workload runs, the hysteresis policy's measured decision overhead ranged from about **110 to 175 synthetic units**. It includes observation, feature extraction, classification, prediction, policy evaluations, classifier memory-time, and admitted state changes. Existing Adaptive's heuristic evaluations add about 16–42 units across the same matrix and are included in its reported total costs.

For the deterministic `Repetitive -> Uniform Random` transition, the seed-42, 100-request-per-phase run reported:

- Drift detection after 8 requests / 21 ticks.
- First policy adaptation after 22 requests / 50 ticks.
- 44 ticks attributed to unnecessary optimization and 67 ticks attributed to missed opportunities.
- 9 policy state changes.
- 60% post-transition workload classification accuracy.

For `Adversarial Oscillation`, detection took 13 requests / 29 ticks, classification accuracy was 0%, and the policy recorded 59 missed-optimization ticks. The classifier has no strong way to identify this pattern when the injected fault rate is zero; it sees changing keys and locality, not the workload's experiment label. This is a clear signal that the current class scores do not distinguish all adversarial transitions reliably.

The multi-tenant drift scenario classified 74% of post-transition windows correctly in this run. It provides tenant concentration features, but the controller still uses run-wide policy state rather than independent per-tenant admission state. Tenant-specific policy behavior remains unproven.

The unnecessary and missed intervals are based on the policy's predicted net value at each decision. They are model-attributed intervals, not a production counterfactual measurement.

## Sensitivity findings

### Provider cost

On the mixed workload, the predictive strategy's net savings remained positive at the lowest sampled provider-cost multiplier, including `0.0`, and increased with the provider multiplier. Under this model, avoided database, storage, and network operations alone outweighed the remaining overhead at the sampled zero-provider-cost point. **No provider-only break-even crossing was found in this sweep.** This result differs from the Commission 7 `0.08x` observation and shows that the threshold depends on workload, active mechanisms, and the other cost coefficients; it is not a universal rule.

### Payload size

For the large-payload workload, net savings decreased from roughly 301,445 units at 128 bytes to 236,930 units at 65,536 bytes. The increase in payload-dependent operations and resource usage reduced the benefit, even though the overall strategy remained below the direct baseline at these tested sizes.

### Hysteresis controls

For a 60-request mixed-workload sweep, observation windows of 5, 10, 25, 50, and 100 produced hysteresis total costs of approximately 402k, 432k, 512k, 432k, and 603k units. Confidence thresholds from 0.3 to 0.9 produced non-monotonic costs between about 342k and 512k units. Switching-gain hurdles from 0 to 60 changed costs only modestly (about 512k–513k). A larger window or hurdle can delay a beneficial switch, while a smaller window can react to noise. No single setting was established as generally optimal.

## Answers to the research questions

1. **How much predictive information is necessary?** In the 25-request default window, prediction lost to Existing Adaptive on nine stable workloads and improved on High Churn by turning optimizations off. It still lost to Direct Execution there by about 175 units, so a useful admission signal must also be cheap enough to justify its own cost.
2. **Can it distinguish cold from temporarily cold?** Not reliably from one short window. The repetitive-to-uniform run needed 8 requests to flag drift and 22 requests to change policy; the classifier was correct only 60% of post-transition windows.
3. **How quickly are transitions recognized?** In the tested repetitive-to-uniform case, 21 ticks to detection and 50 ticks to the first adaptation. Adversarial oscillation took 29 ticks to detect.
4. **How much value is lost while adapting?** The model attributed 44 unnecessary-optimization ticks and 67 missed-opportunity ticks to the repetitive-to-uniform case. These values are tied to the synthetic assumptions.
5. **Can independent decisions outperform Full GALX?** Yes, on High Churn the predictive policy was about 2,448 units cheaper than fixed Full GALX by declining low-value optimizations. It also beat Existing Adaptive by about 2,483 units there, although Direct Execution remained about 175 units cheaper. It lost to Full GALX on the other nine workloads. Independent mechanism ablations are still needed to identify which admission decisions produced the gain.
6. **When does prediction cost more than it saves?** The measured decision cost is small relative to provider operations in provider-heavy regimes, but it compounds with missed reuse. The predictive policies' final costs show that decision overhead plus reduced optimization benefit can outweigh any gain.
7. **Does hysteresis help?** Not in these tested settings. It reduced flapping in some cases but delayed changes and increased cost substantially for repetitive, Zipfian, bursty, hot-key, multi-tenant, mixed, and adversarial workloads.
8. **Which signals are useful?** Reuse, temporal locality, payload reuse, key concentration, and inferred concurrency are economically relevant in the model. Payload size and memory pressure change the overhead side. The adversarial result shows that fault rate and volatility alone are insufficient for every transition.
9. **How close is an implementable policy to the Oracle?** Existing Adaptive is much closer on high-locality workloads. On the repetitive workload it is about 16 synthetic units above the Oracle, while Predictive Economic is about 20,132 units above it and Hysteresis is about 160,504 units above it. On High Churn, prediction is the closest implementable strategy to the Oracle, though Direct Execution is also within the Oracle's displayed cost.
10. **When should GALX choose Direct Execution?** The high-churn case is a clear example: locality is too low to pay for the extra work. The predictive policy does not yet make that decision cheaply enough; Direct remains the best implementable choice in that run.

## Recommendation

Do not expand the predictive policy into a production execution path. Keep the current work in the synthetic lab. The evidence favors the existing heuristics today and identifies two useful next experiments: per-mechanism cost ablations, and tenant-scoped adaptation with calibrated transition tests. Both should be evaluated against the same direct, fixed, adaptive, and Oracle baselines before any added policy complexity is accepted.
