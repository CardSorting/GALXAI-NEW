// [LAYER: CORE]
//! Cost reconstruction using sourced provider and Cloudflare usage schedules.

use crate::domain::commission12::Commission12Profile;
use crate::domain::simulation::{ExecutionStrategy, SimulationReport};

use super::types::{CandidateCostBreakdown, ProviderExecutionMetrics};

pub(super) fn candidate_cost(
    report: &SimulationReport,
    provider: &ProviderExecutionMetrics,
    direct: Option<&CandidateCostBreakdown>,
    profile: &Commission12Profile,
) -> CandidateCostBreakdown {
    let volume_scale =
        profile.reference_monthly_requests as f64 / report.request_count.max(1) as f64;
    let ops = &report.operations;
    let d1_rows_read =
        (ops.database_reads as f64 * profile.database_rows_per_operation as f64 * volume_scale)
            .round() as u64;
    let d1_rows_written = ((ops.database_writes + ops.database_commit_operations) as f64
        * profile.database_rows_per_operation as f64
        * volume_scale)
        .round() as u64;
    let read_cost = bill_excess_rows(
        profile.baseline_monthly_d1_read_rows,
        d1_rows_read,
        profile.d1_price.monthly_included_read_rows,
        profile.d1_price.usd_per_million_read_rows,
    );
    let write_cost = bill_excess_rows(
        profile.baseline_monthly_d1_write_rows,
        d1_rows_written,
        profile.d1_price.monthly_included_write_rows,
        profile.d1_price.usd_per_million_write_rows,
    );
    let storage_gb = profile.retained_gb;
    let storage_cost = (storage_gb - profile.d1_price.included_storage_gb).max(0.0)
        * profile.d1_price.usd_per_gb_month_after_included;
    let r2_reads = ops.object_storage_reads as f64 * volume_scale;
    let r2_writes = ops.object_storage_writes as f64 * volume_scale;
    let r2_storage_cost = report.resources.peak_storage_bytes as f64 / 1_073_741_824.0
        * profile.r2_price.usd_per_gb_month;
    let r2_cost = r2_reads / 1_000_000.0 * profile.r2_price.usd_per_million_class_b
        + r2_writes / 1_000_000.0 * profile.r2_price.usd_per_million_class_a
        + r2_storage_cost;
    // Network price remains an explicit C11 illustrative assumption, not a sourced rate.
    let network_cost = ops.total_network_bytes() as f64 / 1_000_000_000.0 * 0.08 * volume_scale;
    let is_galx = report.strategy != ExecutionStrategy::DirectExecution;
    let galx_scaled_requests = if is_galx {
        profile.reference_monthly_requests as f64
    } else {
        0.0
    };
    let fixed = if is_galx {
        profile.galx_fixed_monthly_cost_assumption
    } else {
        0.0
    };
    let estimated_cpu_seconds = report.resources.synthetic_cpu_units as f64 / 1_000.0
        * volume_scale
        + galx_scaled_requests * profile.galx_cpu_seconds_per_request;
    let galx_ops_cost = if is_galx {
        (ops.cache_lookups + ops.single_flight_lock_operations + ops.hashing_operations) as f64
            * profile.galx_per_request_ops_cost_assumption
            * volume_scale
    } else {
        0.0
    };
    let compute_memory = estimated_cpu_seconds * 0.04 / 3_600.0
        + galx_scaled_requests * profile.galx_memory_mb_seconds_per_request / 1_024.0 * 0.006
            / 3_600.0
        + galx_ops_cost;
    let provider_cost = provider.provider_cost_usd * volume_scale;
    let total = provider_cost
        + read_cost
        + write_cost
        + storage_cost
        + r2_cost
        + network_cost
        + compute_memory
        + fixed;
    let gross_savings = direct
        .map(|baseline| {
            baseline.provider_cost_usd
                + baseline.d1_read_cost_usd
                + baseline.d1_write_cost_usd
                + baseline.d1_storage_cost_usd
                + baseline.r2_operations_and_storage_cost_usd
                + baseline.network_cost_usd
                - (provider_cost + read_cost + write_cost + storage_cost + r2_cost + network_cost)
        })
        .unwrap_or(0.0);
    let net_savings = direct
        .map(|baseline| baseline.total_usd - total)
        .unwrap_or(0.0);
    CandidateCostBreakdown {
        provider_cost_usd: provider_cost,
        d1_read_cost_usd: read_cost,
        d1_write_cost_usd: write_cost,
        d1_storage_cost_usd: storage_cost,
        r2_operations_and_storage_cost_usd: r2_cost,
        network_cost_usd: network_cost,
        galx_compute_memory_coordination_usd: compute_memory,
        galx_fixed_cost_usd: fixed,
        total_usd: total,
        gross_savings_vs_direct_usd: gross_savings,
        net_savings_vs_direct_usd: net_savings,
        d1_rows_read,
        d1_rows_written,
    }
}

fn bill_excess_rows(baseline: u64, delta: u64, included: u64, per_million: f64) -> f64 {
    let before = baseline.saturating_sub(included);
    let after = baseline.saturating_add(delta).saturating_sub(included);
    after.saturating_sub(before) as f64 / 1_000_000.0 * per_million
}
