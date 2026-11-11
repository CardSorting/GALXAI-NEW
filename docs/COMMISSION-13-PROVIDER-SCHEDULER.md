<!-- [LAYER: UI] -->
# Commission 13 Provider Scheduler

The deterministic discrete-event scheduler supports independent pools with concurrency ceilings, requests per second, initial burst tokens, token-rate service time, jitter, priorities, tenant fairness tie-breaking, deadlines, queue cancellation, throttles, partial failures, outages, retries, exponential backoff, and provider timeout assumptions.

Payloads above 64 KiB route to the second pool; smaller requests use the primary pool. Scheduler results include attempts, queue wait percentiles, service duration, deadline outcomes, retry and throttle counts, peak queue depth/concurrency, Jain fairness, and starvation events. Trace tenant labels are stable synthetic pseudonyms; request payloads are never included.

The scheduler is covered by deterministic concurrency/fairness and outage/retry/deadline tests in `provider_scheduler.rs`. It uses no live credentials or network calls. Failure probabilities, service times, and token prices remain profile assumptions.
