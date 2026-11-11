// [LAYER: UI]
//! Parsing and console formatting helpers for the synthetic simulation CLI.

use galxai::{
    ExecutionStrategy, SyntheticCostModel, TransitionKind, TransitionScenario, WorkloadPattern,
};

pub(super) fn parse_workload(s: &str) -> WorkloadPattern {
    let clean = s.to_lowercase().replace('-', "_");
    match clean.as_str() {
        "uniform" | "uniform_random" | "uniformrandom" | "a" => WorkloadPattern::UniformRandom,
        "repetitive" | "highly_repetitive" | "highlyrepetitive" | "b" => {
            WorkloadPattern::HighlyRepetitive
        }
        "zipf" | "zipfian" | "c" => WorkloadPattern::Zipfian,
        "bursty" | "d" => WorkloadPattern::Bursty,
        "hotkey"
        | "hotkeys"
        | "hot_key"
        | "hot_keys"
        | "concurrent_hot_keys"
        | "concurrenthotkeys"
        | "e" => WorkloadPattern::ConcurrentHotKeys,
        "multitenant" | "multi_tenant" | "tenant" | "tenants" | "f" => WorkloadPattern::MultiTenant,
        "largepayload" | "large_payload" | "payload" | "g" => WorkloadPattern::LargePayload,
        "highchurn" | "high_churn" | "churn" | "h" => WorkloadPattern::HighChurn,
        "mixed" | "i" => WorkloadPattern::Mixed,
        "adversarial" | "adv" | "j" => WorkloadPattern::Adversarial,
        _ => WorkloadPattern::Mixed,
    }
}

pub(super) fn parse_strategy(s: &str) -> ExecutionStrategy {
    let clean = s.to_lowercase().replace('-', "_");
    match clean.as_str() {
        "direct" | "direct_execution" | "directexecution" | "a" => {
            ExecutionStrategy::DirectExecution
        }
        "joyride" | "joyride_only" | "joyrideonly" | "b" => ExecutionStrategy::JoyRideOnly,
        "singleflight" | "single_flight" | "single_flight_only" | "singleflightonly" | "c" => {
            ExecutionStrategy::SingleFlightOnly
        }
        "broccolidb" | "broccoli_db" | "broccolidb_only" | "buffer_only" => {
            ExecutionStrategy::BroccoliDbOnly
        }
        "cas_only" | "content_addressed_storage" => ExecutionStrategy::CasOnly,
        "joyride_singleflight" | "joyride_single_flight" => {
            ExecutionStrategy::JoyRideSingleFlightOnly
        }
        "joyride_broccolidb" | "joyride_broccoli_db" => ExecutionStrategy::JoyRideBroccoliDb,
        "joyride_cas" => ExecutionStrategy::JoyRideCas,
        "singleflight_broccolidb" | "single_flight_broccoli_db" => {
            ExecutionStrategy::SingleFlightBroccoliDb
        }
        "singleflight_cas" | "single_flight_cas" => ExecutionStrategy::SingleFlightCas,
        "joyride_singleflight_broccolidb" | "joyride_single_flight_broccoli_db" => {
            ExecutionStrategy::JoyRideSingleFlightBroccoliDb
        }
        "broccolidb_cas" | "broccoli_db_cas" => ExecutionStrategy::BroccoliDbCas,
        "cas" | "buffering" | "cas_and_buffering" | "casandbuffering" | "d" => {
            ExecutionStrategy::CasAndBuffering
        }
        "full" | "full_galx" | "fullgalx" | "e" => ExecutionStrategy::FullGalx,
        "adaptive" | "adaptive_galx" | "adaptivegalx" | "f" => ExecutionStrategy::AdaptiveGalx,
        "predictive" | "predictive_economic" | "predictiveeconomic" => {
            ExecutionStrategy::PredictiveEconomic
        }
        "hysteresis" | "predictive_hysteresis" | "predictivehysteresis" => {
            ExecutionStrategy::PredictiveHysteresis
        }
        "oracle" | "oracle_upper_bound" | "oracleupperbound" => ExecutionStrategy::OracleUpperBound,
        _ => ExecutionStrategy::FullGalx,
    }
}

