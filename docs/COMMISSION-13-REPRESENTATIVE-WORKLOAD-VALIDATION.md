<!-- [LAYER: UI] -->
# Commission 13 Representative Workload Validation

Synthetic populations cover repetitive, uniform/cold, Zipfian, concurrent hot-key duplicates, bursty, high churn, large payload, mixed traffic, and multi-tenant write-heavy behavior. The large-payload profile routes requests above 64 KiB to a separate provider pool; the write-heavy multi-tenant population marks four tenants with side effects so reuse can be rejected by existing candidate logic.

No consented replay, staging telemetry, or production trace was available to calibrate this run. The profile and results are explicitly synthetic. Commission 12's payload-free replay schema provides a starting point, but Commission 13 does not yet accept replay records as a capacity input.

Before claiming representative performance, map consented traces to arrival rates, safe identity reuse, payload-size distributions, tenant concentration, read/write mix, provider retries, and failure windows. Keep raw prompts, credentials, and user payloads out of replay artifacts. Compare synthetic, calibrated, staging, and production results as separate evidence classes.
