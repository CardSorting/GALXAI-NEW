<!-- [LAYER: UI] -->
# Commission 15 — Final Claim Validation

## A. Verdict on the inventor’s analysis

**Partially correct but conflates measurements.** Commission 13 contains one strong, matched synthetic example in which a selective policy retains the job completions of the full policy while using a lower modeled GALX overhead charge, and optimized execution completes substantially more logical requests than direct execution. But the claimed percentages do not describe those results correctly:

- In the best-matched selective-versus-full comparison, selective has **4.37% higher modeled net direct savings**, not a loss of less than 5%. Its provider savings and completion count are the same as full GALX in that row.
- Selective completes **32 more competing requests** than direct. That is 40% of the 80 offered requests, but it is **457.1% more competing completions** than direct’s baseline of 7, and total completions rise by **426.7%** (15 to 79). No relative-to-direct job-count denominator in this row yields “30–40% more jobs.”
- The optimized result misses the stated p95, failure/deadline, and utilization gates. It is not evidence of 30–40% more *accepted* useful throughput.

The capacity mechanism is plausible and visible in the model. The compound executive claim is not supported as written, nor is it a production result.

## B. Quantitative reconstruction

### Matched provider-limited comparison

The primary source is the `repetitive_vs_cold_unique` row in [Commission 13 results](COMMISSION-13-RESULTS.json), seed 42, profile `provider_limited`, with 40 repetitive target requests and 40 cold-unique competing requests. The same benchmark row contains all six configurations:

| Configuration | Target completions | Cold competitors completed | Total completed | Provider attempts started | p95 | Provider utilization | Extra competitors vs direct |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Direct | 8/40 | 7/40 | 15/80 | 71 | 6,000 ms | 99.63% | 0 |
| JoyRide | 40/40 | 39/40 | 79/80 | 68 | 5,111 ms | 93.96% | 32 |
| Single-flight | 8/40 | 7/40 | 15/80 | 71 | 6,000 ms | 99.63% | 0 |
| JoyRide + single-flight | 40/40 | 39/40 | 79/80 | 68 | 5,111 ms | 93.96% | 32 |
| Full GALX | 40/40 | 39/40 | 79/80 | 68 | 5,142 ms | 93.96% | 32 |
| Selective GALX | 40/40 | 39/40 | 79/80 | 68 | 5,110 ms | 93.96% | 32 |

The “less than 5%” figure has no defined optimization-performance metric in Commissions 7–14. If it means the closest available selective-versus-full economic proxy, the arithmetic is:

| Measure | Full GALX | Selective GALX | Selective difference vs full |
| --- | ---: | ---: | ---: |
| Modeled provider savings | $0.076594 | $0.076594 | 0% |
| Modeled GALX cost | $0.006160 | $0.003080 | 50% lower |
| Modeled net direct savings | $0.070434 | $0.073514 | **+$0.003080 / +4.37%** |
| Total useful completions | 79 | 79 | 0% |
| Additional competing completions vs direct | 32 | 32 | 0% |

The denominator for +4.37% is full GALX net direct savings: `($0.073514 − $0.070434) / $0.070434`. These are synthetic modeled dollar values, not realized savings. On the completion and provider-savings measures, selective does not sacrifice performance in this case; on the modeled net-savings measure, it is modestly higher because the model assigns it half the GALX cost. The data do not establish a general “less than 5% sacrifice.”

The job-count arithmetic is:

- Cold competitors: `39 − 7 = 32` additional; relative to direct’s 7, `32 / 7 = 457.1%` more.
- All logical requests: `79 − 15 = 64` additional; relative to direct’s 15, `64 / 15 = 426.7%` more.
- The often tempting `32 / 80 = 40%` expresses the added competitor count as a share of all offered requests. It is not a relative increase over direct. Cold-job completion rises from `7/40 = 17.5%` to `39/40 = 97.5%`; total completion rises from `15/80 = 18.75%` to `79/80 = 98.75%`.

These are successful logical completions, not provider calls. Direct starts 71 provider attempts from 80 initial requests; optimized configurations start 68 attempts from 63 initial requests. Retries mean the initial-dispatch reduction of 17 is not a 17-attempt reduction. In this run, redundant provider slot-time falls from 134,269 to 17,271 ms, while total provider service time falls from 169,372 to 159,737 ms.

### Released capacity and acceptance gates

The saved machine ledger attributes **80,595.4 provider slot-ms** as released and **68,666.4 slot-ms** to additional useful work, leaving **11,929.0 slot-ms** by subtraction. Separately, the provider resource ledger records **10,263 slot-ms of unused headroom**; that field is not the same quantity as the release-minus-reassignment residual. These are modeled allocations, not observed provider reservations. The Commission 13 prose and Commission 14 brief instead report 80,251 released and 68,568 consumed; [the discrepancy note](COMMISSION-14-LEDGER-DISCREPANCY.md) preserves both pairs. The values are not silently reconciled here.

The machine ledger records zero provider-slot GALX overhead for this row, while recording 7.2 CPU-ms and 14.746 billion byte-ms of cache retention for selective, versus 14.4 CPU-ms and 29.491 billion byte-ms for full GALX. The synthetic `galx_cost` line is also halved ($0.003080 versus $0.006160); it is a separate model charge, not an invoice. These overhead measures should not be collapsed into released provider capacity or useful completions.