pub(super) fn parse_transition(
    name: &str,
    seed: u64,
    total_requests: usize,
) -> Option<TransitionScenario> {
    let clean = name.to_lowercase().replace('-', "_");
    let (kind, phase1_workload, phase2_workload) = match clean.as_str() {
        "repetitive_to_uniform" | "rep_to_uniform" => (
            TransitionKind::RepetitiveToUniform,
            WorkloadPattern::HighlyRepetitive,
            WorkloadPattern::UniformRandom,
        ),
        "uniform_to_repetitive" | "uniform_to_rep" => (
            TransitionKind::UniformToRepetitive,
            WorkloadPattern::UniformRandom,
            WorkloadPattern::HighlyRepetitive,
        ),
        "zipfian_to_high_churn" | "zipf_to_churn" => (
            TransitionKind::ZipfianToHighChurn,
            WorkloadPattern::Zipfian,
            WorkloadPattern::HighChurn,
        ),
        "high_churn_to_zipfian" | "churn_to_zipf" => (
            TransitionKind::HighChurnToZipfian,
            WorkloadPattern::HighChurn,
            WorkloadPattern::Zipfian,
        ),
        "bursty_to_steady" => (
            TransitionKind::BurstyToSteady,
            WorkloadPattern::Bursty,
            WorkloadPattern::UniformRandom,
        ),
        "steady_to_bursty" => (
            TransitionKind::SteadyToBursty,
            WorkloadPattern::UniformRandom,
            WorkloadPattern::Bursty,
        ),
        "hot_keys_to_cold" | "hot_to_cold" => (
            TransitionKind::HotKeysToCold,
            WorkloadPattern::ConcurrentHotKeys,
            WorkloadPattern::UniformRandom,
        ),
        "cold_to_hot_keys" | "cold_to_hot" | "low_concurrency_to_hot_keys" => (
            TransitionKind::ColdToHotKeys,
            WorkloadPattern::UniformRandom,
            WorkloadPattern::ConcurrentHotKeys,
        ),
        "single_tenant_to_multi_tenant" => (
            TransitionKind::SingleTenantToMultiTenant,
            WorkloadPattern::UniformRandom,
            WorkloadPattern::MultiTenant,
        ),
        "tenant_dominance_shift" | "dominant_tenant_shift" => (
            TransitionKind::TenantDominanceShift,
            WorkloadPattern::MultiTenant,
            WorkloadPattern::MultiTenant,
        ),
        "small_to_large_payload" => (
            TransitionKind::SmallToLargePayload,
            WorkloadPattern::UniformRandom,
            WorkloadPattern::LargePayload,
        ),
        "multi_tenant_drift" => (
            TransitionKind::MultiTenantDrift,
            WorkloadPattern::MultiTenant,
            WorkloadPattern::MultiTenant,
        ),
        "adversarial_oscillation" | "oscillation" => (
            TransitionKind::AdversarialOscillation,
            WorkloadPattern::Adversarial,
            WorkloadPattern::Adversarial,
        ),
        _ => return None,
    };
    let phase_requests = (total_requests / 2).max(5);
    Some(TransitionScenario {
        kind,
        phase1_workload,
        phase1_requests: phase_requests,
        phase2_workload,
        phase2_requests: phase_requests,
        transition_window_requests: 0,
        seed,
    })
}

pub(super) fn parse_cost_profile(s: &str) -> SyntheticCostModel {
    let clean = s.to_lowercase().replace('-', "_");
    match clean.as_str() {
        "provider" | "provider_expensive" => SyntheticCostModel::provider_expensive(),
        "network" | "network_expensive" => SyntheticCostModel::network_expensive(),
        "storage" | "storage_expensive" => SyntheticCostModel::storage_expensive(),
        "memory" | "memory_constrained" => SyntheticCostModel::memory_constrained(),
        "compute" | "compute_constrained" => SyntheticCostModel::compute_constrained(),
        "concurrency" | "high_concurrency" => SyntheticCostModel::high_concurrency(),
        _ => SyntheticCostModel::balanced(),
    }
}

