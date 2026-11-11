<!-- [LAYER: UI] -->
# Commission 12 Provider Execution Validation

## Model

The runner takes provider attempts from matched Commission 7–11 simulations and schedules them through one global FIFO capacity shared by all tenant pseudonyms. The checked-in profile uses 8 concurrent slots, 600 requests/minute, 900 ms service baseline, up to 600 ms seeded jitter, 1,200 tokens/second, 3% throttling, 2% partial failures, an 8 second provider timeout, a 3 second queue deadline, and up to two exponential-backoff retries. These are tunable experiment settings, not a provider account’s limits.

The model records queue wait, execution time, p50/p95/p99 provider latency, throughput, concurrency, queue cancellations, throttles, timeouts, retries, partial failures, and provider work that continues after a client timeout. It charges each started attempt at the full estimated input and output token amount, including failed and throttled attempts. This avoids assuming that a failed attempt is free.

## Selected result examples

Seed 42, 100 synthetic requests per workload. “Started avoided” compares provider requests that actually started in the model; queue cancellations are reported separately.

| Workload | Selected candidate | Started by direct / selected | Started avoided | Queue wait avoided | Modeled monthly net |
| --- | --- | ---: | ---: | ---: | ---: |
| Highly repetitive | JoyRide + single-flight | 45 / 3 | 42 | 97,584 ms | $2,579.57 |
| Concurrent duplicates | JoyRide + single-flight | 44 / 5 | 39 | 102,921 ms | $2,509.97 |
| Cold unique | Direct | 44 / 44 | 0 | 0 ms | $0.00 |
| High churn | Direct | 43 / 43 | 0 | 0 ms | $0.00 |
| Large payload | JoyRide | 67 / 53 | 14 | 28,450 ms | $911.06 |
| Mixed production-like | Single-flight | 53 / 50 | 3 | 8,596 ms | $81.24 |

The queue cancellations in the direct 100-request batches show that the chosen queue deadline and capacity are intentionally constrained. They are not evidence that a real provider would reject those requests. Full precision, per-attempt outcomes, and all six candidates are in the JSON.

## Limits

No real provider call, measured latency distribution, provider-side rate-limit response, cancellation acknowledgement, or account-specific invoice was collected. Request and token counts are synthetic unless a consented normalized replay is supplied. The current simulator uses global FIFO sharing, not provider-specific tenant fairness. A controlled adapter trial must replace these assumptions before production claims can be made.
