<!-- [LAYER: UI] -->
# Commission 13 Constant-Demand Results

The matched benchmark uses six target/background pairs across seven capacity profiles and six configurations (42 comparisons total), with 40 synthetic logical requests in each population. The provider-limited repetitive-versus-cold case is the clearest modeled capacity transfer:

| Configuration | Target completed | Competing completed | Extra competing work vs direct | p95 latency |
|---|---:|---:|---:|---:|
| Direct | 8/40 | 7/40 | 0 | 6,000 ms |
| JoyRide | 40/40 | 39/40 | 32 | 5,111 ms |
| Single-flight | 8/40 | 7/40 | 0 | 6,000 ms |
| JoyRide + Single-flight | 40/40 | 39/40 | 32 | 5,111 ms |
| Full GALX | 40/40 | 39/40 | 32 | 5,142 ms |
| Selective GALX | 40/40 | 39/40 | 32 | 5,110 ms |

Direct launched 80 initial provider requests in this case; the JoyRide and pair candidates launched 63. The pair lowered modeled redundant provider slot time from 134,269 to 17,271 slot-ms and attributed 80,595 slot-ms as released before 68,666 slot-ms was consumed by additional competing work.

These results depend on a 0.5 RPS per-population arrival assumption, six-second request deadline, and synthetic provider service. They do not pass the predeclared 3-second p95 target. The full comparison matrix, retries, and failures are in [results](COMMISSION-13-RESULTS.json).
