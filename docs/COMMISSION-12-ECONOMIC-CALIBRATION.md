<!-- [LAYER: UI] -->
# Commission 12 Economic Calibration

## Published usage prices

The default provider schedule uses OpenAI API GPT-6.1 Sol standard rates checked on 2026-11-11: $2 per million input tokens and $10 per million output tokens. The configurable profile records the source and check date. Account agreements, speed tiers, regional processing uplifts, cached-token use, and actual token usage can change the realized amount. See the [official API pricing page](https://developers.openai.com/api/docs/pricing).

The default D1 paid schedule uses the published first 25 billion monthly read rows and first 50 million monthly written rows included, then $0.001 per million rows read, $1 per million rows written, and $0.75/GB-month after 5 GB. D1 has scale-to-zero compute rather than provisioned capacity. See [Cloudflare D1 pricing](https://developers.cloudflare.com/d1/platform/pricing/).

The R2 profile uses standard storage at $0.015/GB-month, Class A at $4.50/million, Class B at $0.36/million, and zero Internet egress. See [Cloudflare R2 pricing](https://developers.cloudflare.com/r2/pricing/).

## Calibration boundary

These published rates are real schedule inputs. Provider concurrency, RPM, latency, failure rates, request token mix, D1 rows per simulated operation, monthly baseline usage, retained data, the $75 GALX monthly fixed cost, GALX CPU/memory, coordination, serialization/hashing, and network cost remain configurable assumptions. The default CPU, memory, and network rates were carried from the prior illustrative laboratory model; they are not sourced invoices.

The report computes usage charges at one configured reference volume of one million requests/month by scaling each 100-request synthetic replay. This is a modeled monthly scenario, not a forecast. No annual extrapolation is made. A supplied replay can replace the synthetic request distribution, but only measured billing exports and deployment telemetry can establish actual bill impact.

The $100,000 envelope is preserved as an independent hypothesis: $50,000 database and $50,000 other spend; maximum hypothesized database coverage is $22,500; unresolved waste is $4,000–$7,500. Commission 12 claims **$0 realized savings** against that hypothetical envelope. The modeled profile-level cost reduction is reported separately and does not imply that 45% coverage is supported.

## Cost attribution

Provider charges include all started attempts, retries, and estimated output usage for failures. D1 charges apply only to rows beyond the configured monthly included quantity. Storage is billed separately from reads and writes. R2 read/write operations and retention are separate. Gross savings remove modeled provider/database/storage/network cost reductions; net savings also subtract the configured GALX compute, memory, coordination, and fixed monthly overhead assumptions.
