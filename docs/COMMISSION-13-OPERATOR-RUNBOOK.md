<!-- [LAYER: UI] -->
# Commission 13 Operator Runbook

Run the deterministic offline benchmark from the repository root:

```bash
bash bin/commission13-benchmark.sh
```

This uses seed 42, 40 requests per population, and `docs/COMMISSION-13-PROFILE.json`. It writes:

- `docs/COMMISSION-13-RESULTS.json`
- `docs/COMMISSION-13-EXECUTION-TRACE.json`
- `docs/COMMISSION-13-SATURATION-CURVES.json`

For a smaller or customized study:

```bash
cargo run -- simulate --commission13-study --seed 42 --count 24 \
  --commission13-profile docs/COMMISSION-13-PROFILE.json --json
```

The trace is payload-free and marks `synthetic_only`. Do not interpret its modeled service rates as a live provider contract. To regenerate the two extracted artifacts from an existing results file, run `node bin/commission13-extract.mjs <results.json> docs`.
