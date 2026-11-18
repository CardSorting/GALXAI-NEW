// [LAYER: UI]
//! Commission 19 Automated Isolation Suite — Boundary & Data Isolation Checks:
//! - Cross-Tenant Inference, Quotas (anti-escalation), Cache Efficiency, CAS Storage & Bundle GC
//! - Cross-Tenant CMS Ops, App-ID Collision, Slug/Delete Hijack, Owner SSO, Presence, Chat SSE, Corrupt R2 Fail-Closed
//! - Cross-Application Isolation Within a Single Tenant (Tokens, JoyRide Cache, Single-Flight, Idempotency)
//! - Cross-Installation Isolation Within Same Application & Tenant (Pool Confinement, Budgets, Health, Scoped Tokens)

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::json;
use tower::ServiceExt;

use crate::c19_harness;
use c19_harness::{
    default_cms_page, register_shard_pool, send_json, signup_tenant, InternalSecretGuard,
    TempDirGuard,
};

use galxai::api::build_router;
use galxai::core::joyride::ExecutionIdentityV1;
use galxai::domain::types::{
    ChatMessage, CmsChatMessage, CmsPublishTarget, CmsVisibility, CreateCmsAppRequest,
    CreateInstallationRequest, CreateScopedTokenRequest, FailureClassification, InferenceTierKind,
    InstallationResourceLimits, IsolationBoundaryKind, ProviderKind, PublishCmsRequest,
    RegisterApplicationRequest, RunSubmissionRequest, APP_ID_FEDERATED_INFERENCE,
};
use galxai::execution::CmsChatSignal;
use galxai::{build_default_fabric, build_production_fabric};

