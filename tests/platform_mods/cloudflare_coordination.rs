// [LAYER: UI]
//! Multi-replica Cloudflare-native coordination tests proving zero-Redis horizontal
//! coherence in production via:
//! 1. `CmsCoordinationDO` SQLite HTTP bridge (`/internal/coordination/:namespace/*`).
//! 2. Bare Cloudflare R2 S3 conditional writes (`If-None-Match: *`, `If-Match: <etag>`)
//!    returning `412 Precondition Failed` on CAS mismatch + R2 exclusive leases.

use galxai::domain::types::{
    CmsPageOverlay, CmsPublishTarget, CmsVisibility, CreateCmsAppRequest, CreateOrderRequest,
    CreateProductRequest, FabricError, LoginPortalRequest, OrderLineInput, PublishCmsRequest,
    RegisterPortalUserRequest,
};
use galxai::infrastructure::cf_coordination::CloudflareCoordinationClient;
use galxai::{build_production_fabric_with_cloudflare, CloudflareBackendConfig};

#[path = "../common/cloudflare_mocks.rs"]
mod cloudflare_mocks;
use cloudflare_mocks::{spawn_mock_conditional_r2, spawn_mock_coordination_do};

fn sample_page(title: &str) -> CmsPageOverlay {
    CmsPageOverlay {
        slug: "home".to_string(),
        title: title.to_string(),
        badge: "Home".to_string(),
        summary: "Cloudflare native distributed site".to_string(),
        body: vec!["Zero-Redis production coordination".to_string()],
        sections: vec![],
        nav_placement: None,
        nav_group: None,
        translations: std::collections::BTreeMap::new(),
        version: 1,
        sha256_hash: String::new(),
        updated_at: None,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_cloudflare_do_multi_replica_cms_and_ops_coherence_without_redis() {
    let do_base = spawn_mock_coordination_do("cf_internal_secret_xyz").await;

    let cf_cfg = CloudflareBackendConfig {
        account_id: "acct_cf_prod".to_string(),
        api_token: "tok_cf_prod".to_string(),
        coordination_url: Some(do_base.clone()),
        internal_secret: Some("cf_internal_secret_xyz".to_string()),
        ..Default::default()
    };

    // Build two diskless replicas configured purely with Cloudflare DO coordination (zero Redis)
    let rep_a =
        build_production_fabric_with_cloudflare("cf-prod-master-secret", None, true, &cf_cfg)
            .unwrap();
    let rep_b =
        build_production_fabric_with_cloudflare("cf-prod-master-secret", None, true, &cf_cfg)
            .unwrap();

    assert!(rep_a.cms_ops.start_coherence_subscriber());
    assert!(rep_b.cms_ops.start_coherence_subscriber());
    assert!(rep_a.cms_bridge.start_coherence_subscriber());
    assert!(rep_b.cms_bridge.start_coherence_subscriber());

    // Direct DO CAS conflict check + unauthorized secret rejection
    let do_bad = CloudflareCoordinationClient::new(&do_base, "cms_ops", "wrong_secret");
    assert!(do_bad.get_ver("k").await.is_err());
    let do_ok =
        CloudflareCoordinationClient::new(&do_base, "direct_test", "cf_internal_secret_xyz");
    assert_eq!(
        do_ok
            .cas_state("k1", Some(0), Some(1), b"one")
            .await
            .unwrap(),
        Some(1)
    );
    assert_eq!(
        do_ok
            .cas_state("k1", Some(0), Some(2), b"stale")
            .await
            .unwrap(),
        None,
        "stale expected_ver=0 must fail CAS on CmsCoordinationDO"
    );

    // Replica A creates and publishes CMS site under slug "cf-do-store"
    let app = rep_a
        .cms_bridge
        .create_app(
            "tenant_cf",
            CreateCmsAppRequest {
                app_id: Some("app_cf_do_1".to_string()),
                name: "CF Native Commerce".to_string(),
                description: "Durable Object coordinated store".to_string(),
                model: "claude-sonnet-4-5".to_string(),
                pool_id: None,
                files: vec![],
                pages: vec![sample_page("CF Native Commerce")],
            },
        )
        .unwrap();
    rep_a
        .cms_bridge
        .publish_to_press(
            "tenant_cf",
            &app.app_id,
            PublishCmsRequest {
                publish_target: CmsPublishTarget::Heav3nsPress,
                slug: "cf-do-store".to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
            },
        )
        .unwrap();

    // Replica B resolves slug immediately & sees app in list_apps without Redis or shared disk
    assert_eq!(rep_b.cms_bridge.list_apps("tenant_cf").len(), 1);
    let resolved_b = rep_b
        .cms_bridge
        .get_published_by_slug("cf-do-store", None)
        .unwrap();
    assert_eq!(resolved_b.app_id, "app_cf_do_1");

    // Another tenant on Replica B cannot hijack slug "cf-do-store"
    let other_app = rep_b
        .cms_bridge
        .create_app(
            "tenant_rogue",
            CreateCmsAppRequest {
                app_id: Some("app_cf_rogue".to_string()),
                name: "Rogue Store".to_string(),
                description: "Attempt collision".to_string(),
                model: "claude-sonnet-4-5".to_string(),
                pool_id: None,
                files: vec![],
                pages: vec![sample_page("Rogue")],
            },
        )
        .unwrap();
    assert!(matches!(
        rep_b.cms_bridge.publish_to_press(
            "tenant_rogue",
            &other_app.app_id,
            PublishCmsRequest {
                publish_target: CmsPublishTarget::Heav3nsPress,
                slug: "cf-do-store".to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
            },
        ),
        Err(FabricError::BadRequest(_))
    ));

    // Replica A creates staff owner + product; Replica B registers customer, signs in, & orders
    let owner_a = rep_a
        .cms_ops
        .owner_sso_login("cf-do-store", "app_cf_do_1", "tenant_cf", "Owner CF")
        .unwrap();
    let prod = rep_a
        .cms_ops
        .create_product(
            "cf-do-store",
            &owner_a.token,
            CreateProductRequest {
                sku: "CF-DO-01".to_string(),
                title: "Workers KV Token".to_string(),
                category: Some("Edge".to_string()),
                price_cents: 4500,
                currency: Some("USD".to_string()),
                initial_stock: Some(8),
                supplier_id: None,
                ..Default::default()
            },
        )
        .unwrap();

    let reg_b = rep_b
        .cms_ops
        .register_user(
            "cf-do-store",
            "app_cf_do_1",
            RegisterPortalUserRequest {
                email: "cf.buyer@example.com".to_string(),
                display_name: "CF Buyer".to_string(),
                password: "CloudflarePass#2026".to_string(),
                role: None,
                team: None,
            },
            None,
            false,
        )
        .unwrap();
    let login_b = rep_b
        .cms_ops
        .login_user(
            "cf-do-store",
            "app_cf_do_1",
            LoginPortalRequest {
                email: "cf.buyer@example.com".to_string(),
                password: "CloudflarePass#2026".to_string(),
                required_portal: None,
            },
        )
        .unwrap();
    assert_eq!(login_b.user.user_id, reg_b.user.user_id);

    let ord = rep_b
        .cms_ops
        .create_order(
            "cf-do-store",
            "app_cf_do_1",
            &login_b.token,
            CreateOrderRequest {
                customer_id: None,
                warehouse_id: None,
                items: vec![OrderLineInput {
                    product_id: prod.product_id,
                    quantity: 3,
                    ..Default::default()
                }],
                discount_cents: Some(0),
                tax_bps: Some(0),
                payment_method: None,
                ..Default::default()
            },
        )
        .unwrap();

    let snap_a = rep_a
        .cms_ops
        .get_workspace_snapshot("cf-do-store", "app_cf_do_1", &owner_a.token)
        .unwrap();
    assert!(snap_a.orders.iter().any(|o| o.order_id == ord.order_id));

    // Replica A records analytics visit + owner online presence -> Replica B sees both via CmsCoordinationDO
    rep_a
        .cms_bridge
        .record_site_visit("cf-do-store", "home", "fp_cf_1", None, Some("qr"), None)
        .unwrap();
    rep_a
        .cms_bridge
        .set_owner_chat_presence("tenant_cf", "app_cf_do_1", true)
        .unwrap();
    let analytics_b = rep_b
        .cms_bridge
        .get_site_analytics_by_slug("cf-do-store", None)
        .unwrap();
    assert_eq!(analytics_b.total_visits, 1);
    assert!(rep_b
        .cms_bridge
        .get_owner_chat_presence("cf-do-store", None)
        .unwrap());

    // Replica A deletes site -> Replica B immediately stops resolving slug and lists 0 apps
    rep_a
        .cms_bridge
        .delete_app("tenant_cf", "app_cf_do_1")
        .unwrap();
    assert!(rep_b.cms_bridge.list_apps("tenant_cf").is_empty());
    assert!(matches!(
        rep_b.cms_bridge.get_published_by_slug("cf-do-store", None),
        Err(FabricError::ArtifactNotFound(_))
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_cloudflare_r2_conditional_cas_and_leases_without_redis_or_do() {
    let r2_endpoint = spawn_mock_conditional_r2().await;

    let cf_cfg = CloudflareBackendConfig {
        account_id: "acct_cf_r2only".to_string(),
        api_token: "tok_r2only".to_string(),
        r2_bucket: Some("galxai-r2".to_string()),
        r2_endpoint: Some(r2_endpoint),
        r2_access_key_id: Some("r2_ak".to_string()),
        r2_secret_access_key: Some("r2_sk".to_string()),
        ..Default::default()
    };

    // Bare Cloudflare R2 replicas (no coordination_url, no Redis, no shared disk)
    let rep_a =
        build_production_fabric_with_cloudflare("r2-only-master-secret", None, true, &cf_cfg)
            .unwrap();
    let rep_b =
        build_production_fabric_with_cloudflare("r2-only-master-secret", None, true, &cf_cfg)
            .unwrap();

    // 1. Direct S3 If-None-Match: * and If-Match: <etag> HTTP 412 CAS checks
    let etag1 = rep_a
        .r2
        .put_bytes_cas("cas/r2_probe.json", br#"{"step":1}"#.to_vec(), None)
        .unwrap()
        .expect("R2 mock returns ETag");
    assert!(matches!(
        rep_b
            .r2
            .put_bytes_cas("cas/r2_probe.json", br#"{"step":9}"#.to_vec(), None)
            .unwrap_err(),
        FabricError::Conflict(_)
    ));
    let _etag2 = rep_a
        .r2
        .put_bytes_cas("cas/r2_probe.json", br#"{"step":2}"#.to_vec(), Some(&etag1))
        .unwrap();
    assert!(matches!(
        rep_b
            .r2
            .put_bytes_cas("cas/r2_probe.json", br#"{"step":3}"#.to_vec(), Some(&etag1))
            .unwrap_err(),
        FabricError::Conflict(_)
    ));

    // 2. Exclusive Cloudflare R2 conditional lease lock across replicas
    assert!(rep_a
        .r2
        .acquire_cf_lease("locks/r2_site.json", "owner_a", 10_000)
        .unwrap());
    assert!(!rep_b
        .r2
        .acquire_cf_lease("locks/r2_site.json", "owner_b", 10_000)
        .unwrap());
    rep_a.r2.release_cf_lease("locks/r2_site.json", "owner_a");
    assert!(rep_b
        .r2
        .acquire_cf_lease("locks/r2_site.json", "owner_b", 10_000)
        .unwrap());
    rep_b.r2.release_cf_lease("locks/r2_site.json", "owner_b");

    // 3. Cross-replica CmsOpsStore & Heav3nsPressBridge over R2 ETag coherence alone
    let app = rep_a
        .cms_bridge
        .create_app(
            "tenant_r2",
            CreateCmsAppRequest {
                app_id: Some("app_r2_1".to_string()),
                name: "R2 Coherent Store".to_string(),
                description: "R2 ETag conditional CAS store".to_string(),
                model: "claude-sonnet-4-5".to_string(),
                pool_id: None,
                files: vec![],
                pages: vec![sample_page("R2 Coherent Store")],
            },
        )
        .unwrap();
    rep_a
        .cms_bridge
        .publish_to_press(
            "tenant_r2",
            &app.app_id,
            PublishCmsRequest {
                publish_target: CmsPublishTarget::Heav3nsPress,
                slug: "r2-only-store".to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
            },
        )
        .unwrap();

    let resolved_b = rep_b
        .cms_bridge
        .get_published_by_slug("r2-only-store", None)
        .unwrap();
    assert_eq!(resolved_b.app_id, "app_r2_1");

    let owner_a = rep_a
        .cms_ops
        .owner_sso_login("r2-only-store", "app_r2_1", "tenant_r2", "R2 Owner")
        .unwrap();
    let reg_b = rep_b
        .cms_ops
        .register_user(
            "r2-only-store",
            "app_r2_1",
            RegisterPortalUserRequest {
                email: "r2.buyer@example.com".to_string(),
                display_name: "R2 Buyer".to_string(),
                password: "R2Conditional#2026".to_string(),
                role: None,
                team: None,
            },
            None,
            false,
        )
        .unwrap();
    let snap_a = rep_a
        .cms_ops
        .get_workspace_snapshot("r2-only-store", "app_r2_1", &owner_a.token)
        .unwrap();
    assert!(snap_a.users.iter().any(|u| u.user_id == reg_b.user.user_id));

    // Delete on Replica A propagates through R2 DELETE + HEAD 404 eviction to Replica B
    rep_a
        .cms_bridge
        .delete_app("tenant_r2", "app_r2_1")
        .unwrap();
    assert!(matches!(
        rep_b
            .cms_bridge
            .get_published_by_slug("r2-only-store", None),
        Err(FabricError::ArtifactNotFound(_))
    ));
}