pub(super) fn print_single_report(r: &galxai::SimulationReport) {
    println!("\n=== GALX SYNTHETIC SIMULATION REPORT ===");
    println!("Scenario:         {}", r.scenario_name);
    println!("Strategy:         {}", r.strategy.name());
    println!("Workload:         {}", r.workload.name());
    println!("Requests:         {}", r.request_count);
    println!("Simulated Ticks:  {}", r.performance.total_simulated_ticks);
    println!("\n[Execution Outcomes]");
    println!("  Succeeded:       {}", r.executions.succeeded_requests);
    println!("  Failed:          {}", r.executions.failed_requests);
    println!("  Reused (Cache):  {}", r.executions.reused_requests);
    println!(
        "  Joined (Flight): {}",
        r.executions.single_flight_joined_requests
    );
    println!(
        "  Direct Provider: {}",
        r.executions.direct_executed_requests
    );
    println!("  Duplicate Execs: {}", r.executions.duplicate_executions);
    println!("  Reconciled Runs: {}", r.executions.reconciliations);
    println!("\n[Operations Accounting]");
    println!("  Provider Calls:  {}", r.operations.provider_invocations);
    println!(
        "  Gross Avoided:   {}",
        r.operations.gross_operations_avoided
    );
    println!("  Deferred Writes: {}", r.operations.operations_deferred);
    println!("  Moved to Memory: {}", r.operations.operations_moved);
    println!("  CAS Dedup Blobs: {}", r.operations.cas_deduplicated_blobs);
    println!(
        "  CAS Bytes Saved: {} KB",
        r.operations.cas_bytes_avoided / 1024
    );
    println!("\n[Virtual Resources]");
    println!(
        "  Peak Memory:     {} KB",
        r.resources.peak_memory_bytes / 1024
    );
    println!(
        "  Synthetic CPU:   {} units",
        r.resources.synthetic_cpu_units
    );
    println!(
        "  Resource Sat:    {} events",
        r.performance.resource_contention_events
    );
    println!("\n[Performance]");
    println!(
        "  p50 Latency:     {} ticks",
        r.performance.p50_latency_ticks
    );
    println!(
        "  p95 Latency:     {} ticks",
        r.performance.p95_latency_ticks
    );
    println!(
        "  p99 Latency:     {} ticks",
        r.performance.p99_latency_ticks
    );
    println!(
        "  Throughput:      {:.2} req/100 ticks",
        r.performance.throughput_per_100_ticks
    );
    println!("\n[Synthetic Economics]");
    println!(
        "  Total Cost:      {:.2} units",
        r.economics.total_synthetic_cost
    );
    println!(
        "  Gross Avoided:   {:.2} units",
        r.economics.gross_avoided_cost
    );
    println!(
        "  Net Savings:     {:.2} units",
        r.economics.net_synthetic_savings
    );
    println!("  Savings Ratio:   {:.1}%", r.economics.savings_ratio_pct);
    println!(
        "  Break-Even:      {}",
        if r.economics.break_even_achieved {
            "ACHIEVED"
        } else {
            "NOT ACHIEVED"
        }
    );
}

pub(super) fn print_comparative_summary(c: &galxai::ComparativeReport) {
    println!(
        "\n=== COMPARATIVE STRATEGY EVALUATION: {} ===",
        c.workload.name()
    );
    println!(
        "{:<24} | {:<12} | {:<12} | {:<10} | {:<10}",
        "Strategy", "Total Cost", "Net Savings", "p95 Ticks", "Savings %"
    );
    println!(
        "{:-<24}-+-{:-<12}-+-{:-<12}-+-{:-<10}-+-{:-<10}",
        "", "", "", "", ""
    );
    for r in &c.reports {
        println!(
            "{:<24} | {:<12.2} | {:<12.2} | {:<10} | {:<9.1}%",
            r.strategy.name(),
            r.economics.total_synthetic_cost,
            r.economics.net_synthetic_savings,
            r.performance.p95_latency_ticks,
            r.economics.savings_ratio_pct,
        );
    }
    println!(
        "Optimal Cost Strategy:    {}",
        c.lowest_cost_strategy.name()
    );
    println!(
        "Optimal Latency Strategy: {}",
        c.lowest_latency_strategy.name()
    );
    println!(
        "Highest Net Efficiency:   {}",
        c.highest_efficiency_ratio_strategy.name()
    );
}

