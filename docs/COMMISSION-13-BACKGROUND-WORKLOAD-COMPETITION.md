<!-- [LAYER: UI] -->
# Commission 13 Background Workload Competition

The same provider pool serves the target and a phase-shifted competing tenant. Both receive equal scheduler priority; tenant dispatch counts break ties to reduce avoidable starvation. Cases include repetitive versus cold unique, Zipfian versus high churn, bursty versus mixed, concurrent duplicates versus cold unique, large payload versus mixed, and multi-tenant write-heavy versus high churn.

In the provider-limited repetitive-versus-cold case, direct execution completed 7 competing requests. JoyRide and the minimum pair each completed 39, or 32 more than the matched all-direct counterfactual. Selective GALX completed 39 as well. The provider ledger attributes the extra work separately from released slot time. This modeled effect is a transfer to competing useful demand, not a benefit assigned only to the optimized tenant.

The cold/high-churn controls generally retain direct bypass. CPU-limited and other non-provider profiles show no universal throughput gain. Full per-tenant completions, fairness indices, queue waits, and starvation counts are included in [results](COMMISSION-13-RESULTS.json).
