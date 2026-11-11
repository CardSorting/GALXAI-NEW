// [LAYER: CORE]
//! Fixed, horizontal and vertical capacity-expansion comparisons.

use super::runner::CANDIDATES;
use super::types::*;

pub(super) fn build_scaling_results(
    curves: &[SaturationPoint],
    config: &CapacityStudyConfig,
) -> Vec<InfrastructureScalingResult> {
    let mut results = Vec::new();
    for profile in &config.profiles {
        for candidate in CANDIDATES.iter().skip(1) {
            let single_unit_rate = capacity_rate(curves, &profile.name, candidate.name);
            let direct_unit_rate = capacity_rate(curves, &profile.name, CANDIDATES[0].name);
            let (direct_units, direct_events) = simulate_capacity_policy(direct_unit_rate, config);
            let (candidate_units, candidate_events) =
                simulate_capacity_policy(single_unit_rate, config);
            for policy in [
                "fixed_provisioned",
                "threshold_horizontal",
                "vertical_upgrade",
            ] {
                let (
                    direct_capacity_units,
                    candidate_capacity_units,
                    direct_scale_events,
                    candidate_scale_events,
                ) = match policy {
                    "fixed_provisioned" => (
                        config.minimum_capacity_units,
                        config.minimum_capacity_units,
                        0,
                        0,
                    ),
                    "threshold_horizontal" | "vertical_upgrade" => (
                        direct_units,
                        candidate_units,
                        direct_events,
                        candidate_events,
                    ),
                    _ => unreachable!("policy is enumerated locally"),
                };
                let deferred = direct_capacity_units > candidate_capacity_units;
                let monthly_direct =
                    direct_capacity_units as f64 * config.monthly_provider_capacity_unit_cost_usd;
                let monthly_candidate = candidate_capacity_units as f64
                    * config.monthly_provider_capacity_unit_cost_usd;
                results.push(InfrastructureScalingResult {
                    profile: profile.name.clone(),
                    configuration: candidate.name.into(),
                    scaling_policy: format!(
                        "{policy}; threshold={:.1}%; cooldown={}ms; downscale_delay={}ms; synthetic linear capacity-unit assumption",
                        config.scale_out_threshold_percent,
                        config.scale_cooldown_ms,
                        config.downscale_delay_ms,
                    ),
                    direct_capacity_units,
                    candidate_capacity_units,
                    direct_scale_events,
                    candidate_scale_events,
                    capacity_upgrade_deferred: deferred,
                    monthly_capacity_cost_direct_usd: monthly_direct,
                    monthly_capacity_cost_candidate_usd: monthly_candidate,
                    immediate_savings_usd: 0.0,
                    modeled_deferred_expansion_value_usd: if deferred {
                        (direct_capacity_units - candidate_capacity_units) as f64
                            * config.monthly_provider_capacity_unit_cost_usd
                    } else { 0.0 },
                    provisioned_invoice_unchanged: direct_capacity_units == candidate_capacity_units,
                });
            }
        }
    }
    results
}

fn capacity_rate(curves: &[SaturationPoint], profile: &str, candidate: &str) -> f64 {
    curves
        .iter()
        .filter(|point| {
            point.capacity_profile == profile
                && point.configuration == candidate
                && point.workload == "Workload B (Highly Repetitive)"
        })
        .map(|point| point.estimated_max_sustainable_useful_rps)
        .fold(0.0, f64::max)
}

fn simulate_capacity_policy(unit_rate: f64, config: &CapacityStudyConfig) -> (u64, u64) {
    if unit_rate <= 0.0 || !unit_rate.is_finite() {
        return (config.minimum_capacity_units, 0);
    }
    let mut demand_steps = config.increasing_demand_rps.clone();
    demand_steps.extend(config.increasing_demand_rps.iter().rev().copied());
    let downscale_samples = config
        .downscale_delay_ms
        .div_ceil(config.scale_cooldown_ms.max(1))
        .saturating_add(1);
    demand_steps.extend(std::iter::repeat_n(0.0, downscale_samples as usize));
    let mut current = config.minimum_capacity_units;
    let mut peak = current;
    let mut transitions = 0u64;
    let mut elapsed = 0u64;
    let mut last_change = None;
    let mut below_threshold_since = None;
    let step_ms = config.scale_cooldown_ms.max(1);
    let threshold_rate = unit_rate * config.scale_out_threshold_percent.max(1.0) / 100.0;
    for demand in demand_steps {
        elapsed = elapsed.saturating_add(step_ms);
        let desired = ((demand / threshold_rate).ceil() as u64).max(config.minimum_capacity_units);
        let cooldown_elapsed = last_change
            .is_none_or(|changed| elapsed.saturating_sub(changed) >= config.scale_cooldown_ms);
        if desired > current && cooldown_elapsed {
            current = desired;
            transitions += 1;
            last_change = Some(elapsed);
            below_threshold_since = None;
        } else if desired < current {
            let low_since = *below_threshold_since.get_or_insert(elapsed);
            if elapsed.saturating_sub(low_since) >= config.downscale_delay_ms && cooldown_elapsed {
                current = desired;
                transitions += 1;
                last_change = Some(elapsed);
                below_threshold_since = None;
            }
        } else {
            below_threshold_since = None;
        }
        peak = peak.max(current);
    }
    (peak, transitions)
}