pub(super) fn print_predictive_summary(c: &galxai::PredictiveComparativeReport) {
    let title = c.transition.map(|t| t.name()).unwrap_or(c.workload.name());
    println!("\n=== COMMISSION 8 COMPARISON: {title} ===");
    println!(
        "{:<42} | {:<14} | {:<14} | {:<12}",
        "Strategy", "Total Cost", "Net Savings", "p95 Ticks"
    );
    println!("{:-<42}-+-{:-<14}-+-{:-<14}-+-{:-<12}", "", "", "", "");
    for report in &c.reports {
        println!(
            "{:<42} | {:<14.2} | {:<14.2} | {:<12}",
            report.strategy.name(),
            report.economics.total_synthetic_cost,
            report.economics.net_synthetic_savings,
            report.performance.p95_latency_ticks,
        );
    }
    println!(
        "Lowest Cost Strategy:       {}",
        c.lowest_cost_strategy.name()
    );
    println!(
        "Oracle Gap, Predictive:      {:.2}%",
        c.oracle_gap_predictive_pct
    );
    println!(
        "Oracle Gap, Existing:        {:.2}%",
        c.oracle_gap_heuristic_pct
    );
    println!(
        "Oracle Gap, Fixed:           {:.2}%",
        c.oracle_gap_fixed_pct
    );
    println!(
        "Decision Overhead Cost:      {:.2} synthetic units",
        c.total_decision_overhead_cost
    );
    if let Some(metrics) = &c.transition_metrics {
        println!(
            "Detection Latency:           {} requests / {} ticks",
            metrics.detection_latency_requests, metrics.detection_latency_ticks
        );
        println!(
            "Adaptation Latency:          {} requests / {} ticks",
            metrics.adaptation_latency_requests, metrics.adaptation_latency_ticks
        );
        println!(
            "Policy Oscillations:         {}",
            metrics.policy_oscillations
        );
        println!(
            "Post-Transition Accuracy:    {:.1}%",
            metrics.classification_accuracy_pct
        );
        println!(
            "Unnecessary Optimization:    {} ticks",
            metrics.unnecessary_optimization_ticks
        );
        println!(
            "Missed Optimization:         {} ticks",
            metrics.missed_optimization_ticks
        );
    }
}

pub(super) fn print_mechanism_attribution_matrix(matrix: &galxai::MechanismAttributionMatrix) {
    for experiment in &matrix.experiments {
        println!(
            "\n=== COMMISSION 9: {} ===",
            experiment.config.scenario_label
        );
        println!(
            "Workload: {} | seed: {} | requests: {} | profile: {:?}",
            experiment.config.workload.name(),
            experiment.config.seed,
            experiment.config.request_count,
            experiment.config.cost_model.profile_kind
        );
        println!("Strategy | total | savings vs direct | provider | db rows/commits | storage write | network | cpu | memory-time");
        for report in &experiment.reports {
            println!(
                "{} | {:.2} | {:.2} | {:.2} | {:.2}/{:.2} | {:.2} | {:.2} | {:.2} | {:.2}",
                report.strategy.name(),
                report.economics.total_synthetic_cost,
                experiment.direct_cost - report.economics.total_synthetic_cost,
                report.cost_breakdown.provider,
                report.cost_breakdown.database_writes,
                report.cost_breakdown.database_commits,
                report.cost_breakdown.storage_writes,
                report.cost_breakdown.network_ingress + report.cost_breakdown.network_egress,
                report.cost_breakdown.cpu_consumption,
                report.cost_breakdown.memory_retention
            );
        }
        println!("Interaction effects (positive is synergy; negative is antagonism):");
        for effect in &experiment.interactions {
            let names = effect
                .mechanisms
                .iter()
                .map(|m| m.name())
                .collect::<Vec<_>>()
                .join(" + ");
            println!(
                "  {names}: {:.2} units ({:?})",
                effect.interaction_effect, effect.kind
            );
        }
    }
}

