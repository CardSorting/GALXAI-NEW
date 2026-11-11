<!-- [LAYER: UI] -->
# Commission 13 Saturation and Throughput

The saturation artifact contains 1,050 points: seven capacity profiles × five workload families × six configurations × five offered rates (1, 2, 4, 8, and 12 RPS). It records logical completions, errors, p95 latency, utilization, queue depth, limiting resource, and a profile-derived one-unit sustainable-rate estimate.

The acceptance gate was declared before the run: p95 ≤ 3,000 ms, error rate ≤ 1%, and resource utilization ≤ 85%. 341 points pass all three gates. For the provider-limited highly repetitive curve, the model estimates 2.35 useful RPS for direct execution and up to 7.44 for JoyRide plus Single-flight; discrete offered-load points remain noisy and do not establish a production multiplier. The estimate is not the same as an observed maximum sustainable rate.

Across profiles, CPU, database, network, memory, and storage each become the limiting resource in their corresponding synthetic setup. In those conditions, provider call reduction alone does not guarantee higher application throughput. [Saturation points](COMMISSION-13-SATURATION-CURVES.json) retain every measurement and gate outcome.
