<!-- [LAYER: UI] -->
# COMMISSION 15 — DECK FINDINGS REVIEW: What Did We Actually Discover?

## Mission

Stop centering the review on whether the inventor's original "less than 5% loss / 30–40% more jobs" interpretation was mathematically correct.

That question has been investigated.

The priority now is to identify the **actual empirical findings across Commissions 7–14**, determine which discoveries are most significant, and assess whether the finished Zenith Report deck communicates them effectively.

The concern is that we may have become so focused on correcting the interpretation of individual percentages that we are underrepresenting the significance of what the experiments actually demonstrated.

Do not change the research, invent new findings, or create another commission. This is an editorial and analytical review of existing evidence.

## 1. Identify the major discoveries

Review the actual commission reports, machine-readable results, and supporting artifacts.

Identify the most important findings, including:

- **Redundant work elimination:** Where and under what workload conditions does JoyRide prevent repeat provider execution?
- **Concurrent request consolidation:** What does Single-flight contribute beyond completed-result reuse?
- **Capacity liberation:** What happened when avoided provider work released capacity under provider contention?
- **Capacity reassignment:** Why did the repetitive-versus-cold-unique experiment produce 7 competing completions under Direct versus 39 under optimized execution?
- **Selective optimization:** Where did selective composition retain the completion results of Full GALX while reducing modeled overhead?
- **Workload dependence:** Where did optimization lose to Direct execution, and what does that reveal about the machinery's appropriate operating conditions?
- **Adaptive policy limitations:** Why did workload-specific static configurations frequently outperform more sophisticated adaptive policies?
- **Resource displacement:** What happened when the provider stopped being the dominant bottleneck? Which other resources became limiting?
- **Economic attribution:** What portions of the apparent savings came from provider work, database operations, modeled overhead, and other assumptions?

Do not assume every mechanism is equally important. Rank discoveries by evidentiary strength and significance.

## 2. Investigate the capacity-reassignment finding

Give this finding particular attention.

In Commission 13's matched synthetic provider-limited comparison:

| Measure | Direct | Selective GALX |
|---|---:|---:|
| Target completions | 8/40 | 40/40 |
| Cold-unique competing completions | 7/40 | 39/40 |
| Total successful completions | 15/80 | 79/80 |
| Provider attempts started | 71 | 68 |
| p95 latency | 6,000 ms | 5,110 ms |

Explain what this experiment actually demonstrates.

In particular, distinguish:
- Improving execution efficiency on the requests receiving optimization.
- Releasing capacity on a shared constrained resource.
- Reassigning that capacity to a different population of requests.
- Increasing total successful logical completions.
- Meeting actual service acceptance criteria.

The striking observation is that optimization of repetitive requests coincided with substantially more cold-unique competing requests completing. Explain why this is significant without claiming that it establishes production throughput.

Also explain that selective and Full GALX both completed 79 requests in this matched case, while selective incurred half the modeled GALX cost.

## 3. Identify what the research says about the nature of GALX

Do not assume the original product framing is necessarily the correct one.

Based on the evidence, assess whether the strongest demonstrated value is better described as:

- A caching or execution-reuse mechanism.
- A duplicate-work prevention mechanism.
- A resource-contention reduction mechanism.
- A capacity-reallocation mechanism.
- A workload-aware execution policy.
- Some combination of these.

Explain which descriptions are demonstrated, which are hypotheses, and which remain unproven.

Do not force a product category or grand theory onto the results.

## 4. Review the finished 17-slide deck

Assess whether the deck tells the actual story discovered by the research.

Specifically:

1. Does it make the distinction between eliminating redundant work and increasing useful work clear?
2. Does it explain why the cold-unique competing workload is such an important result?
3. Does it communicate the magnitude of the observed completion difference without misleading percentage claims?
4. Does it explain selective optimization's relationship to Full GALX?
5. Does it show where the optimization fails or becomes counterproductive?
6. Does it communicate that the benefits depend on the constrained resource and workload?
7. Does it adequately distinguish modeled capacity from actual provider reservations?
8. Does it preserve the failed acceptance gates and production-validation limitations?
9. Does it give the reader a coherent picture of what was discovered across all commissions, rather than presenting disconnected benchmark results?

## 5. Deliverables

Provide:

**A. The actual discoveries**

A prioritized list of the most important empirical findings, with exact source references and quantitative evidence.

**B. The significance**

Explain what these findings mean collectively. What did the experiments reveal that was not obvious at the beginning of the research?

**C. Deck assessment**

Identify which findings the existing deck communicates effectively, which are underemphasized, and which are missing.

**D. Recommended editorial improvements**

If the deck needs improvement, identify specific slides and propose precise changes. Do not rewrite the entire deck or add material simply to make it longer.

**E. Executive narrative**

Write a concise, evidence-grounded account of what the research actually discovered, suitable for a reader who has never seen the commissions.

## Constraints

- Do not alter the commission results.
- Do not manufacture a new performance claim.
- Do not conflate modeled savings with realized savings.
- Do not treat missed acceptance gates as successful production validation.
- Preserve negative results and workload-specific limitations.
- Preserve the Commission 13 ledger discrepancy.
- Do not mistake the original inventor's imprecise percentage interpretation for evidence that the underlying observation was false.
- Do not turn this into another open-ended research program.

**The central question is: What did we actually discover, and does the Zenith Report make that discovery visible?**
