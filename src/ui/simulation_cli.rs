// [LAYER: UI]
//! Local synthetic simulation CLI and Commission 7-10 report formatting.

use galxai::{
    ExecutionStrategy, FaultInjectionConfig, HysteresisConfig, MechanismAttributionConfig,
    ResourceLimits, SensitivityEngine, SimulationEngine, WorkloadPattern,
};

pub fn run_simulation_cli(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let mut scenario = "mixed";
    let mut strategy_str = "full";
    let mut cost_profile_str = "balanced";
    let mut seed = 42u64;
    let mut count = 100usize;
    let mut is_compare = false;
    let mut is_all = false;
    let mut is_all_predictive = false;
    let mut is_predictive_compare = false;
    let mut is_mechanism_study = false;
    let mut is_pressure_study = false;
    let mut is_break_even_study = false;
    let mut is_composition_study = false;
    let mut is_all_composition_transitions = false;
    let mut is_tenant_study = false;
    let mut is_correctness_study = false;
    let mut is_commission11_study = false;
    let mut is_commission12_study = false;
    let mut is_commission13_study = false;
    let mut commission12_profile_path: Option<&str> = None;
    let mut commission12_replay_path: Option<&str> = None;
    let mut commission13_profile_path: Option<&str> = None;
    let mut is_json = false;
    let mut sweep_param: Option<&str> = None;
    let mut transition_name: Option<&str> = None;
    let mut composition_transition_name: Option<&str> = None;
    let mut composition_window = 20usize;
    let mut hysteresis_config = HysteresisConfig::default();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--scenario" if i + 1 < args.len() => {
                scenario = &args[i + 1];
                i += 1;
            }
            "--strategy" if i + 1 < args.len() => {
                strategy_str = &args[i + 1];
                i += 1;
            }
            "--cost-profile" if i + 1 < args.len() => {
                cost_profile_str = &args[i + 1];
                i += 1;
            }
            "--seed" if i + 1 < args.len() => {
                seed = args[i + 1].parse().unwrap_or(42);
                i += 1;
            }
            "--count" if i + 1 < args.len() => {
                count = args[i + 1].parse().unwrap_or(100);
                i += 1;
            }
            "--transition" if i + 1 < args.len() => {
                transition_name = Some(&args[i + 1]);
                i += 1;
            }
            "--composition-transition" if i + 1 < args.len() => {
                composition_transition_name = Some(&args[i + 1]);
                i += 1;
            }
            "--composition-window" if i + 1 < args.len() => {
                composition_window = args[i + 1].parse().unwrap_or(20);
                i += 1;
            }
            "--window" if i + 1 < args.len() => {
                hysteresis_config.observation_window_size = args[i + 1].parse().unwrap_or(25);
                i += 1;
            }
            "--confidence-threshold" if i + 1 < args.len() => {
                hysteresis_config.confidence_threshold = args[i + 1].parse().unwrap_or(0.70);
                i += 1;
            }
            "--cooldown-ticks" if i + 1 < args.len() => {
                hysteresis_config.cooldown_ticks = args[i + 1].parse().unwrap_or(40);
                i += 1;
            }
            "--switching-cost" if i + 1 < args.len() => {
                hysteresis_config.switching_cost_hurdle = args[i + 1].parse().unwrap_or(15.0);
                i += 1;
            }
            "--drift-threshold" if i + 1 < args.len() => {
                hysteresis_config.drift_threshold = args[i + 1].parse().unwrap_or(0.35);
                i += 1;
            }
            "--sweep" if i + 1 < args.len() => {
                sweep_param = Some(&args[i + 1]);
                i += 1;
            }
            "--compare" => is_compare = true,
            "--all" => is_all = true,
            "--all-predictive" => is_all_predictive = true,
            "--predictive-compare" => is_predictive_compare = true,
            "--mechanism-study" => is_mechanism_study = true,
            "--pressure-study" => is_pressure_study = true,
            "--breakeven-study" => is_break_even_study = true,
            "--composition-study" => is_composition_study = true,
            "--all-composition-transitions" => is_all_composition_transitions = true,
            "--tenant-study" => is_tenant_study = true,
            "--correctness-study" => is_correctness_study = true,
            "--commission11-study" => is_commission11_study = true,
            "--commission12-study" => is_commission12_study = true,
            "--commission13-study" => is_commission13_study = true,
            "--commission12-profile" if i + 1 < args.len() => {
                commission12_profile_path = Some(&args[i + 1]);
                i += 1;
            }
            "--commission12-replay" if i + 1 < args.len() => {
                commission12_replay_path = Some(&args[i + 1]);
                i += 1;
            }
            "--commission13-profile" if i + 1 < args.len() => {
                commission13_profile_path = Some(&args[i + 1]);
                i += 1;
            }
            "--json" => is_json = true,
            "--help" | "-h" => {
                print_help();
                return Ok(());
            }
            _ => {}
        }
        i += 1;
    }

    let cost_model = parse_cost_profile(cost_profile_str);
    let workload = parse_workload(scenario);

    if is_commission13_study {
        let config = if let Some(path) = commission13_profile_path {
            let contents = std::fs::read_to_string(path)?;
            serde_json::from_str::<galxai::CapacityStudyConfig>(&contents)?
        } else {
            galxai::default_capacity_study_config()
        };
        let report = galxai::run_commission13_study_with_config(seed, count, config)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidInput, error))?;
        if is_json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            println!("Commission 13 synthetic capacity liberation study");
            println!(
                "seed={} requests={} constant_cases={} saturation_points={} trace_events={}",
                report.seed,
                report.request_count,
                report.constant_demand.len(),
                report.saturation_curves.len(),
                report.provider_execution_trace.len()
            );
            println!(
                "predeclared SLO: p95 <= {}ms, errors <= {:.2}%, resource utilization <= {:.1}%",
                report.predeclared_latency_slo_p95_ms,
                report.predeclared_error_rate_slo_percent,
                report.predeclared_utilization_ceiling_percent
            );
            println!(
                "synthetic_only={} realized_savings=${:.2}; capacity value is reported separately",
                report.synthetic_only, report.economic_envelope.realized_savings_usd
            );
        }
        return Ok(());
    }

    if is_commission12_study {
        let profile = if let Some(path) = commission12_profile_path {
            let contents = std::fs::read_to_string(path)?;
            serde_json::from_str::<galxai::Commission12Profile>(&contents)?
        } else {
            galxai::Commission12Profile::default()
        };
        let replay = if let Some(path) = commission12_replay_path {
            let contents = std::fs::read_to_string(path)?;
            serde_json::from_str::<Vec<galxai::NormalizedReplayRecord>>(&contents)?
        } else {
            Vec::new()
        };
        let report = galxai::run_commission12_study_with_replay(seed, count, profile, replay)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidInput, error))?;
        if is_json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            println!("Commission 12 synthetic production-candidate study");
            println!(
                "seed={} requests/workload={} scenarios={} trace_events={}",
                report.seed,
                report.request_count,
                report.scenarios.len(),
                report.provider_execution_trace.len()
            );
            for scenario in &report.scenarios {
                println!(
                    "{}: selected={} (minimum modeled={})",
                    scenario.name,
                    scenario.selected_configuration,
                    scenario.minimum_economic_configuration
                );
            }
            println!("minimum candidate: {}", report.minimum_candidate);
            println!(
                "synthetic_only={} realized_savings_claimed=${:.2}",
                report.synthetic_only,
                report
                    .hypothetical_spend_envelope
                    .realized_savings_claimed_usd
            );
        }
        return Ok(());
    }

    if is_commission11_study {
        let report = SimulationEngine::run_commission11_study(seed, count);
        if is_json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            println!("Commission 11 synthetic production viability study");
            println!(
                "seed={} requests/population={} benchmarks={} sensitivity_points={}",
                report.seed,
                report.request_count,
                report.benchmarks.len(),
                report.sensitivity.len()
            );
            for benchmark in &report.benchmarks {
                println!("{}: provider calls {} -> {}, full bill {:.6}, baseline bill {:.6}, p95 {} -> {} ticks", benchmark.workload, benchmark.direct_provider_calls, benchmark.full_provider_calls, benchmark.full_galx.total, benchmark.direct.total, benchmark.direct_p95_latency_ticks, benchmark.full_p95_latency_ticks);
            }
            println!("$100k envelope: max DB addressable ${:.2}; modeled gross ${:.2}; GALX overhead assumption ${:.2}/month; net ${:.2}", report.economic_envelope.maximum_galx_addressable_database_spend, report.economic_envelope.gross_database_savings + report.economic_envelope.gross_other_infrastructure_savings, report.economic_envelope.galx_monthly_overhead_assumption, report.economic_envelope.net_total_savings);
        }
        return Ok(());
    }

    if is_correctness_study {
        let report = SimulationEngine::run_mechanism_correctness_suite();
        if is_json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            print_correctness_report(&report);
        }
        return Ok(());
    }

    if is_tenant_study {
        let report = SimulationEngine::run_tenant_composition_study(seed, count, &cost_model);
        if is_json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            print_tenant_composition_report(&report);
        }
        return Ok(());
    }

    if let Some(name) = composition_transition_name {
        let transition = parse_transition(name, seed, count)
            .ok_or_else(|| format!("Unknown composition transition '{name}'. Run --help."))?;
        let report = SimulationEngine::run_composition_transition_experiment(
            &transition,
            &cost_model,
            composition_window,
        );
        if is_json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            print_composition_experiment(&report);
        }
        return Ok(());
    }

    if is_all_composition_transitions {
        let names = [
            "repetitive_to_uniform",
            "uniform_to_repetitive",
            "zipfian_to_high_churn",
            "high_churn_to_zipfian",
            "bursty_to_steady",
            "steady_to_bursty",
            "single_tenant_to_multi_tenant",
            "tenant_dominance_shift",
            "small_to_large_payload",
            "low_concurrency_to_hot_keys",
        ];
        let reports: Vec<_> = names
            .iter()
            .map(|name| {
                let transition = parse_transition(name, seed, count)
                    .expect("Commission 10 transition name is registered");
                SimulationEngine::run_composition_transition_experiment(
                    &transition,
                    &cost_model,
                    composition_window,
                )
            })
            .collect();
        if is_json {
            println!("{}", serde_json::to_string_pretty(&reports)?);
        } else {
            for report in &reports {
                print_composition_experiment(report);
            }
        }
        return Ok(());
    }

    if is_composition_study {
        let report = SimulationEngine::run_composition_study_matrix(seed, count, &cost_model);
        if is_json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            print_composition_matrix(&report);
        }
        return Ok(());
    }

    if is_break_even_study {
        let report =
            SimulationEngine::run_provider_break_even_reconciliation(workload, seed, count);
        if is_json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            print_provider_break_even_report(&report);
        }
        return Ok(());
    }

    if is_pressure_study {
        let report = SimulationEngine::run_resource_pressure_matrix(MechanismAttributionConfig {
            scenario_label: format!("{} / resource-pressure", workload.name()),
            workload,
            seed,
            request_count: count,
            cost_model,
            ..Default::default()
        });
        if is_json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            print_mechanism_attribution_matrix(&report);
        }
        return Ok(());
    }

    if is_mechanism_study {
        let report = SimulationEngine::run_mechanism_attribution_matrix(seed, count, cost_model);
        if is_json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            print_mechanism_attribution_matrix(&report);
        }
        return Ok(());
    }

    if let Some(name) = transition_name {
        let scenario = parse_transition(name, seed, count).ok_or_else(|| {
            format!("Unknown transition '{name}'. Run --help for supported names.")
        })?;
        let report = SimulationEngine::run_transition_comparative_experiment_with_config(
            &scenario,
            &cost_model,
            hysteresis_config,
        );
        if is_json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            print_predictive_summary(&report);
        }
        return Ok(());
    }

    if is_predictive_compare {
        let report = SimulationEngine::run_predictive_comparative_experiment_with_config(
            workload,
            seed,
            count,
            &cost_model,
            hysteresis_config.clone(),
        );
        if is_json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            print_predictive_summary(&report);
        }
        return Ok(());
    }

    if is_all_predictive {
        let workloads = [
            WorkloadPattern::UniformRandom,
            WorkloadPattern::HighlyRepetitive,
            WorkloadPattern::Zipfian,
            WorkloadPattern::Bursty,
            WorkloadPattern::ConcurrentHotKeys,
            WorkloadPattern::MultiTenant,
            WorkloadPattern::LargePayload,
            WorkloadPattern::HighChurn,
            WorkloadPattern::Mixed,
            WorkloadPattern::Adversarial,
        ];
        for workload in workloads {
            let report = SimulationEngine::run_predictive_comparative_experiment_with_config(
                workload,
                seed,
                count,
                &cost_model,
                hysteresis_config.clone(),
            );
            if is_json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                print_predictive_summary(&report);
            }
        }
        return Ok(());
    }

    if let Some(param) = sweep_param {
        match param {
            "observation_window" | "confidence_threshold" | "switching_cost" => {
                let values: Vec<f64> = match param {
                    "observation_window" => vec![5.0, 10.0, 25.0, 50.0, 100.0],
                    "confidence_threshold" => vec![0.30, 0.50, 0.70, 0.90],
                    _ => vec![0.0, 5.0, 15.0, 30.0, 60.0],
                };
                let mut reports = Vec::with_capacity(values.len());
                for value in values {
                    let mut config = hysteresis_config.clone();
                    match param {
                        "observation_window" => config.observation_window_size = value as usize,
                        "confidence_threshold" => config.confidence_threshold = value,
                        _ => config.switching_cost_hurdle = value,
                    }
                    reports.push((
                        value,
                        SimulationEngine::run_predictive_comparative_experiment_with_config(
                            workload,
                            seed,
                            count,
                            &cost_model,
                            config,
                        ),
                    ));
                }
                if is_json {
                    println!("{}", serde_json::to_string_pretty(&reports)?);
                } else {
                    println!("\n=== PREDICTIVE POLICY SENSITIVITY: {param} ===");
                    println!(
                        "{:<12} | {:<28} | {:<14} | {:<14}",
                        "Value", "Lowest Cost Strategy", "Predictive Cost", "Decision Cost"
                    );
                    println!("{:-<12}-+-{:-<28}-+-{:-<14}-+-{:-<14}", "", "", "", "");
                    for (value, report) in &reports {
                        let predictive = report
                            .reports
                            .iter()
                            .find(|r| r.strategy == ExecutionStrategy::PredictiveHysteresis);
                        let total_cost = predictive
                            .map(|r| r.economics.total_synthetic_cost)
                            .unwrap_or(0.0);
                        println!(
                            "{:<12.2} | {:<28} | {:<14.2} | {:<14.2}",
                            value,
                            report.lowest_cost_strategy.name(),
                            total_cost,
                            report.total_decision_overhead_cost
                        );
                    }
                }
            }
            "payload_size" => {
                let sizes = [128, 256, 1024, 4096, 16384, 65536];
                let report = SensitivityEngine::sweep_payload_size(
                    workload,
                    parse_strategy(strategy_str),
                    seed,
                    count,
                    &sizes,
                );
                if is_json {
                    println!("{}", serde_json::to_string_pretty(&report)?);
                } else {
                    println!("\n=== SENSITIVITY SWEEP: Payload Size ===");
                    println!(
                        "{:<14} | {:<14} | {:<14} | {:<12} | {:<12}",
                        "Bytes", "Total Cost", "Net Savings", "p95 Ticks", "Reuse %"
                    );
                    println!(
                        "{:-<14}-+-{:-<14}-+-{:-<14}-+-{:-<12}-+-{:-<12}",
                        "", "", "", "", ""
                    );
                    for point in &report.points {
                        println!(
                            "{:<14} | {:<14.2} | {:<14.2} | {:<12} | {:<11.1}%",
                            point.parameter_value,
                            point.total_cost,
                            point.net_savings,
                            point.p95_latency,
                            point.reuse_rate
                        );
                    }
                }
            }
            "provider_cost" => {
                let multipliers = [
                    0.0, 0.0001, 0.00025, 0.0005, 0.001, 0.0025, 0.005, 0.01, 0.025, 0.05, 0.075,
                    0.1, 0.15, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0,
                ];
                let report = SensitivityEngine::sweep_provider_cost(
                    workload,
                    parse_strategy(strategy_str),
                    seed,
                    count,
                    &multipliers,
                );
                if is_json {
                    println!("{}", serde_json::to_string_pretty(&report)?);
                } else {
                    println!("\n=== SENSITIVITY SWEEP: Provider Cost Multiplier ===");
                    println!("Workload: {:?}", report.workload);
                    println!("Break-even threshold: {:?}", report.break_even_threshold);
                    println!(
                        "{:<10} | {:<12} | {:<12} | {:<10} | {:<12}",
                        "Multiplier", "Total Cost", "Net Savings", "p95 Latency", "Reuse %"
                    );
                    println!(
                        "{:-<10}-+-{:-<12}-+-{:-<12}-+-{:-<10}-+-{:-<12}",
                        "", "", "", "", ""
                    );
                    for p in &report.points {
                        println!(
                            "{:<10.2} | {:<12.2} | {:<12.2} | {:<10} | {:<12.1}%",
                            p.parameter_value,
                            p.total_cost,
                            p.net_savings,
                            p.p95_latency,
                            p.reuse_rate
                        );
                    }
                }
            }
            "cache_capacity" => {
                let caps = [4, 16, 64, 256];
                let report = SensitivityEngine::sweep_cache_capacity(
                    workload,
                    parse_strategy(strategy_str),
                    seed,
                    count,
                    &caps,
                );
                if is_json {
                    println!("{}", serde_json::to_string_pretty(&report)?);
                } else {
                    println!("\n=== SENSITIVITY SWEEP: Cache Capacity (MB) ===");
                    println!("Workload: {:?}", report.workload);
                    println!(
                        "{:<10} | {:<12} | {:<12} | {:<10} | {:<12}",
                        "Capacity MB", "Total Cost", "Net Savings", "p95 Latency", "Reuse %"
                    );
                    println!(
                        "{:-<10}-+-{:-<12}-+-{:-<12}-+-{:-<10}-+-{:-<12}",
                        "", "", "", "", ""
                    );
                    for p in &report.points {
                        println!(
                            "{:<10} | {:<12.2} | {:<12.2} | {:<10} | {:<12.1}%",
                            p.parameter_value,
                            p.total_cost,
                            p.net_savings,
                            p.p95_latency,
                            p.reuse_rate
                        );
                    }
                }
            }
            "concurrency" => {
                let concurrency_limits = [1, 2, 4, 8, 16, 32];
                let report = SensitivityEngine::sweep_concurrency(
                    workload,
                    parse_strategy(strategy_str),
                    seed,
                    count,
                    &concurrency_limits,
                );
                if is_json {
                    println!("{}", serde_json::to_string_pretty(&report)?);
                } else {
                    println!("\n=== SENSITIVITY SWEEP: Max Concurrent Slots ===");
                    println!("Workload: {:?}", report.workload);
                    println!(
                        "{:<10} | {:<12} | {:<12} | {:<10} | {:<12}",
                        "Slots", "Total Cost", "Net Savings", "p95 Latency", "Reuse %"
                    );
                    println!(
                        "{:-<10}-+-{:-<12}-+-{:-<12}-+-{:-<10}-+-{:-<12}",
                        "", "", "", "", ""
                    );
                    for p in &report.points {
                        println!(
                            "{:<10} | {:<12.2} | {:<12.2} | {:<10} | {:<12.1}%",
                            p.parameter_value,
                            p.total_cost,
                            p.net_savings,
                            p.p95_latency,
                            p.reuse_rate
                        );
                    }
                }
            }
            "storage_cost" => {
                let multipliers = [0.1, 0.5, 1.0, 2.0, 5.0, 10.0];
                let report = SensitivityEngine::sweep_storage_cost(
                    workload,
                    parse_strategy(strategy_str),
                    seed,
                    count,
                    &multipliers,
                );
                if is_json {
                    println!("{}", serde_json::to_string_pretty(&report)?);
                } else {
                    println!("\n=== SENSITIVITY SWEEP: Storage Cost Multiplier ===");
                    println!("Workload: {:?}", report.workload);
                    println!("Break-even threshold: {:?}", report.break_even_threshold);
                    println!(
                        "{:<10} | {:<12} | {:<12} | {:<10} | {:<12}",
                        "Multiplier", "Total Cost", "Net Savings", "p95 Latency", "Reuse %"
                    );
                    println!(
                        "{:-<10}-+-{:-<12}-+-{:-<12}-+-{:-<10}-+-{:-<12}",
                        "", "", "", "", ""
                    );
                    for p in &report.points {
                        println!(
                            "{:<10.2} | {:<12.2} | {:<12.2} | {:<10} | {:<12.1}%",
                            p.parameter_value,
                            p.total_cost,
                            p.net_savings,
                            p.p95_latency,
                            p.reuse_rate
                        );
                    }
                }
            }
            "failure_rate" => {
                let rates = [0.0, 0.05, 0.1, 0.2, 0.4];
                let report = SensitivityEngine::sweep_failure_rate(
                    workload,
                    parse_strategy(strategy_str),
                    seed,
                    count,
                    &rates,
                );
                if is_json {
                    println!("{}", serde_json::to_string_pretty(&report)?);
                } else {
                    println!("\n=== SENSITIVITY SWEEP: Provider Timeout Failure Rate ===");
                    println!("Workload: {:?}", report.workload);
                    println!(
                        "{:<10} | {:<12} | {:<12} | {:<10} | {:<12}",
                        "Timeout %", "Total Cost", "Net Savings", "p95 Latency", "Reuse %"
                    );
                    println!(
                        "{:-<10}-+-{:-<12}-+-{:-<12}-+-{:-<10}-+-{:-<12}",
                        "", "", "", "", ""
                    );
                    for p in &report.points {
                        println!(
                            "{:<10.2} | {:<12.2} | {:<12.2} | {:<10} | {:<12.1}%",
                            p.parameter_value,
                            p.total_cost,
                            p.net_savings,
                            p.p95_latency,
                            p.reuse_rate
                        );
                    }
                }
            }
            _ => {
                println!("Unknown sweep parameter '{param}'. Supported: provider_cost, payload_size, cache_capacity, concurrency, storage_cost, failure_rate, observation_window, confidence_threshold, switching_cost");
            }
        }
        return Ok(());
    }

    if is_all {
        println!(
            "\n==============================================================================="
        );
        println!("  ZENITH COMMISSION 7: ALL STANDARD WORKLOAD SCENARIOS (COMPARATIVE EVALUATION)");
        println!("===============================================================================");
        let workloads = [
            WorkloadPattern::UniformRandom,
            WorkloadPattern::HighlyRepetitive,
            WorkloadPattern::Zipfian,
            WorkloadPattern::Bursty,
            WorkloadPattern::ConcurrentHotKeys,
            WorkloadPattern::MultiTenant,
            WorkloadPattern::LargePayload,
            WorkloadPattern::HighChurn,
            WorkloadPattern::Mixed,
            WorkloadPattern::Adversarial,
        ];

        for w in &workloads {
            let comp = SimulationEngine::run_comparative_experiment(*w, seed, count, &cost_model);
            if is_json {
                println!("{}", serde_json::to_string(&comp)?);
            } else {
                print_comparative_summary(&comp);
            }
        }
        return Ok(());
    }

    if is_compare {
        let comp = SimulationEngine::run_comparative_experiment(workload, seed, count, &cost_model);
        if is_json {
            println!("{}", serde_json::to_string_pretty(&comp)?);
        } else {
            print_comparative_summary(&comp);
        }
        return Ok(());
    }

    // Run single experiment
    let strat = parse_strategy(strategy_str);
    let baseline_cost = if strat != ExecutionStrategy::DirectExecution {
        let direct_baseline = SimulationEngine::run_experiment(
            "direct_baseline",
            ExecutionStrategy::DirectExecution,
            workload,
            seed,
            count,
            &cost_model,
            ResourceLimits::default(),
            FaultInjectionConfig::default(),
            None,
        );
        Some(direct_baseline.economics.total_synthetic_cost)
    } else {
        None
    };

    let report = SimulationEngine::run_experiment(
        scenario,
        strat,
        workload,
        seed,
        count,
        &cost_model,
        ResourceLimits::default(),
        FaultInjectionConfig::default(),
        baseline_cost,
    );

    if is_json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print_single_report(&report);
    }

    Ok(())
}

#[path = "simulation_cli_helpers.rs"]
mod helpers;
use helpers::*;
