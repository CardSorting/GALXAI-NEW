<!-- [LAYER: UI] -->
# Commission 13 Capacity Liberation Model

For each resource and capacity window, the ledger enforces:

`provisioned = useful + redundant + GALX overhead + unused headroom`

Useful and redundant work are split using logical completion plus causal provider, database, and network events. GALX cache lookup CPU, retained cache memory, metadata transfer, and Full GALX storage operations are attributed as overhead. Additional useful consumption is a subset of useful consumption and is reported separately. If demand exceeds the provisioned limit, the ledger scales its terms proportionally so the conservation identity still holds.

The benchmark records provider slot milliseconds, CPU core milliseconds, database operations, network bytes, cache byte milliseconds, and storage operations. Each row includes released capacity versus direct execution, unused headroom, additional work consumption, utilization, and identity error.

The unit is resource-specific. Provider slot time does not become CPU or database capacity. Provider release is calculated before subtracting additional competing work, so release and reuse remain visible at the same time.

This is a conservation model, not an operating-system or cloud billing meter. The CPU, database, network, memory retention, and storage paths use synthetic service coefficients. See the raw resource ledgers in [results](COMMISSION-13-RESULTS.json).
