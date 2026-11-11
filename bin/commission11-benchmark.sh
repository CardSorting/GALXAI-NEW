#!/usr/bin/env bash
# [LAYER: UI]
set -euo pipefail
cd "$(dirname "$0")/.."

cargo run --quiet -- simulate --commission11-study --seed 42 --count 100 --json \
  > docs/COMMISSION-11-RESULTS.json
cargo run --quiet -- simulate --scenario repetitive --strategy full --seed 42 --count 100 --json \
  > docs/COMMISSION-11-TRACE.json