pub(super) fn print_provider_break_even_report(report: &galxai::ProviderBreakEvenStudyReport) {
    println!(
        "Commission 7/8 provider-cost reconciliation: {} | seed {} | base profile {:?}",
        report.workload.name(),
        report.seed,
        report.base_cost_model.profile_kind
    );
    for profile in &report.profiles {
        println!("\n{} ({} requests)", profile.label, profile.request_count);
        for point in &profile.points {
            print!(
                "provider {:.3}x direct {:.2}",
                point.multiplier, point.direct_cost
            );
            for run in point
                .reports
                .iter()
                .filter(|r| r.strategy != ExecutionStrategy::DirectExecution)
            {
                print!(
                    " | {} {:.2} (net {:.2})",
                    run.strategy.name(),
                    run.economics.total_synthetic_cost,
                    run.economics.net_synthetic_savings
                );
            }
            println!();
        }
        println!("First sampled profitable multiplier:");
        for (strategy, threshold) in &profile.break_even_by_strategy {
            println!("  {}: {:?}", strategy.name(), threshold);
        }
    }
}

pub(super) fn print_composition_matrix(report: &galxai::CompositionStudyMatrix) {
    println!(
        "Commission 10 adaptive composition matrix | seed {} | requests/workload {}",
        report.seed, report.request_count
    );
    for experiment in &report.experiments {
        print_composition_experiment(experiment);
    }
}

pub(super) fn print_composition_experiment(report: &galxai::CompositionExperimentReport) {
    println!(
        "\n{} | seed {} | requests {} | Static Best: {}",
        report
            .transition
            .map(|kind| kind.name())
            .unwrap_or_else(|| report.workload.name()),
        report.seed,
        report.request_count,
        report.static_best_strategy.name()
    );
    for run in &report.policy_runs {
        let metrics = run
            .transition_metrics
            .as_ref()
            .map(|m| {
                format!(
                    " | adapt {} req | changes {} | missed {:.2} | unnecessary {:.2}",
                    m.adaptation_delay_requests,
                    m.policy_changes,
                    m.missed_optimization_cost,
                    m.unnecessary_optimization_cost
                )
            })
            .unwrap_or_default();
        println!(
            "  {:?}: cost {:.2} | net {:.2} | decision {:.2} | decisions {}{}",
            run.policy,
            run.total_cost,
            run.net_savings,
            run.decision_cost,
            run.decisions.len(),
            metrics
        );
    }
}

pub(super) fn print_tenant_composition_report(report: &galxai::TenantCompositionReport) {
    println!(
        "Commission 10 tenant composition | seed {} | requests {} | tenants {}",
        report.seed, report.request_count, report.tenant_count
    );
    println!(
        "  Global adaptive: {:.2} | Shared tenant admission: {:.2} | Per-tenant adaptive: {:.2} | bookkeeping: {:.2}",
        report.global_total_cost,
        report.shared_mechanism_run.total_cost,
        report.tenant_scoped_total_cost,
        report.tenant_scoped_bookkeeping_cost
    );
    for admission in &report.shared_mechanism_admissions {
        println!(
            "  shared admission {}: {:?} ({:?}, {} requests)",
            admission.tenant_id,
            admission.selected_strategy,
            admission.workload_profile,
            admission.request_count
        );
    }
    for (tenant, run) in &report.per_tenant_runs {
        println!(
            "  {tenant}: {:.2} cost, {:.2} net savings, {} decisions",
            run.total_cost,
            run.net_savings,
            run.decisions.len()
        );
    }
    println!(
        "  Shared-admission net savings: {:.2} | per-tenant adaptive net savings: {:.2}",
        report.shared_mechanism_net_savings, report.tenant_scoped_net_savings
    );
    println!("  Note: {}", report.cross_tenant_isolation_note);
}