Selective’s p95 is 5,110 ms, above the 3,000 ms limit; its modeled provider utilization is 93.96%, above 85%. The row records 1 failed-or-deadline request among 80, or 1.25%; the result therefore does not meet the 1% combined failure/deadline gate used by the simulator. The row’s `saturation_gate_passed` is false. These gates mean the additional requests are completions in the model, but not completions under the full acceptance criteria.

### Window and run comparability

The configurations are matched within the same seed-42 synthetic benchmark, workload, profile, arrival pattern, and modeled horizon. However, the result metadata says `observation_window_ms: 60000`, while the evaluator derives the constant-demand row’s effective horizon from the request schedule plus deadline. At 0.5 RPS, the 40 target arrivals span 78 seconds; the 40 competing arrivals are phase-shifted and span through 79 seconds; adding the 6-second request deadline gives an **85-second** accounting horizon. The reported useful throughputs confirm that denominator: `15/85 = 0.1765 RPS` and `79/85 = 0.9294 RPS`. The run’s provider capacity of 170,000 slot-ms also corresponds to two slots over 85 seconds.

Thus the direct and optimized rows share a common matched horizon, but it is not the declared 60-second observation window. The discrepancy should be corrected in any future benchmark rerun. The package has a common seed, not a separately recorded run ID or repeated trial series; it is a matched deterministic simulation, not a synchronized production observation. See [the evaluator](../src/core/simulation/capacity_study/executor.rs) and [arrival generator](../src/core/simulation/capacity_study/runner.rs).

The saturation curves are separate increasing-demand cases. Their profile-derived sustainable-rate values (2.35 RPS direct and up to 7.44 RPS for the pair) are estimates, not observed maximum throughput. In the provider-limited repetitive curve, direct passes 0/5 offered-load points and the pair 1/5; across the entire sweep selective passes 61/175, full GALX 44/175, and direct 69/175. Those point counts are not a substitute for either percentage in the claim. Commission 12’s separate “≤5%” thresholds concern p95 regression and retry amplification, not a measured selective-optimization sacrifice. Its 100-submission concurrent-duplicate replay is a different workload and setup, so it cannot supply the missing denominator for this claim. The Commission 7–12 reports and machine-readable studies contain no matched result stating the claimed pair of percentages.

## C. Causal interpretation

The modeled causal path is coherent: repeated target work can use JoyRide reuse; the selective policy sends the cold-unique competing population directly; avoided provider work leaves provider slot-time available; and the scheduler allocates modeled capacity to 32 more competing completions. This is a reasonable explanation for the synthetic result, not an independently observed provider reservation or a production throughput rate.

In this repetitive-versus-cold row, JoyRide, the pair, full GALX, and selective GALX all complete the same 79 jobs and each records 32 additional competitors over direct. The extra jobs therefore demonstrate the benefit of optimized repeated target work under this modeled bottleneck; they do not show that selective composition completed more jobs than full GALX or the pair. Selective’s direct bypass instead reduces modeled GALX overhead for the cold competitor path.

Selective is not consistently within 5% of full across the workload matrix. In `bursty_vs_mixed`, selective completes 62 jobs versus full’s 65 and has 16.2% lower modeled net direct savings ($0.079404 vs $0.094764). In `large_payload_vs_mixed`, it completes 59 versus 70 and shifts modeled net savings from −$0.072984 to −$0.099100. Conversely, in `multi_tenant_write_vs_high_churn`, its modeled net savings are 5.36% higher than full. These are workload-specific modeled outcomes, not an aggregate sacrifice rate. The [Commission 13 findings](COMMISSION-13-RESEARCH-FINDINGS.md) and [Commission 14 synthesis](COMMISSION-14-RESEARCH-SYNTHESIS.md) appropriately retain those conditional limits.

## D. Presentation assessment

The actual 17-slide [Commission 14 deck](../deliverables/THE-ZENITH-Commission-14.pptx) does **not** state “less than 5%” or “30–40% more jobs,” so it does not directly repeat the unsupported percentages. Slides 7–9 show the direct baseline, +32 cold completions, the modeled capacity ledger, and the latency-gate miss. Slides 11, 14, and 15 disclose resource limits, evidence boundaries, and the lack of production validation. Slide 17 preserves the conflicting capacity-ledger values.

The capacity finding is present but the selective trade-off is not explicit enough for an executive to validate. Slide 7 labels its optimized comparison “JoyRide or pair,” rather than showing selective and full side by side; it does not show total completions (15 to 79) or the denominator behind +32. No slide compares selective’s $0.073514 modeled net savings with full GALX’s $0.070434. A concise additional visual should show Direct, Full, and Selective in the same row, distinguish +32/80 offered requests from the relative increase over direct’s 7 competing completions, state the 85-second effective horizon and the 60-second metadata mismatch, and mark all three acceptance gates as failed. The existing deck’s production caveats should remain visible.

## E. Recommended wording

> In Commission 13’s seed-42 synthetic provider-limited comparison, selective GALX and full GALX each completed 79 of 80 logical requests over the model’s 85-second evaluation horizon, versus 15 for direct execution. Selective completed 32 more cold-unique competing requests than direct (39 versus 7); that is 32 additional jobs, not 30–40% more than baseline. Selective’s modeled net direct savings were 4.37% higher than full GALX in this case ($0.073514 versus $0.070434), with equal provider savings and completions. The run missed the 3-second p95, 1% failure/deadline, and 85% utilization gates. This is a workload-specific simulation result, not production evidence.

If a shorter slide headline is needed: **“In one synthetic provider-bound case, selective matched full-GALX completions with lower modeled overhead and enabled 32 additional competing completions; the run still failed the service gates.”**
