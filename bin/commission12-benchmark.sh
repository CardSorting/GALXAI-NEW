#!/usr/bin/env bash
# [LAYER: UI]
set -euo pipefail
cd "$(dirname "$0")/.."

cargo run --quiet -- simulate --commission12-study --seed 42 --count 100 \
  --commission12-profile docs/COMMISSION-12-PROFILE.json --json \
  > docs/COMMISSION-12-RESULTS.json
node -e 'import fs from "node:fs"; const report=JSON.parse(fs.readFileSync("docs/COMMISSION-12-RESULTS.json","utf8")); fs.writeFileSync("docs/COMMISSION-12-EXECUTION-TRACE.json", JSON.stringify({seed:report.seed, profile:report.profile, scenarios:report.scenarios.map(s=>s.name), attempts:report.provider_execution_trace}, null, 2)+"\n");'
