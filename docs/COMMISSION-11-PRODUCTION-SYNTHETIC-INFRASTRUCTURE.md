<!-- [LAYER: UI] -->
# Commission 11 Production-Style Synthetic Infrastructure

## Model boundary

`SyntheticInfrastructureProfile` replaces a single abstract cost total with configurable resource and billing categories. Its defaults are illustrative coefficients for this repository, not cloud-provider prices or a production capacity recommendation.

| Dimension | Default assumption | Modeled effect |
|---|---:|---|
| Billing | Hybrid, 40% request-based / 60% provisioned | Separates operation charges from capacity charges |
| Database reads / writes / commits | $0.35 / $1.20 / $0.50 per million | Variable transaction charges |
| Database minimum / capacity | $15 monthly minimum; 4 units at $120/unit-month | Minimum charges and fixed capacity; 500 ops/s per unit |
| Database write amplification | 1.0× | Multiplies billed database writes |
| Provider invocation | $18 per thousand calls | Charges attempts and configured recovery overhead |
| Provider behavior assumptions | 850 ms; 120 calls/s; concurrency 64; 4 KiB response | Rate/concurrency saturation diagnostics and response transfer |
| Network / connection | $0.08/GB; $0.015 per thousand requests | Ingress, egress, configured response-size delta and connection setup |
| CPU / memory | $0.04/core-hour; $0.006/GB-hour | Synthetic CPU units, serialization, measured memory-time and modeled GALX resource overhead |
| Persistent storage | $0.025/GB-month; 1.0× write amplification | Peak retained bytes plus object writes |
| GALX service overhead | $75/month plus 0.0008 CPU-seconds and 0.12 MiB for 1 second per request | Fixed and per-request overhead, allocated by the reference monthly request volume |
| Tenant contention | 1 tenant by default; configurable contention coefficient | Adds an explicit noisy-neighbor cost term to multi-tenant populations |

The reference scale is 1,000,000 requests/month. One synthetic CPU unit is calibrated as one millisecond. Simulator ticks are converted at 100 ticks/second for the cost calculations. These are bookkeeping conventions, not measured machine behavior.

## Billing equations

- Request-based database cost = read, amplified write, and commit charges, plus the allocated minimum monthly charge.
- Provisioned database cost = configured capacity units × monthly unit charge × sample share. With `allow_provisioned_downsize`, observed demand can reduce unit count down to one; demand beyond configured units is flagged as saturation.
- Hybrid billing applies `hybrid_variable_share` to request charges and the remainder to provisioned charges.
- Provider cost follows invocation attempts; recovery operations add the configured retry multiplier cost.
- Network cost uses measured bytes plus the configured provider-response-size increase over the simulator's 1 KiB response baseline.
- GALX fixed and per-request costs are separate from measured CPU/memory costs so the hypothetical economic envelope subtracts overhead exactly once.

`database_minimum_monthly_charge`, provisioned capacity, retained storage and the GALX fixed charge mean that reduced operation counts do not guarantee a lower bill. `test_82` checks the fixed-capacity case.

## Deliberate limitations

Provider response latency, rate limits, and concurrency caps are reported as assumptions/saturation checks; they do not drive event scheduling. Database throughput pressure is likewise a calculated boundary rather than queue simulation. Tenant contention is an explicit price coefficient, not a noisy-neighbor scheduler. WAL durability and CAS correctness remain deterministic in-memory harnesses. Production calibration requires deployment-specific telemetry and verified price inputs.