pub(super) fn print_correctness_report(report: &galxai::MechanismCorrectnessReport) {
    println!(
        "Commission 10 correctness checks: {}",
        if report.all_checks_passed {
            "PASS"
        } else {
            "FAIL"
        }
    );
    println!("  BroccoliDB: {:?}", report.broccoli_db);
    println!("  CAS: {:?}", report.cas);
    for limitation in &report.limitations {
        println!("  Limitation: {limitation}");
    }
}

pub(super) fn print_help() {
    println!("GALX Synthetic Infrastructure Laboratory (Commissions 7 through 11)");
    println!("\nUsage:");
    println!("  cargo run -- simulate [OPTIONS]");
    println!("\nOptions:");
    println!("  --scenario <name>     Workload: uniform, repetitive, zipf, bursty, hotkey, multitenant, largepayload, highchurn, mixed, adversarial");
    println!("  --strategy <strat>    Strategy: direct, joyride, singleflight, broccolidb, cas, fixed pair combinations, full, adaptive, oracle");
    println!("  --cost-profile <prof> Cost profile: balanced, provider, network, storage, memory, compute, concurrency");
    println!("  --compare             Run comparative matrix across all 6 strategies");
    println!("  --all                 Run all 10 standard workload scenarios");
    println!("  --predictive-compare  Compare the six Commission 8 strategies");
    println!("  --all-predictive      Run the Commission 8 comparison across Workloads A-J");
    println!("  --mechanism-study     Run Commission 9 ablations across Workloads A-J");
    println!("  --pressure-study      Run Commission 9 resource/cost/failure variations for one workload");
    println!("  --breakeven-study     Reconstruct Commission 7/8 provider-cost thresholds under matched accounting");
    println!("  --composition-study   Compare fixed, static-best, adaptive, and direct-first composition across A-J");
    println!("  --composition-transition <name>  Run one Commission 10 adaptive transition");
    println!("  --all-composition-transitions    Run the ten required Commission 10 transitions");
    println!(
        "  --composition-window <requests>  Requests per adaptive decision window (default: 20)"
    );
    println!("  --tenant-study        Compare global and per-tenant composition with partitioned budgets");
    println!("  --commission11-study  Run synthetic infrastructure billing, workload sensitivity, and $100k attribution");
    println!("  --commission12-study  Compare the production candidate with deterministic provider queues and sourced usage pricing");
    println!("  --commission12-profile <file>  Override Commission 12 prices, provider limits, and deployment cost assumptions (JSON)");
    println!("  --commission12-replay <file>  Add normalized, payload-free consented replay records (JSON array)");
    println!("  --commission13-study  Run matched capacity, workload-competition, and saturation experiments (offline synthetic)");
    println!("  --commission13-profile <file>  Override Commission 13 capacities, demand rates, and scaling assumptions (JSON)");
    println!(
        "  --correctness-study   Run BroccoliDB recovery and CAS retrieval/integrity/GC traces"
    );
    println!("  --transition <name>   Run legacy transition comparison; names include all Commission 10 transitions");
    println!("  --sweep <param>       Sweep provider_cost, payload_size, cache_capacity, concurrency, storage_cost, failure_rate, observation_window, confidence_threshold, switching_cost");
    println!("  --window <requests>   Predictive observation window (default: 25)");
    println!("  --confidence-threshold <0..1>  Policy confidence hurdle");
    println!("  --cooldown-ticks <ticks>       Minimum delay between policy changes");
    println!("  --switching-cost <units>       Minimum gain required to switch");
    println!("  --drift-threshold <0..1>       Workload drift detection threshold");
    println!("  --seed <u64>          Deterministic random seed (default: 42)");
    println!("  --count <usize>       Request count (default: 100)");
    println!("  --json                Emit structured JSON report");
    println!("  --help, -h            Show this help");
}