#[tokio::test]
async fn test_c19_cross_tenant_inference_quota_cache_cas_and_audit_isolation() {
    let dir = TempDirGuard::new("galxai_c19_tenant_core");
    let fabric = build_production_fabric("c19-master", Some(&dir.0), true).unwrap();
    let app = build_router(fabric.clone());

    let (tid_a, tok_a, _) = signup_tenant(&app, "alice-c19@example.com", "Alpha C19").await;
    let (tid_b, tok_b, _) = signup_tenant(&app, "bob-c19@example.com", "Beta C19").await;
    register_shard_pool(&fabric, &tid_a, "shard_a", "pool_a", "sk-a-secret", 8);
    register_shard_pool(&fabric, &tid_b, "shard_b", "pool_b", "sk-b-secret", 8);

    // 1. Submit run for Tenant A via API
    let (sub_st, sub_v) = send_json(
        &app,
        Method::POST,
        "/v1/runs",
        Some(&tok_a),
        &[],
        Some(json!({
            "model": "gpt-4o",
            "provider": "openai",
            "input": [{"role": "user", "content": "Confidential Tenant A query"}],
            "stream": false
        })),
    )
    .await;
    assert_eq!(sub_st, StatusCode::ACCEPTED);
    let run_id_a = sub_v["run_id"].as_str().unwrap();

    // 2. Cross-tenant probing from Tenant B must return 403 and emit IsolationViolation
    for uri in [
        format!("/v1/runs/{run_id_a}"),
        format!("/v1/runs/{run_id_a}/events"),
        format!("/v1/runs/{run_id_a}/result"),
        format!("/v1/runs/{run_id_a}/manifest"),
    ] {
        let (st, err_v) = send_json(&app, Method::GET, &uri, Some(&tok_b), &[], None).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "expected 403 on {uri}: {err_v}");
        assert_eq!(err_v["error"]["code"], "cross_tenant_forbidden");
    }
    let b_events = fabric.isolation.list_attribution_events(&tid_b, None, None);
    assert!(
        b_events.iter().any(|e| {
            e.boundary == IsolationBoundaryKind::Tenant
                && e.classification == FailureClassification::IsolationViolation
        }),
        "expected IsolationViolation attribution event on cross-tenant probe"
    );

    // 3. Per-tenant efficiency isolation on /v1/cache/stats
    let (comp_st, _) = send_json(
        &app,
        Method::POST,
        "/v1/compress",
        Some(&tok_a),
        &[],
        Some(json!([{"role": "user", "content": "{\n    \"hello\": \"world\",\n    \"items\": [\n        1,\n        2,\n        3,\n        4\n    ],\n    \"note\": \"compress pretty json payload\"\n}"}])),
    )
    .await;
    assert_eq!(comp_st, StatusCode::OK);
    let (_, stats_a) = send_json(
        &app,
        Method::GET,
        "/v1/cache/stats",
        Some(&tok_a),
        &[],
        None,
    )
    .await;
    let (_, stats_b) = send_json(
        &app,
        Method::GET,
        "/v1/cache/stats",
        Some(&tok_b),
        &[],
        None,
    )
    .await;
    assert!(
        stats_a["efficiency"]["bytes_reduced_compression"]
            .as_u64()
            .unwrap()
            > 0
    );
    assert_eq!(stats_b["efficiency"]["bytes_reduced_compression"], 0);

    // 4. Quota anti-escalation: block self-service Enterprise and above-ceiling custom overrides
    {
        let _no_env = InternalSecretGuard::cleared().await;
        let (ent_st, _) = send_json(
            &app,
            Method::PUT,
            "/v1/quotas/tier",
            Some(&tok_b),
            &[],
            Some(json!({ "tier": "enterprise" })),
        )
        .await;
        assert_eq!(ent_st, StatusCode::FORBIDDEN);

        let (ceil_st, _) = send_json(
            &app,
            Method::PUT,
            "/v1/quotas/tier",
            Some(&tok_b),
            &[],
            Some(json!({ "tier": "free", "custom_max_shards": 500 })),
        )
        .await;
        assert_eq!(ceil_st, StatusCode::FORBIDDEN);

        // Downgrade B to Free within ceiling (permitted), while admin can grant Enterprise
        let (free_st, _) = send_json(
            &app,
            Method::PUT,
            "/v1/quotas/tier",
            Some(&tok_b),
            &[],
            Some(json!({ "tier": "free" })),
        )
        .await;
        assert_eq!(free_st, StatusCode::OK);
    }

    {
        let _adm = InternalSecretGuard::new("c19-iso-admin").await;
        let (adm_st, _) = send_json(
            &app,
            Method::PUT,
            "/v1/quotas/tier",
            Some(&tok_a),
            &[("x-galxai-internal-secret", "c19-iso-admin")],
            Some(json!({ "tier": "enterprise" })),
        )
        .await;
        assert_eq!(adm_st, StatusCode::OK);
    }

    // 5. Published CMS bundle CAS preservation during GC & Free-tier CAS storage cap (64 MiB)
    let cms = fabric
        .cms_bridge
        .create_app(
            &tid_b,
            CreateCmsAppRequest {
                app_id: Some("c19-cas-site".to_string()),
                name: "CAS Keep Site".to_string(),
                description: "Keep published bundle".to_string(),
                model: "gpt-4o".to_string(),
                pool_id: None,
                files: vec![],
                pages: vec![default_cms_page()],
            },
        )
        .unwrap();
    let pub_app = fabric
        .cms_bridge
        .publish_to_press(
            &tid_b,
            &cms.app_id,
            PublishCmsRequest {
                publish_target: CmsPublishTarget::Heav3nsPress,
                slug: "c19-cas-keep".to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
            },
        )
        .unwrap();
    let keep_hash = pub_app.published.unwrap().bundle_cas_hash;
    let (_, orphan_hash) = fabric.r2.put_cas_blob(&tid_b, b"orphan-blob".to_vec());
    let _purged = fabric.r2.garbage_collect_cas_blobs(&tid_b).unwrap();
    assert!(fabric.r2.cas_blob_exists(&tid_b, &keep_hash));
    assert!(!fabric.r2.cas_blob_exists(&tid_b, &orphan_hash));

    // Tenant B (Free tier = 64 MiB cap): 63.5 MiB + 1 MiB CAS upload exceeds cap and fails 429
    let (_, _seed_hash) = fabric
        .r2
        .put_cas_blob(&tid_b, vec![b'x'; 63 * 1024 * 1024 + 512 * 1024]);
    let oversized = vec![b'y'; 1024 * 1024];
    let cas_req = Request::builder()
        .method(Method::POST)
        .uri("/v1/cas")
        .header("authorization", format!("Bearer {tok_b}"))
        .body(Body::from(oversized))
        .unwrap();
    let cas_resp = app.clone().oneshot(cas_req).await.unwrap();
    assert_eq!(cas_resp.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn test_c19_cross_tenant_cms_ops_sso_delete_chat_sse_and_corrupt_fail_closed() {
    let dir = TempDirGuard::new("galxai_c19_cms_iso");
    let fabric = build_production_fabric("c19-master-cms", Some(&dir.0), true).unwrap();
    let app = build_router(fabric.clone());

    let (tid_a, tok_a, _) = signup_tenant(&app, "cms-a@example.com", "CMS Alpha").await;
    let (_tid_b, tok_b, _) = signup_tenant(&app, "cms-b@example.com", "CMS Beta").await;

    // 1. Tenant A creates & publishes a CMS app
    let (c_st, c_v) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps",
        Some(&tok_a),
        &[],
        Some(json!({
            "app_id": "shop-c19",
            "name": "Alpha Shop",
            "description": "Tenant A Store",
            "model": "gpt-4o",
            "files": [],
            "pages": [{
                "slug": "home",
                "title": "Home",
                "badge": "Shop",
                "summary": "Alpha Store",
                "body": ["Welcome"]
            }]
        })),
    )
    .await;
    assert_eq!(c_st, StatusCode::CREATED, "{c_v}");

    // Reserved "default" slug must be rejected
    let (def_st, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps/shop-c19/publish",
        Some(&tok_a),
        &[],
        Some(json!({
            "publish_target": "heav3ns-press",
            "slug": "default",
            "visibility": "public"
        })),
    )
    .await;
    assert_eq!(def_st, StatusCode::BAD_REQUEST);

    let (pub_st, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps/shop-c19/publish",
        Some(&tok_a),
        &[],
        Some(json!({
            "publish_target": "heav3ns-press",
            "slug": "c19-alpha-store",
            "visibility": "public"
        })),
    )
    .await;
    assert_eq!(pub_st, StatusCode::OK);

    // 2. Tenant B cannot collide on Tenant A's app_id or claim unpublished app_id == victim's slug to delete site state
    let (col_st, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps",
        Some(&tok_b),
        &[],
        Some(json!({
            "app_id": "shop-c19",
            "name": "Steal App Id",
            "description": "Attacker",
            "model": "gpt-4o",
            "files": [],
            "pages": []
        })),
    )
    .await;
    assert_eq!(col_st, StatusCode::FORBIDDEN);

    let (slug_col_st, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/apps",
        Some(&tok_b),
        &[],
        Some(json!({
            "app_id": "c19-alpha-store",
            "name": "Slug Squat App",
            "description": "Attacker",
            "model": "gpt-4o",
            "files": [],
            "pages": []
        })),
    )
    .await;
    assert!(
        slug_col_st == StatusCode::FORBIDDEN || slug_col_st == StatusCode::CONFLICT,
        "unexpected status {slug_col_st}"
    );

    // 3. Cross-tenant owner SSO on Tenant A's slug must fail 403 and preserve Tenant A site state
    let (sso_a_st, sso_a) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/c19-alpha-store/auth/owner-sso",
        Some(&tok_a),
        &[],
        None,
    )
    .await;
    assert_eq!(sso_a_st, StatusCode::OK);
    assert!(sso_a["token"].as_str().is_some());

    let (sso_b_st, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/c19-alpha-store/auth/owner-sso",
        Some(&tok_b),
        &[],
        None,
    )
    .await;
    assert_eq!(sso_b_st, StatusCode::FORBIDDEN);

    // 4. Owner chat SSE stream filters strictly by (tenant_id, app_id)
    let sse_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/v1/cms/apps/shop-c19/chat/events")
                .header("authorization", format!("Bearer {tok_a}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sse_resp.status(), StatusCode::OK);
    let mut body = sse_resp.into_body();

    // Emit spoofed signal for foreign tenant on same app_id, then genuine signal for tid_a
    fabric.broadcast_cms_chat(
        "foreign_tenant_id",
        "shop-c19",
        CmsChatMessage {
            id: "msg_foreign".to_string(),
            thread_id: "thr_x".to_string(),
            sender_role: galxai::domain::types::ChatSenderRole::Visitor,
            sender_name: "Attacker".to_string(),
            body: "FOREIGN_SECRET_LEAK".to_string(),
            is_internal: false,
            created_at: chrono::Utc::now(),
        },
    );
    fabric.broadcast_cms_chat_signal(CmsChatSignal::Presence {
        tenant_id: tid_a.clone(),
        app_id: "shop-c19".to_string(),
        online: true,
    });

    let frame = tokio::time::timeout(Duration::from_secs(2), body.frame())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
        .into_data()
        .unwrap();
    let frame_txt = String::from_utf8_lossy(&frame);
    assert!(!frame_txt.contains("FOREIGN_SECRET_LEAK"));
    assert!(frame_txt.contains(&tid_a));

    // 5. Corrupt R2 CMS Ops state fails closed rather than silently resetting to empty default
    fabric
        .r2
        .put_bytes("cms/ops/shop-c19/state.json", b"{corrupt-json".to_vec());
    let (corrupt_st, _) = send_json(
        &app,
        Method::POST,
        "/v1/cms/sites/c19-alpha-store/ops/cart",
        None,
        &[],
        None,
    )
    .await;
    assert!(corrupt_st.is_client_error() || corrupt_st.is_server_error());
}

#[tokio::test]
async fn test_c19_cross_application_isolation_within_single_tenant() {
    let fabric = build_default_fabric("c19-app-iso-secret");
    let app = build_router(fabric.clone());
    let (tid, tok_owner, _) = signup_tenant(&app, "multi-app@example.com", "MultiApp Tenant").await;
    register_shard_pool(&fabric, &tid, "shard_shared", "pool_shared", "sk-shared", 8);

    // Register two applications
    for app_id in ["app_alpha", "app_beta"] {
        let (st, v) = send_json(
            &app,
            Method::POST,
            "/v1/isolation/applications",
            Some(&tok_owner),
            &[],
            Some(
                serde_json::to_value(RegisterApplicationRequest {
                    application_id: app_id.to_string(),
                    name: format!("App {app_id}"),
                    description: "Test app".to_string(),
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
        assert_eq!(st, StatusCode::CREATED, "register {app_id}: {v}");

        let (ist, iv) = send_json(
            &app,
            Method::POST,
            "/v1/isolation/installations",
            Some(&tok_owner),
            &[],
            Some(json!({
                "tenant_application_id": format!("inst_{app_id}"),
                "application_id": app_id,
                "auto_activate": true
            })),
        )
        .await;
        assert_eq!(ist, StatusCode::CREATED, "install {app_id}: {iv}");
    }

    // Mint application-pinned tokens for app_alpha vs app_beta
    let (t1_st, t1_v) = send_json(
        &app,
        Method::POST,
        "/v1/auth/tokens",
        Some(&tok_owner),
        &[],
        Some(
            serde_json::to_value(CreateScopedTokenRequest {
                label: "alpha-pinned".to_string(),
                role_id: "tenant_owner".to_string(),
                scopes_override: None,
                application_id: Some("app_alpha".to_string()),
                tenant_application_id: None,
                expires_in_hours: Some(1),
            })
            .unwrap(),
        ),
    )
    .await;
    assert_eq!(t1_st, StatusCode::CREATED, "{t1_v}");
    let tok_alpha = t1_v["bearer_token"].as_str().unwrap();

    let (_, t2_v) = send_json(
        &app,
        Method::POST,
        "/v1/auth/tokens",
        Some(&tok_owner),
        &[],
        Some(
            serde_json::to_value(CreateScopedTokenRequest {
                label: "beta-pinned".to_string(),
                role_id: "tenant_owner".to_string(),
                scopes_override: None,
                application_id: Some("app_beta".to_string()),
                tenant_application_id: None,
                expires_in_hours: Some(1),
            })
            .unwrap(),
        ),
    )
    .await;
    let tok_beta = t2_v["bearer_token"].as_str().unwrap();

    // Submit identical prompt + identical Idempotency-Key under app_alpha vs app_beta
    let payload = json!({
        "model": "gpt-4o",
        "provider": "openai",
        "input": [{"role": "user", "content": "Shared prompt across applications"}],
        "stream": false
    });
    let (sa, va) = send_json(
        &app,
        Method::POST,
        "/v1/runs",
        Some(tok_alpha),
        &[("idempotency-key", "shared-idem-c19")],
        Some(payload.clone()),
    )
    .await;
    let (sb, vb) = send_json(
        &app,
        Method::POST,
        "/v1/runs",
        Some(tok_beta),
        &[("idempotency-key", "shared-idem-c19")],
        Some(payload),
    )
    .await;
    assert_eq!(sa, StatusCode::ACCEPTED, "{va}");
    assert_eq!(sb, StatusCode::ACCEPTED, "{vb}");
    assert_ne!(
        va["run_id"], vb["run_id"],
        "idempotency key leaked across apps"
    );

    // Cross-application token probing is blocked with 403 cross_application_forbidden
    let run_beta = vb["run_id"].as_str().unwrap();
    let (probe_st, probe_v) = send_json(
        &app,
        Method::GET,
        &format!("/v1/runs/{run_beta}"),
        Some(tok_alpha),
        &[],
        None,
    )
    .await;
    assert_eq!(probe_st, StatusCode::FORBIDDEN);
    assert_eq!(probe_v["error"]["code"], "cross_application_forbidden");

    let (sub_cross_st, _) = send_json(
        &app,
        Method::POST,
        "/v1/runs",
        Some(tok_alpha),
        &[],
        Some(json!({
            "model": "gpt-4o",
            "provider": "openai",
            "application_id": "app_beta",
            "input": [{"role": "user", "content": "Cross app attempt"}],
            "stream": false
        })),
    )
    .await;
    assert_eq!(sub_cross_st, StatusCode::FORBIDDEN);

    // Execute app_alpha then execute app_beta -> app_beta must not hit app_alpha's JoyRide cache
    let _ = fabric.process_next_queue_item().unwrap().unwrap();
    let _ = fabric.process_next_queue_item().unwrap().unwrap();
    let beta_res = fabric.r2.load_result(&tid, run_beta).unwrap();
    assert!(!beta_res.output_text.is_empty());
    let beta_run = fabric.ledger.get_run_for_tenant(&tid, run_beta).unwrap();
    assert!(
        beta_run.usage.as_ref().is_some_and(|u| u.total_tokens > 0),
        "app_beta should execute on provider rather than zero-token JoyRide reuse from app_alpha"
    );

    // Cross-app Single-Flight keys must not coalesce across app boundaries
    let sf_req_a = RunSubmissionRequest {
        model: "gpt-4o".to_string(),
        provider: Some(ProviderKind::OpenAI),
        pool_id: None,
        required_capabilities: vec![],
        input: vec![ChatMessage {
            role: "user".to_string(),
            content: "sf-cross-app".to_string(),
        }],
        stream: false,
        application_id: Some("app_alpha".to_string()),
        tenant_application_id: Some("inst_app_alpha".to_string()),
    };
    let sf_req_b = RunSubmissionRequest {
        application_id: Some("app_beta".to_string()),
        tenant_application_id: Some("inst_app_beta".to_string()),
        ..sf_req_a.clone()
    };
    let id_a = ExecutionIdentityV1::from_submission_scoped(
        &tid,
        &sf_req_a,
        Some("app_alpha"),
        Some("inst_app_alpha"),
        Some(1),
    )
    .compute_cache_key();
    let id_b = ExecutionIdentityV1::from_submission_scoped(
        &tid,
        &sf_req_b,
        Some("app_beta"),
        Some("inst_app_beta"),
        Some(1),
    )
    .compute_cache_key();
    assert_ne!(id_a, id_b);
    let join_a = fabric
        .single_flight
        .enter_or_wait_with_stale_threshold_scoped(
            &tid,
            "app_alpha:inst_app_alpha",
            "key_sf",
            "run_sf_a",
            Duration::from_secs(1),
            Duration::from_secs(5),
        );
    let join_b = fabric
        .single_flight
        .enter_or_wait_with_stale_threshold_scoped(
            &tid,
            "app_beta:inst_app_beta",
            "key_sf",
            "run_sf_b",
            Duration::from_secs(1),
            Duration::from_secs(5),
        );
    assert!(matches!(
        join_a,
        galxai::core::joyride::FlightJoinResult::Leader(_)
    ));
    assert!(matches!(
        join_b,
        galxai::core::joyride::FlightJoinResult::Leader(_)
    ));
}

#[tokio::test]
async fn test_c19_cross_installation_isolation_same_app_same_tenant() {
    let fabric = build_default_fabric("c19-inst-iso-secret");
    let app = build_router(fabric.clone());
    let (tid, tok_owner, _) = signup_tenant(&app, "inst-iso@example.com", "MultiInst Tenant").await;
    register_shard_pool(&fabric, &tid, "shard_p1", "pool_1", "sk-p1", 8);
    register_shard_pool(&fabric, &tid, "shard_p2", "pool_2", "sk-p2", 8);

    let mut cfg1 = BTreeMap::new();
    cfg1.insert("env".to_string(), "staging".to_string());
    let inst1 = fabric
        .isolation
        .create_installation(
            &tid,
            InferenceTierKind::Standard,
            CreateInstallationRequest {
                tenant_application_id: Some("inst_staging".to_string()),
                application_id: APP_ID_FEDERATED_INFERENCE.to_string(),
                linked_cms_app_id: None,
                version: None,
                config: cfg1,
                allowed_pool_ids: vec!["pool_1".to_string()],
                resource_limits: Some(InstallationResourceLimits::default()),
                auto_activate: true,
            },
        )
        .unwrap();
    let mut cfg2 = BTreeMap::new();
    cfg2.insert("env".to_string(), "prod".to_string());
    let inst2 = fabric
        .isolation
        .create_installation(
            &tid,
            InferenceTierKind::Standard,
            CreateInstallationRequest {
                tenant_application_id: Some("inst_prod".to_string()),
                application_id: APP_ID_FEDERATED_INFERENCE.to_string(),
                linked_cms_app_id: None,
                version: None,
                config: cfg2,
                allowed_pool_ids: vec!["pool_2".to_string()],
                resource_limits: Some(InstallationResourceLimits::default()),
                auto_activate: true,
            },
        )
        .unwrap();
    assert_eq!(inst1.config.get("env").map(String::as_str), Some("staging"));
    assert_eq!(inst2.config.get("env").map(String::as_str), Some("prod"));

    // Mint installation-pinned bearer tokens
    let (_, tok1_v) = send_json(
        &app,
        Method::POST,
        "/v1/auth/tokens",
        Some(&tok_owner),
        &[],
        Some(json!({
            "label": "inst1-tok",
            "role_id": "tenant_owner",
            "application_id": APP_ID_FEDERATED_INFERENCE,
            "tenant_application_id": "inst_staging"
        })),
    )
    .await;
    let tok_inst1 = tok1_v["bearer_token"].as_str().unwrap();

    // 1. Pool confinement: inst_staging cannot target pool_2
    let (bad_pool_st, _) = send_json(
        &app,
        Method::POST,
        "/v1/runs",
        Some(tok_inst1),
        &[],
        Some(json!({
            "model": "gpt-4o",
            "provider": "openai",
            "pool_id": "pool_2",
            "input": [{"role": "user", "content": "Escape pool"}],
            "stream": false
        })),
    )
    .await;
    assert_eq!(bad_pool_st, StatusCode::FORBIDDEN);

    // 2. Installation-pinned token cannot inspect inst_prod health
    let (cross_inst_st, _) = send_json(
        &app,
        Method::GET,
        "/v1/isolation/installations/inst_prod/health",
        Some(tok_inst1),
        &[],
        None,
    )
    .await;
    assert_eq!(cross_inst_st, StatusCode::FORBIDDEN);

    // 3. Submit same prompt & Idempotency-Key across inst_staging and inst_prod
    let (r1_st, r1_v) = send_json(
        &app,
        Method::POST,
        "/v1/runs",
        Some(tok_inst1),
        &[("idempotency-key", "inst-idem-1")],
        Some(json!({
            "model": "gpt-4o",
            "provider": "openai",
            "pool_id": "pool_1",
            "input": [{"role": "user", "content": "Shared prompt across insts"}],
            "stream": false
        })),
    )
    .await;
    let (r2_st, r2_v) = send_json(
        &app,
        Method::POST,
        "/v1/runs",
        Some(&tok_owner),
        &[("idempotency-key", "inst-idem-1")],
        Some(json!({
            "model": "gpt-4o",
            "provider": "openai",
            "pool_id": "pool_2",
            "tenant_application_id": "inst_prod",
            "input": [{"role": "user", "content": "Shared prompt across insts"}],
            "stream": false
        })),
    )
    .await;
    assert_eq!(r1_st, StatusCode::ACCEPTED);
    assert_eq!(r2_st, StatusCode::ACCEPTED);
    assert_ne!(r1_v["run_id"], r2_v["run_id"]);

    let _ = fabric.process_next_queue_item().unwrap().unwrap();
    let _ = fabric.process_next_queue_item().unwrap().unwrap();
    let h1 = fabric
        .isolation
        .get_installation_health(&tid, "inst_staging")
        .unwrap();
    let h2 = fabric
        .isolation
        .get_installation_health(&tid, "inst_prod")
        .unwrap();
    assert_eq!(h1.daily_runs_used, 1);
    assert_eq!(h2.daily_runs_used, 1);
}
