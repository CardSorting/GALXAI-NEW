// [LAYER: CORE]
//! Capacity conservation ledger and resource bottleneck calculations.

use super::types::ResourceCapacityLedger;

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ResourceDemand {
    pub useful: f64,
    pub redundant: f64,
    pub galx: f64,
    pub offered: f64,
}

pub(super) fn ledger(
    resource: &str,
    unit: &str,
    provisioned: f64,
    demand: ResourceDemand,
    direct_consumed: f64,
    additional_useful: f64,
) -> ResourceCapacityLedger {
    let total = demand.useful + demand.redundant + demand.galx;
    let consumed = total.min(provisioned.max(0.0));
    let factor = if total > provisioned && total > 0.0 {
        provisioned / total
    } else {
        1.0
    };
    let useful = demand.useful * factor;
    let redundant = demand.redundant * factor;
    let galx = demand.galx * factor;
    let unused = (provisioned - consumed).max(0.0);
    let error = provisioned - (useful + redundant + galx + unused);
    let additional_useful_consumption = (additional_useful * factor).min(useful);
    ResourceCapacityLedger {
        resource: resource.into(),
        capacity_unit: unit.into(),
        provisioned_capacity: provisioned,
        useful_work_consumption: useful,
        redundant_work_consumption: redundant,
        galx_overhead_consumption: galx,
        unused_headroom: unused,
        capacity_released_vs_direct: (direct_consumed - (consumed - additional_useful_consumption))
            .max(0.0),
        additional_useful_work_consumption: additional_useful_consumption,
        accounting_identity_error: error.abs(),
        offered_demand: demand.offered,
        utilization_percent: if provisioned > 0.0 {
            consumed / provisioned * 100.0
        } else {
            0.0
        },
    }
}

pub(super) fn bottleneck(loads: &[(String, f64, f64)]) -> String {
    loads
        .iter()
        .filter(|(_, _, capacity)| *capacity > 0.0)
        .max_by(|left, right| (left.1 / left.2).total_cmp(&(right.1 / right.2)))
        .map(|(name, _, _)| name.clone())
        .unwrap_or_else(|| "none".into())
}

pub(super) fn max_sustainable_rate(loads_per_request: &[(String, f64, f64)]) -> (String, f64) {
    loads_per_request
        .iter()
        .filter(|(_, demand, _)| *demand > 0.0)
        .map(|(name, demand, capacity_per_second)| (name.clone(), capacity_per_second / demand))
        .min_by(|left, right| left.1.total_cmp(&right.1))
        .unwrap_or_else(|| ("none".into(), f64::INFINITY))
}
