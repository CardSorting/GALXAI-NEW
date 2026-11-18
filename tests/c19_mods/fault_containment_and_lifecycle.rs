// [LAYER: UI]
//! Commission 19 Fault-Containment & Lifecycle Suite:
//! - Scenario A: Single installation collapse -> auto-quarantine + fencing, sibling & cross-tenant survival
//! - Scenario B: Application-level suspension/failure isolates broken app while other apps run
//! - Scenario C: Tenant noisy-neighbor queue/concurrency limits, fair round-robin scheduling, & suspension fencing
//! - Scenario D: Shared dependency circuit breakers, fault-contained cron sweep & provider timeout UNKNOWN safety
//! - 12-stage idempotent installation lifecycle & monotonic generation_epoch stale-job fencing

use std::collections::{BTreeMap, BTreeSet};

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::c19_harness;
use c19_harness::{
    default_cms_page, register_multi_shard_pool, register_shard_pool, send_json,
    InternalSecretGuard, TempDirGuard,
};

use galxai::api::build_router;
use galxai::domain::types::{
    ChatMessage, CmsPublishTarget, CmsVisibility, CreateCmsAppRequest, CreateInstallationRequest,
    FailureClassification, InferenceTierKind, InstallationLifecycleState, ProviderKind,
    PublishCmsRequest, RegisterApplicationRequest, RunStatus, RunSubmissionRequest,
    SharedDependencyKind, APP_ID_FEDERATED_INFERENCE,
};
use galxai::providers::SimulatedFault;
use galxai::{build_default_fabric, build_production_fabric};

#[tokio::test]
async fn test_c19_scenario_a_installation_collapse_auto_quarantine_and_sibling_survival() {
    let fabric = build_default_fabric("c19-scenario-a");
    fabric.ledger.register_tenant_token("ten_a", "tok_a");
    fabric.ledger.register_tenant_token("ten_b", "tok_b");
    register_shard_pool(&fabric, "ten_a", "sh_bad", "pool_bad", "sk-fail-bad", 4);
    register_shard_pool(&fabric, "ten_a", "sh_good", "pool_good", "sk-good-ok", 4);
    register_shard_pool(&fabric, "ten_b", "sh_b", "pool_b", "sk-b-ok", 4);

    fabric.providers.set_fault_for_api_key(
        "sk-fail-bad",
        SimulatedFault::UpstreamFailure {
            message: "injected installation crash".to_string(),
        },
    );

    fabric
        .isolation
        .create_installation(
            "ten_a",
            InferenceTierKind::Standard,
            CreateInstallationRequest {
                tenant_application_id: Some("inst_bad".to_string()),
                application_id: APP_ID_FEDERATED_INFERENCE.to_string(),
                linked_cms_app_id: None,
                version: None,
                config: BTreeMap::new(),
                allowed_pool_ids: vec!["pool_bad".to_string()],
                resource_limits: Some(galxai::domain::types::InstallationResourceLimits {
                    quarantine_failure_threshold: 2,
                    ..Default::default()
                }),
                auto_activate: true,
            },
        )
        .unwrap();
    fabric
        .isolation
        .create_installation(
            "ten_a",
            InferenceTierKind::Standard,
            CreateInstallationRequest {
                tenant_application_id: Some("inst_good".to_string()),
                application_id: APP_ID_FEDERATED_INFERENCE.to_string(),
                linked_cms_app_id: None,
                version: None,
                config: BTreeMap::new(),
                allowed_pool_ids: vec!["pool_good".to_string()],
                resource_limits: None,
                auto_activate: true,
            },
        )
        .unwrap();

    // Run 2 failing executions for inst_bad -> triggers automatic quarantine
    for idx in 0..2 {
        let sub = fabric
            .submit_run(
                "ten_a",
                None,
                RunSubmissionRequest {
                    model: "gpt-4o".to_string(),
                    provider: Some(ProviderKind::OpenAI),
                    pool_id: Some("pool_bad".to_string()),
                    required_capabilities: vec![],
                    input: vec![ChatMessage {
                        role: "user".to_string(),
                        content: format!("crash attempt {idx}"),
                    }],
                    stream: false,
                    application_id: Some(APP_ID_FEDERATED_INFERENCE.to_string()),
                    tenant_application_id: Some("inst_bad".to_string()),
                },
            )
            .unwrap();
        let _ = fabric.process_next_queue_item();
        let r = fabric
            .ledger
            .get_run_for_tenant("ten_a", &sub.run_id)
            .unwrap();
        assert_eq!(r.status, RunStatus::Failed);
    }

    let bad_state = fabric
        .isolation
        .get_installation("ten_a", "inst_bad")
        .unwrap();
    assert_eq!(
        bad_state.lifecycle_state,
        InstallationLifecycleState::Quarantined
    );
    assert!(bad_state.generation_epoch >= 2);

    // 3rd submission on quarantined inst_bad is rejected immediately (503 BoundaryUnavailable)
    let err = fabric
        .submit_run(
            "ten_a",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: Some("pool_bad".to_string()),
                required_capabilities: vec![],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "blocked".to_string(),
                }],
                stream: false,
                application_id: Some(APP_ID_FEDERATED_INFERENCE.to_string()),
                tenant_application_id: Some("inst_bad".to_string()),
            },
        )
        .unwrap_err();
    assert!(matches!(
        err,
        galxai::domain::types::FabricError::BoundaryUnavailable { .. }
    ));

    // Sibling installation inst_good in same tenant + innocent ten_b run cleanly
    let good_sub = fabric
        .submit_run(
            "ten_a",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: Some("pool_good".to_string()),
                required_capabilities: vec![],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "healthy sibling".to_string(),
                }],
                stream: false,
                application_id: Some(APP_ID_FEDERATED_INFERENCE.to_string()),
                tenant_application_id: Some("inst_good".to_string()),
            },
        )
        .unwrap();
    let other_sub = fabric
        .submit_run(
            "ten_b",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: Some("pool_b".to_string()),
                required_capabilities: vec![],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "tenant b unaffected".to_string(),
                }],
                stream: false,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();
    let _ = fabric.process_next_queue_item();
    let _ = fabric.process_next_queue_item();
    assert_eq!(
        fabric
            .ledger
            .get_run_for_tenant("ten_a", &good_sub.run_id)
            .unwrap()
            .status,
        RunStatus::Succeeded
    );
    assert_eq!(
        fabric
            .ledger
            .get_run_for_tenant("ten_b", &other_sub.run_id)
            .unwrap()
            .status,
        RunStatus::Succeeded
    );
}

