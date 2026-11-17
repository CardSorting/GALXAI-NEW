<!-- [LAYER: UI] -->
# Commission 11 Architecture Report

## Scope

Commission 11 adds a provider-neutral billing and capacity model around the existing deterministic simulator. It preserves the production execution path and keeps the experiment offline. The model has no cloud credentials, provider clients, or billing API access.

## Components

| Zone | Files | Responsibility |
|---|---|---|
| DOMAIN | `src/domain/production_infrastructure.rs` | Billing profile and parameterized workload assumptions |
| DOMAIN | `src/domain/causal_trace.rs` | Serializable request-level causal event contract |
| DOMAIN | `src/domain/simulation/mod.rs` | Trace collection on `SimulationReport` |
| CORE | `src/core/simulation/production_study/{types.rs,runner.rs}` | Bill calculation, population generation, sensitivity and transition reconstruction |
| CORE | `src/core/simulation/engine.rs`, `engine_request_arrival.rs`, `engine_execution_complete.rs`, `events.rs` | Keep event handling below the module-size cap and instrument request/mechanism events |
| UI | `src/ui/simulation_cli.rs` | `--commission11-study` and JSON output |
| UI | `tests/acceptance.rs` | Commission 11 regression cases 81–83 |

The dependency direction remains UI → CORE → DOMAIN. Domain models have no I/O. Provider and database price assumptions are data passed to the core study, not adapters to production services.

## Execution and accounting flow

1. Seeded synthetic requests are optionally transformed into a declared workload population.
2. The existing event loop executes the selected strategy and appends trace records as cache, single-flight, provider, storage, and write-buffer events happen.
3. The study translates operation counts and resource summaries into request, provisioned-capacity, storage, network, CPU, memory, and GALX-overhead costs.
4. A fixed workload population is evaluated across three billing models, three capacity sizes, and three provider price multipliers.
5. The report separately applies the observed Mixed-workload reduction ratios to the hypothetical $100k spend envelope.

The cost translator estimates saturation from observed throughput and concurrency. Provider latency and response-size assumptions affect the bill/diagnostic layer; the legacy discrete-event scheduler does not emulate a cloud provider queue or use those assumptions to change its event timing. See the production viability assessment for why this is not production evidence.

## Reproducible artifacts

- [Benchmark, economic envelope, sensitivity and transition JSON](COMMISSION-11-RESULTS.json)
- [100-request repetitive workload causal trace](COMMISSION-11-TRACE.json)
- [Reproduction script](../bin/commission11-benchmark.sh)
- [Operator instructions](COMMISSION-11-OPERATOR-RUNBOOK.md)

All documents and data are synthetic. The values are reproducible from seed 42 and 100 requests per population; no market prevalence is inferred.
