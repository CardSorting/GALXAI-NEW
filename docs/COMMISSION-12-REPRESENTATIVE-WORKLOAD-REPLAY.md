<!-- [LAYER: UI] -->
# Commission 12 Representative Workload Replay

## Workloads in the reproducible suite

The fixed suite includes highly repetitive, Zipfian, concurrent duplicate, cold unique, high churn, write-heavy multi-tenant, large-payload, mixed production-like, and burst/transition scenarios. They vary identity reuse, arrival timing, concurrency, payload size, tenant mix, write/side-effect share, and phase behavior. They are designed cases, not a frequency distribution or claim about industry prevalence.

No consented production trace was supplied for this pass. The machine-readable run therefore marks itself `synthetic_only` and includes a normalized synthetic sample to demonstrate the replay format.

## Normalized replay input

Prepare a JSON array of `NormalizedReplayRecord` objects and run:

```bash
cargo run -- simulate --commission12-study --seed 42 --count 100 \
  --commission12-profile docs/COMMISSION-12-PROFILE.json \
  --commission12-replay /path/to/consented-normalized-replay.json --json
```

Each record contains only a pseudonymous request ID, tenant pseudonym, identity digest, arrival time, token and byte counts, cache-safety flag, side-effect flag, bounded freshness class, and workload label. The deserializer rejects unknown fields, including raw prompt or response content. IDs are hashed again before they enter the report. The loader rejects duplicate request IDs, empty identifiers, oversized records, and more than 10,000 requests.

Use only consented data. Remove payloads, secrets, account identifiers, and direct identifiers before conversion. Preserve the arrival ordering and token/byte counts needed to reproduce execution. Use `immutable`, `versioned`, or a `bounded_<duration>` freshness label only when the application contract justifies it. Unknown freshness, side effects, and unsafe cache classes bypass reuse.

Replay results remain matched model comparisons. They do not measure a live provider bill, and shadow observation is not counted as avoided work.