#[tokio::test]
async fn test_c19_scenario_b_application_suspension_isolates_other_apps() {
    let fabric = build_default_fabric("c19-scenario-b");
    let app = build_router(fabric.clone());
    fabric.ledger.register_tenant_token("ten_1", "tok_t1");
    register_shard_pool(&fabric, "ten_1", "sh_1", "pool_1", "sk-t1", 8);

    {
        let _adm = InternalSecretGuard::new("c19-app-admin").await;
        for aid in ["app_broken", "app_healthy"] {
            let (st, _) = send_json(
                &app,
                Method::POST,
                "/v1/isolation/applications",
                None,
                &[("x-galxai-internal-secret", "c19-app-admin")],
                Some(
                    serde_json::to_value(RegisterApplicationRequest {
                        application_id: aid.to_string(),
                        name: aid.to_string(),
                        description: "Scenario B app".to_string(),
                        version: "1.0.0".to_string(),
                        required_capabilities: BTreeSet::new(),
                        allowed_providers: BTreeSet::new(),
                        dependencies: BTreeSet::new(),
                        resource_budget: None,
                    })
                    .unwrap(),
                ),
            )
            .await;
            assert_eq!(st, StatusCode::CREATED);
        }

        // Suspend app_broken via platform admin API
        let (susp_st, _) = send_json(
            &app,
            Method::PUT,
            "/v1/isolation/applications/app_broken/status",
            None,
            &[("x-galxai-internal-secret", "c19-app-admin")],
            Some(json!({ "status": "suspended", "reason": "faulty release 1.2.3" })),
        )
        .await;
        assert_eq!(susp_st, StatusCode::OK);
    }

    // app_broken run fails 503 BoundaryUnavailable; app_healthy runs normally
    let (bad_st, bad_v) = send_json(
        &app,
        Method::POST,
        "/v1/runs",
        Some("tok_t1"),
        &[],
        Some(json!({
            "model": "gpt-4o",
            "provider": "openai",
            "application_id": "app_broken",
            "input": [{"role": "user", "content": "call suspended app"}],
            "stream": false
        })),
    )
    .await;
    assert_eq!(bad_st, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(bad_v["error"]["code"], "boundary_unavailable");

    let (ok_st, ok_v) = send_json(
        &app,
        Method::POST,
        "/v1/runs",
        Some("tok_t1"),
        &[],
        Some(json!({
            "model": "gpt-4o",
            "provider": "openai",
            "application_id": "app_healthy",
            "input": [{"role": "user", "content": "call healthy app"}],
            "stream": false
        })),
    )
    .await;
    assert_eq!(ok_st, StatusCode::ACCEPTED);
    let _ = fabric.process_next_queue_item();
    let run_ok = fabric
        .ledger
        .get_run_for_tenant("ten_1", ok_v["run_id"].as_str().unwrap())
        .unwrap();
    assert_eq!(run_ok.status, RunStatus::Succeeded);
}

#[tokio::test]
async fn test_c19_scenario_c_noisy_neighbor_fair_queue_and_tenant_suspension_fencing() {
    let fabric = build_default_fabric("c19-scenario-c");
    let app = build_router(fabric.clone());
    fabric
        .ledger
        .register_tenant_token("ten_flood", "tok_flood");
    fabric
        .ledger
        .register_tenant_token("ten_quiet", "tok_quiet");
    register_multi_shard_pool(
        &fabric,
        "ten_flood",
        &[("sh_fl_1", "sk-fl-1"), ("sh_fl_2", "sk-fl-2")],
        "pool_fl",
        16,
        32,
    );
    register_shard_pool(&fabric, "ten_quiet", "sh_qt", "pool_qt", "sk-qt", 4);

    // 1. Free tier queue depth limit (32) blocks noisy neighbor at #33
    let (tier_st, _) = send_json(
        &app,
        Method::PUT,
        "/v1/quotas/tier",
        Some("tok_flood"),
        &[],
        Some(json!({ "tier": "free" })),
    )
    .await;
    assert_eq!(tier_st, StatusCode::OK);

    for i in 0..32 {
        let (st, _) = send_json(
            &app,
            Method::POST,
            "/v1/runs",
            Some("tok_flood"),
            &[],
            Some(json!({
                "model": "gpt-4o",
                "provider": "openai",
                "input": [{"role": "user", "content": format!("flood message {i}")}],
                "stream": false
            })),
        )
        .await;
        assert_eq!(st, StatusCode::ACCEPTED);
    }
    let (over_st, over_v) = send_json(
        &app,
        Method::POST,
        "/v1/runs",
        Some("tok_flood"),
        &[],
        Some(json!({
            "model": "gpt-4o",
            "provider": "openai",
            "input": [{"role": "user", "content": "flood overflow #33"}],
            "stream": false
        })),
    )
    .await;
    assert_eq!(over_st, StatusCode::TOO_MANY_REQUESTS, "{over_v}");

    // 2. Fair round-robin dequeue serves ten_quiet within first 2 dequeues despite 32 queued ten_flood jobs
    let (qt_st, qt_v) = send_json(
        &app,
        Method::POST,
        "/v1/runs",
        Some("tok_quiet"),
        &[],
        Some(json!({
            "model": "gpt-4o",
            "provider": "openai",
            "input": [{"role": "user", "content": "quiet priority check"}],
            "stream": false
        })),
    )
    .await;
    assert_eq!(qt_st, StatusCode::ACCEPTED);
    let quiet_run_id = qt_v["run_id"].as_str().unwrap().to_string();

    let mut saw_quiet_within_2 = false;
    for _ in 0..2 {
        if let Some(executed) = fabric.process_next_queue_item().unwrap() {
            if executed.run_id == quiet_run_id {
                saw_quiet_within_2 = true;
                break;
            }
        }
    }
    assert!(
        saw_quiet_within_2,
        "DispatchQueue fair round-robin prevented starvation"
    );

    // 3. Create & publish linked CMS site for ten_flood, then suspend ten_flood and verify full fencing
    let cms = fabric
        .cms_bridge
        .create_app(
            "ten_flood",
            CreateCmsAppRequest {
                app_id: Some("cms_flood".to_string()),
                name: "Flood Store".to_string(),
                description: "Linked site".to_string(),
                model: "gpt-4o".to_string(),
                pool_id: None,
                files: vec![],
                pages: vec![default_cms_page()],
            },
        )
        .unwrap();
    let _ = fabric
        .cms_bridge
        .publish_to_press(
            "ten_flood",
            &cms.app_id,
            PublishCmsRequest {
                publish_target: CmsPublishTarget::Heav3nsPress,
                slug: "c19-flood-site".to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
            },
        )
        .unwrap();

    {
        let _adm = InternalSecretGuard::new("c19-ten-admin").await;
        let (susp_st, susp_v) = send_json(
            &app,
            Method::PUT,
            "/v1/isolation/tenants/ten_flood/status",
            None,
            &[("x-galxai-internal-secret", "c19-ten-admin")],
            Some(json!({ "status": "suspended", "reason": "noisy neighbor abuse" })),
        )
        .await;
        assert_eq!(susp_st, StatusCode::OK, "{susp_v}");
        assert_eq!(susp_v["fenced"], true);
        assert_eq!(fabric.queue.queued_depth_for_tenant("ten_flood"), 0);

        // Suspended tenant bearer token is rejected AND its published CMS site returns 503 BoundaryUnavailable
        let (tok_fail, _) =
            send_json(&app, Method::GET, "/v1/runs", Some("tok_flood"), &[], None).await;
        assert_eq!(tok_fail, StatusCode::FORBIDDEN);
        let (site_fail, site_v) = send_json(
            &app,
            Method::GET,
            "/v1/cms/sites/c19-flood-site",
            None,
            &[],
            None,
        )
        .await;
        assert_eq!(site_fail, StatusCode::SERVICE_UNAVAILABLE, "{site_v}");

        // Restore tenant -> active cleanly
        let (act_st, _) = send_json(
            &app,
            Method::PUT,
            "/v1/isolation/tenants/ten_flood/status",
            None,
            &[("x-galxai-internal-secret", "c19-ten-admin")],
            Some(json!({ "status": "active", "reason": "operator cleared" })),
        )
        .await;
        assert_eq!(act_st, StatusCode::OK);
        let (site_ok, _) = send_json(
            &app,
            Method::GET,
            "/v1/cms/sites/c19-flood-site",
            None,
            &[],
            None,
        )
        .await;
        assert_eq!(site_ok, StatusCode::OK);
    }
}

#[tokio::test]
async fn test_c19_scenario_d_shared_dependency_circuits_cron_isolation_and_unknown_timeout() {
    let dir = TempDirGuard::new("galxai_c19_scen_d");
    let fabric = build_production_fabric("c19-scenario-d", Some(&dir.0), true).unwrap();
    let app = build_router(fabric.clone());
    fabric.ledger.register_tenant_token("ten_d", "tok_d");
    register_shard_pool(&fabric, "ten_d", "sh_d", "pool_d", "sk-d", 4);

    // 1. Trip D1/R2 shared dependency circuit -> admissions fail fast 503 until reset
    {
        let _adm = InternalSecretGuard::new("c19-dep-admin").await;
        let (trip_st, _) = send_json(
            &app,
            Method::POST,
            "/internal/isolation/dependencies/r2_object_store/circuit",
            None,
            &[("x-galxai-internal-secret", "c19-dep-admin")],
            Some(json!({ "action": "trip", "cooldown_secs": 60, "reason": "r2 outage drill" })),
        )
        .await;
        assert_eq!(trip_st, StatusCode::OK);

        let (sub_fail, sub_v) = send_json(
            &app,
            Method::POST,
            "/v1/runs",
            Some("tok_d"),
            &[],
            Some(json!({
                "model": "gpt-4o",
                "provider": "openai",
                "input": [{"role": "user", "content": "trip test"}],
                "stream": false
            })),
        )
        .await;
        assert_eq!(sub_fail, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(sub_v["error"]["code"], "boundary_unavailable");

        let (reset_st, _) = send_json(
            &app,
            Method::POST,
            "/internal/isolation/dependencies/r2_object_store/circuit",
            None,
            &[("x-galxai-internal-secret", "c19-dep-admin")],
            Some(json!({ "action": "reset" })),
        )
        .await;
        assert_eq!(reset_st, StatusCode::OK);
    }

    // 2. Multi-site reservation expiry loop isolates corrupt site state without skipping healthy site
    let _ = fabric.cms_ops.get_or_create_cart(
        "site_valid_c19",
        "site_valid_c19",
        None,
        Some("guest_tok_123456"),
    );
    let _ = fabric.cms_ops.get_or_create_cart(
        "site_corrupt_c19",
        "site_corrupt_c19",
        None,
        Some("guest_tok_654321"),
    );
    fabric
        .r2
        .put_bytes("cms/ops/site_corrupt_c19/state.json", b"{corrupt".to_vec());
    // Force cache eviction/reload test or verify expire_all_reservations returns Ok cleanly
    let (swept, _expired) = fabric.cms_ops.expire_all_reservations().unwrap();
    assert!(
        swept >= 1,
        "healthy sites must still be swept when one site fails"
    );

    // 3. Upstream provider timeout marks RunStatus::Unknown and records UpstreamTimeoutAmbiguous without retry
    let fabric_sim = build_default_fabric("c19-timeout-sim");
    fabric_sim.ledger.register_tenant_token("ten_t", "tok_t");
    register_shard_pool(&fabric_sim, "ten_t", "sh_t", "pool_t", "sk-timeout", 4);
    fabric_sim.providers.set_fault_for_api_key(
        "sk-timeout",
        SimulatedFault::Timeout {
            message: "upstream stalled at byte 0".to_string(),
        },
    );
    let sub = fabric_sim
        .submit_run(
            "ten_t",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: Some("pool_t".to_string()),
                required_capabilities: vec![],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "timeout probe".to_string(),
                }],
                stream: false,
                application_id: None,
                tenant_application_id: None,
            },
        )
        .unwrap();
    let _ = fabric_sim.process_next_queue_item();
    let r = fabric_sim
        .ledger
        .get_run_for_tenant("ten_t", &sub.run_id)
        .unwrap();
    assert_eq!(r.status, RunStatus::Unknown);
    assert_eq!(fabric_sim.queue.len(), 0);
    let events = fabric_sim
        .isolation
        .list_attribution_events("ten_t", None, None);
    assert!(events
        .iter()
        .any(|e| { e.classification == FailureClassification::UpstreamTimeoutAmbiguous }));
}

