<!-- [LAYER: UI] -->
# Commission 11 Economic Attribution

## $100,000 experimental envelope

The requested assumption is modeled as $50,000 database spend and $50,000 other infrastructure spend. It is not an observed customer bill or a market average.

The maximum database amount allowed by the hypothesis is 45% × $50,000 = **$22,500**. The modeled unresolved waste outside GALX coverage is shown separately as 8–15% × $50,000 = **$4,000–$7,500**. It is not counted as savings or deducted from the eligible amount.

For the seeded, untransformed Commission 10 Mixed replay, the new hybrid profile reduces billed database cost by about **0.2108%**. Applying that ratio to the hypothetical database spend yields **$105.39** gross database savings, well below the $22,500 cap. Operation counts fall from 200 to 49, but most modeled database cost is provisioned capacity and minimum charge, so the bill barely moves.

The same replay reduces modeled non-database cost by 73.93%, mainly because provider calls fall from 100 to 26 under the illustrative $18-per-thousand-call coefficient. Scaling that sample ratio to the hypothetical other $50,000 produces **$36,966.90** modeled gross savings. The model then subtracts **$75.01/month** of configured GALX overhead, yielding **$36,997.29** modeled net total savings. This is a high-sensitivity projection, not a demonstrated saving: provider cost coefficients, spend mix, and workload scale have not been calibrated to a real deployment.

## Which costs move

| Cost category | Model treatment |
|---|---|
| Provider calls | Variable; avoided calls reduce modeled provider charges |
| Database reads/writes/commits | Variable component changes with measured operations |
| Provisioned database capacity | Fixed unless explicit downsize is enabled and demand crosses a capacity boundary |
| Minimum database charge | Persists even when operations are eliminated |
| Storage | Depends on retained bytes, writes, and configured amplification |
| Network | Ingress remains; reduced provider response egress can lower the modeled transfer cost |
| CPU, memory and connections | GALX adds explicit per-request overhead; measured execution-resource cost is separate |
| BroccoliDB and CAS | May reduce writes/bytes but add queues, buffering, hashes, references, and memory |

## Sensitivity result

The JSON includes 972 points: six synthetic populations × three billing models × three provisioned capacities × three provider-price multipliers × two downsize settings × three database spend shares (25%, 50%, 75%). **648** batch bill comparisons are net-positive and **324** are neutral or negative. When the modeled reduction ratios are scaled to each hypothetical $100,000 spend split and GALX overhead is subtracted, **804/972** projections are positive, ranging from −$75.01 to $43,997.61. The split is a designed grid, not a frequency distribution. Provisioned capacity reductions only appear where downsize is enabled and the computed capacity tier changes. The 45% database bound is never forced.
