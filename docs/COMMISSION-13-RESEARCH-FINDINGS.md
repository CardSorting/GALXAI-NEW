<!-- [LAYER: UI] -->
# Commission 13 Research Findings

1. In the provider-limited repetitive model, the pair reduced initial provider requests from 80 to 63 and redundant provider slot time from 134,269 to 17,271 slot-ms.
2. The same run completed 32 additional cold-unique competing requests versus direct execution. The ledger attributes 80,251 slot-ms released and 68,568 slot-ms consumed by additional work.
3. The non-provider-limited profiles show why the benefit is conditional: CPU, database, network, memory, or storage can dominate, and some such cases show no additional competing throughput.
4. Workload-level selective bypass matched or improved several eligible cases while retaining direct behavior for cold, high-churn, and large-payload populations.
5. Horizontal/vertical expansion values are model estimates. The profile's capacity unit is not an observed VM, provider reservation, or invoice line.
6. No production or staging observations support a multiplier or realized savings claim.

**Verdict: Not Yet Demonstrated in a calibrated deployment.** The deterministic model demonstrates a plausible, workload-specific capacity path and identifies the experiments required to validate it. See [the Zenith report](COMMISSION-13-THE-ZENITH-REPORT.md).