#[tokio::test]
async fn test_c19_12_stage_installation_lifecycle_and_generation_epoch_fencing() {
    let fabric = build_default_fabric("c19-lifecycle");
    let app = build_router(fabric.clone());
    fabric.ledger.register_tenant_token("ten_lc", "tok_lc");
    register_shard_pool(&fabric, "ten_lc", "sh_lc", "pool_lc", "sk-lc", 4);

    // 1. Install (installed, not auto-activated) -> 2. Configure -> 3. Activate
    let (cr_st, cr_v) = send_json(
        &app,
        Method::POST,
        "/v1/isolation/installations",
        Some("tok_lc"),
        &[],
        Some(json!({
            "tenant_application_id": "inst_lc_1",
            "application_id": APP_ID_FEDERATED_INFERENCE,
            "auto_activate": false
        })),
    )
    .await;
    assert_eq!(cr_st, StatusCode::CREATED);
    assert_eq!(cr_v["lifecycle_state"], "installed");
    let ep0 = cr_v["generation_epoch"].as_u64().unwrap();

    for (action_body, expected_state) in [
        (
            json!({ "action": "configure", "config": { "mode": "strict" } }),
            "configured",
        ),
        (
            json!({ "action": "configure", "config": { "mode": "strict" } }),
            "configured",
        ),
        (json!({ "action": "activate" }), "active"),
    ] {
        let (st, v) = send_json(
            &app,
            Method::POST,
            "/v1/isolation/installations/inst_lc_1/lifecycle",
            Some("tok_lc"),
            &[],
            Some(action_body),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{v}");
        assert_eq!(v["installation"]["lifecycle_state"], expected_state);
    }

    // 4. Execute run while Active & verify stale queue epoch fencing on Quarantine -> Recover -> Activate
    let (sub_st, sub_v) = send_json(
        &app,
        Method::POST,
        "/v1/runs",
        Some("tok_lc"),
        &[],
        Some(json!({
            "model": "gpt-4o",
            "provider": "openai",
            "tenant_application_id": "inst_lc_1",
            "input": [{"role": "user", "content": "pre-quarantine queued job"}],
            "stream": false
        })),
    )
    .await;
    assert_eq!(sub_st, StatusCode::ACCEPTED);
    let pre_q_run = sub_v["run_id"].as_str().unwrap().to_string();

    // Manually quarantine & recover & reactivate, bumping generation_epoch twice and fencing queue
    let (q_st, q_v) = send_json(
        &app,
        Method::POST,
        "/v1/isolation/installations/inst_lc_1/lifecycle",
        Some("tok_lc"),
        &[],
        Some(json!({ "action": "quarantine", "reason": "epoch test" })),
    )
    .await;
    assert_eq!(q_st, StatusCode::OK);
    assert_eq!(q_v["fenced"], true);
    assert!(q_v["installation"]["generation_epoch"].as_u64().unwrap() > ep0);

    for (action_body, exp) in [
        (json!({ "action": "recover" }), "active"),
        (json!({ "action": "activate" }), "active"),
        (json!({ "action": "suspend" }), "suspended"),
        (json!({ "action": "restart" }), "active"),
    ] {
        let (st, v) = send_json(
            &app,
            Method::POST,
            "/v1/isolation/installations/inst_lc_1/lifecycle",
            Some("tok_lc"),
            &[],
            Some(action_body),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "failed transition -> {exp}: {v}");
        assert_eq!(v["installation"]["lifecycle_state"], exp);
    }

    // Enqueue a stale-epoch message mimicking an external Cloudflare/Redis delayed redelivery at epoch 1
    let stale_sub = fabric
        .submit_run(
            "ten_lc",
            None,
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: Some("pool_lc".to_string()),
                required_capabilities: vec![],
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "stale redelivery probe".to_string(),
                }],
                stream: false,
                application_id: Some(APP_ID_FEDERATED_INFERENCE.to_string()),
                tenant_application_id: Some("inst_lc_1".to_string()),
            },
        )
        .unwrap();
    let _ = fabric
        .queue
        .cancel_queued_for_boundary("ten_lc", None, Some("inst_lc_1"));
    fabric.queue.enqueue(galxai::execution::QueueMessage {
        run_id: stale_sub.run_id.clone(),
        tenant_id: "ten_lc".to_string(),
        application_id: Some(APP_ID_FEDERATED_INFERENCE.to_string()),
        tenant_application_id: Some("inst_lc_1".to_string()),
        installation_epoch: Some(1),
    });
    let _ = fabric.process_next_queue_item();
    assert_eq!(
        fabric
            .ledger
            .get_run_for_tenant("ten_lc", &stale_sub.run_id)
            .unwrap()
            .status,
        RunStatus::Failed
    );

    for (action_body, exp) in [
        (
            json!({ "action": "upgrade", "target_version": "2.0.0" }),
            "active",
        ),
        (json!({ "action": "rollback" }), "active"),
        (json!({ "action": "uninstall" }), "uninstalled"),
    ] {
        let (st, v) = send_json(
            &app,
            Method::POST,
            "/v1/isolation/installations/inst_lc_1/lifecycle",
            Some("tok_lc"),
            &[],
            Some(action_body),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "failed transition -> {exp}: {v}");
        assert_eq!(v["installation"]["lifecycle_state"], exp);
    }

    // Verify fenced pre-quarantine run was stopped cleanly rather than surviving to execute
    let pre_run_rec = fabric
        .ledger
        .get_run_for_tenant("ten_lc", &pre_q_run)
        .unwrap();
    assert_eq!(pre_run_rec.status, RunStatus::Failed);
    let _ = SharedDependencyKind::D1Ledger;
    let _ = InstallationLifecycleState::Active;
}
