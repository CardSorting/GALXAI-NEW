<!-- [LAYER: UI] -->
# Commission 12 Operator Runbook

## Reproduce the default study

```bash
bash bin/commission12-benchmark.sh
```

The command writes `docs/COMMISSION-12-RESULTS.json` and `docs/COMMISSION-12-EXECUTION-TRACE.json` using seed 42, 100 requests, and the checked-in profile.

Equivalent CLI invocation:

```bash
cargo run -- simulate --commission12-study --seed 42 --count 100 \
  --commission12-profile docs/COMMISSION-12-PROFILE.json --json
```

## Run a normalized replay

Prepare a consented JSON array with only the fields in `NormalizedReplayRecord`. Do not include prompt/response content or secrets. Then run:

```bash
cargo run -- simulate --commission12-study --seed 42 --count 100 \
  --commission12-profile docs/COMMISSION-12-PROFILE.json \
  --commission12-replay /path/to/replay.json --json
```

Unknown extra fields are rejected. Request, tenant, and identity labels are hashed again before entering the output. Unknown freshness and side-effecting work bypass reuse.

## Customize the provider profile

Copy `docs/COMMISSION-12-PROFILE.json` and replace the provider schedule, provider capacity, D1/R2 prices, monthly baseline usage, request mix, and GALX cost assumptions with account-specific values. Preserve price source URLs and update check dates. The CLI validates finite nonnegative rates, positive capacities, bounded failure probabilities, and nonzero reference volumes.

## Interpret the output

- `initial_provider_requests` is model input demand from the simulator.
- `provider_requests_started` counts requests that started in the queue model, including retries.
- `provider_requests_avoided` compares started calls against Direct; it is still simulated.
- `queue_cancellations` never count as GALX savings.
- `retry_cost_usd` assumes all started retry tokens are billed.
- `net_savings_vs_direct_usd` is a configured reference-month model, not an invoice result.
- `realized_savings_claimed_usd` for the $100k envelope remains zero.

Run `npm run verify` after code changes. Do not use this research report to enable a production canary; the deployment assessment lists the missing gates.
