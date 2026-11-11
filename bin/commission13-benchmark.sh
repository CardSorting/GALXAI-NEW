#!/usr/bin/env bash
# [LAYER: UI]
set -euo pipefail
cd "$(dirname "$0")/.."

cargo run --quiet -- simulate --commission13-study --seed 42 --count 40 \
  --commission13-profile docs/COMMISSION-13-PROFILE.json --json \
  > docs/COMMISSION-13-RESULTS.json
node bin/commission13-extract.mjs docs/COMMISSION-13-RESULTS.json docs
