<!-- [LAYER: UI] -->
# Commission 11 Workload Distribution and Sensitivity

## Population generator

`SyntheticWorkloadPopulation` exposes key reuse, arrival interval, concurrency, payload scale, tenant concentration, read/write mix, provider-price multiplier, timeout rate, and phase-transition fraction. `materialize_population` deterministically transforms the existing Mixed generator; provider price and failure assumptions are passed into the profile and fault injector. The seed and every parameter are present in [results JSON](COMMISSION-11-RESULTS.json).

| Population | Reuse | Arrival / concurrency | Payload | Read share | Provider multiplier / timeout | Phase change |
|---|---:|---:|---:|---:|---:|---:|
| cold_unique | 0.00 | 1.0 / 1.0 | 1× | 0.80 | 1× / 0% | 0% |
| repetitive_midpoint | 0.90 | 1.0 / 1.0 | 1× | 0.80 | 1× / 0% | 0% |
| burst_large_payload | 0.55 | 0.35 / 2.5 | 5× | 0.80 | 1× / 0% | 0% |
| multi_tenant_write_heavy | 0.65 | 1.0 / 1.0 | 1× | 0.30 | 1× / 0% | 0% |
| provider_expensive_faulted | 0.75 | 1.0 / 1.0 | 1× | 0.80 | 4× / 8% | 0% |
| phase_transition | 0.80 then unique | 1.0 / 1.0 | 1× | 0.80 | 1× / 0% | final 50% unique |

An additional untransformed Mixed replay anchors the Commission 10 comparison. Tenant concentration generates a dominant tenant and additional synthetic tenants; a configurable contention coefficient and multiplier are applied in cost translation.

## Observed synthetic results

At seed 42 and 100 requests, direct-to-Full-GALX provider attempts were: cold unique 100→100; repetitive 100→44; burst/large payload 100→95; multi-tenant/write-heavy 100→100; expensive/faulted 100→87; phase transition 100→82. Full GALX was cheapest among the tested static configurations for repetitive, burst/large, expensive/faulted, phase-transition, and Mixed replay cohorts. Direct was cheapest for cold unique and multi-tenant/write-heavy.

The high-payload burst cohort does **not** reproduce JoyRide/Single-flight synergy: Single-flight-only and their combination have essentially equal modeled cost, while JoyRide-only adds overhead without reducing provider attempts. This contradicts a broad reading of the prior Commission 10 interaction result under this particular profile/population. The original Mixed cohort still favors their combination.

The sensitivity surface crosses six cohorts with three billing models, three capacity sizes, three provider-price multipliers, two downsize settings, and three database spend shares. Results locate conditions in this synthetic parameter grid only. No estimate of how common any cohort is in production is made.
