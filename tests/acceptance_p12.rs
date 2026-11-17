// [LAYER: UI]
#![allow(unused_imports)]
use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{Duration, Utc};
use http_body_util::BodyExt;
use std::collections::{BTreeSet, HashMap};
use tower::ServiceExt;

#[path = "common/acceptance_harness.rs"]
mod acceptance_harness;
use acceptance_harness::{make_evidence, setup_tenant_a};

use galxai::api::build_router;
use galxai::build_default_fabric;
use galxai::domain::{
    Capability, ChatMessage, FabricError, ModelEvidence, NormalizedResult, ProviderKind, RunStatus,
    RunSubmissionRequest, SelectionPolicy, ShardAvailability, UsageRecord, WorkloadPool,
};
use galxai::execution::HeavensFabric;
use galxai::providers::SimulatedFault;

#[test]
fn test_86_commission12_normalized_replay_fails_closed_on_unknown_freshness() {
    use galxai::{run_commission12_study_with_replay, Commission12Profile, NormalizedReplayRecord};

    let first = NormalizedReplayRecord {
        request_id: "replay_a".into(),
        tenant_pseudonym: "tenant_hash_1".into(),
        identity_digest: "identity_hash_1".into(),
        arrival_ms: 10,
        input_tokens: 100,
        output_tokens: 20,
        payload_bytes: 400,
        cache_safe: true,
        side_effecting: false,
        freshness_class: "unknown".into(),
        workload_label: "consented_example".into(),
    };
    let records = vec![
        first.clone(),
        NormalizedReplayRecord {
            request_id: "replay_b".into(),
            arrival_ms: 11,
            ..first
        },
    ];
    let report = run_commission12_study_with_replay(
        12_007,
        10,
        Commission12Profile::default(),
        records.clone(),
    )
    .unwrap();
    let replay = report
        .scenarios
        .iter()
        .find(|scenario| scenario.name == "normalized_replay")
        .unwrap();
    let joyride = replay
        .runs
        .iter()
        .find(|run| run.configuration.starts_with("B_"))
        .unwrap();
    assert_eq!(joyride.cache_safe_reuse_count, 0);
    assert_eq!(joyride.unsafe_reuse_rejections, 2);

    let duplicate_id = vec![records[0].clone(), records[0].clone()];
    assert!(run_commission12_study_with_replay(
        12_008,
        10,
        Commission12Profile::default(),
        duplicate_id
    )
    .is_err());
}

#[test]
fn test_87_commission13_conserves_capacity_and_separates_realized_value() {
    use galxai::{default_capacity_study_config, run_commission13_study_with_config};

    let mut config = default_capacity_study_config();
    config.profiles.truncate(1);
    config.increasing_demand_rps = vec![1.0, 4.0];
    let report = run_commission13_study_with_config(13_001, 12, config).unwrap();

    assert!(report.synthetic_only);
    assert_eq!(report.economic_envelope.realized_savings_usd, 0.0);
    assert!(report.economic_envelope.capacity_value_is_separate);
    assert_eq!(report.constant_demand.len(), 6);
    assert_eq!(report.saturation_curves.len(), 60);
    assert!(report
        .constant_demand
        .iter()
        .all(|comparison| comparison.runs.len() == 6));
    assert!(report
        .constant_demand
        .iter()
        .flat_map(|comparison| &comparison.runs)
        .all(|run| {
            run.resources.iter().all(|resource| {
                let accounted = resource.useful_work_consumption
                    + resource.redundant_work_consumption
                    + resource.galx_overhead_consumption
                    + resource.unused_headroom;
                (resource.provisioned_capacity - accounted).abs() < 1e-6
                    && resource.unused_headroom >= 0.0
                    && resource.accounting_identity_error < 1e-6
            })
        }));
    assert!(report
        .saturation_curves
        .iter()
        .all(|point| point.offered_target_rps > 0.0));
    assert!(!report.provider_execution_trace.is_empty());
}
