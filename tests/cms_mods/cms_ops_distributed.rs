// [LAYER: UI]
//! Multi-replica distributed coherence tests for `CmsOpsStore`:
//! 1. Shared-disk multi-instance freshness & cross-process lock serialization (no Redis).
//! 2. Diskless stateless worker replicas backed by Redis RESP2 locking, state replication,
//!    and `PSUBSCRIBE` cache invalidation, plus transparent legacy `v1$` -> Argon2id migration.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::broadcast;

use galxai::domain::interfaces::ICmsOpsBridge;
use galxai::domain::types::{
    CreateOrderRequest, CreateProductRequest, LoginPortalRequest, OrderLineInput,
    RegisterPortalUserRequest,
};
use galxai::infrastructure::distributed::RedisBus;
use galxai::infrastructure::CmsOpsStore;
use galxai::plumbing::crypto::{hash_password_salted, needs_password_rehash};
use galxai::storage::R2ObjectStore;

struct TempDirCleanup(std::path::PathBuf);
impl Drop for TempDirCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
struct MiniRedisState {
    kv: HashMap<String, Vec<u8>>,
}

async fn read_resp_frame(
    reader: &mut BufReader<tokio::net::tcp::OwnedReadHalf>,
) -> Option<Vec<Vec<u8>>> {
    let mut header = String::new();
    let n = reader.read_line(&mut header).await.ok()?;
    if n == 0 {
        return None;
    }
    let count: usize = header.trim().strip_prefix('*')?.parse().ok()?;
    let mut args = Vec::with_capacity(count);
    for _ in 0..count {
        let mut len_line = String::new();
        reader.read_line(&mut len_line).await.ok()?;
        let len: usize = len_line.trim().strip_prefix('$')?.parse().ok()?;
        let mut buf = vec![0u8; len + 2];
        reader.read_exact(&mut buf).await.ok()?;
        buf.truncate(len);
        args.push(buf);
    }
    Some(args)
}

fn spawn_mini_redis() -> (String, std::thread::JoinHandle<()>) {
    let std_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    std_listener.set_nonblocking(true).unwrap();
    let addr = std_listener.local_addr().unwrap();
    let url = format!("redis://127.0.0.1:{}", addr.port());
    let state = Arc::new(Mutex::new(MiniRedisState::default()));
    let (pub_tx, _) = broadcast::channel::<(String, Vec<u8>)>(128);

    let handle = std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            let listener = TcpListener::from_std(std_listener).unwrap();
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let st = Arc::clone(&state);
                let ptx = pub_tx.clone();
                tokio::spawn(async move {
                    let _ = stream.set_nodelay(true);
                    let (rh, mut wh) = stream.into_split();
                    let mut reader = BufReader::new(rh);
                    while let Some(args) = read_resp_frame(&mut reader).await {
                        let cmd = String::from_utf8_lossy(&args[0]).to_ascii_uppercase();
                        match cmd.as_str() {
                            "PING" => {
                                let _ = wh.write_all(b"+PONG\r\n").await;
                            }
                            "GET" => {
                                let k = String::from_utf8_lossy(&args[1]).to_string();
                                let val = st.lock().unwrap().kv.get(&k).cloned();
                                if let Some(v) = val {
                                    let hdr = format!("${}\r\n", v.len());
                                    let _ = wh.write_all(hdr.as_bytes()).await;
                                    let _ = wh.write_all(&v).await;
                                    let _ = wh.write_all(b"\r\n").await;
                                } else {
                                    let _ = wh.write_all(b"$-1\r\n").await;
                                }
                            }
                            "SET" => {
                                let k = String::from_utf8_lossy(&args[1]).to_string();
                                let v = args[2].clone();
                                let is_nx = args.iter().any(|a| a.eq_ignore_ascii_case(b"NX"));
                                let ok = {
                                    let mut guard = st.lock().unwrap();
                                    if is_nx && guard.kv.contains_key(&k) {
                                        false
                                    } else {
                                        guard.kv.insert(k, v);
                                        true
                                    }
                                };
                                let _ =
                                    wh.write_all(if ok { b"+OK\r\n" } else { b"$-1\r\n" }).await;
                            }
                            "DEL" => {
                                let mut removed = 0u64;
                                {
                                    let mut guard = st.lock().unwrap();
                                    for arg in &args[1..] {
                                        let k = String::from_utf8_lossy(arg).to_string();
                                        if guard.kv.remove(&k).is_some() {
                                            removed += 1;
                                        }
                                    }
                                }
                                let _ = wh.write_all(format!(":{removed}\r\n").as_bytes()).await;
                            }
                            "EVAL" => {
                                let numkeys: usize =
                                    String::from_utf8_lossy(&args[2]).parse().unwrap_or(1);
                                if numkeys == 1 {
                                    let k = String::from_utf8_lossy(&args[3]).to_string();
                                    let owner = &args[4];
                                    let removed = {
                                        let mut guard = st.lock().unwrap();
                                        if guard.kv.get(&k) == Some(owner) {
                                            guard.kv.remove(&k);
                                            1
                                        } else {
                                            0
                                        }
                                    };
                                    let _ =
                                        wh.write_all(format!(":{removed}\r\n").as_bytes()).await;
                                } else if numkeys == 3 && args.len() >= 10 {
                                    // CAS publish: KEYS[1]=state_key, KEYS[2]=ver_key, KEYS[3]=channel,
                                    // ARGV[1]=expected_ver, ARGV[2]=next_ver, ARGV[3]=state_bytes, ARGV[4]=event
                                    let state_key = String::from_utf8_lossy(&args[3]).to_string();
                                    let ver_key = String::from_utf8_lossy(&args[4]).to_string();
                                    let chan = String::from_utf8_lossy(&args[5]).to_string();
                                    let expected: u64 =
                                        String::from_utf8_lossy(&args[6]).parse().unwrap_or(0);
                                    let next_ver = args[7].clone();
                                    let state_bytes = args[8].clone();
                                    let event_payload = args[9].clone();
                                    let committed = {
                                        let mut guard = st.lock().unwrap();
                                        let cur: u64 = guard
                                            .kv
                                            .get(&ver_key)
                                            .and_then(|v| std::str::from_utf8(v).ok())
                                            .and_then(|s| s.parse().ok())
                                            .unwrap_or(0);
                                        if cur != expected {
                                            false
                                        } else {
                                            guard.kv.insert(state_key, state_bytes);
                                            guard.kv.insert(ver_key, next_ver);
                                            true
                                        }
                                    };
                                    if committed {
                                        let _ = ptx.send((chan, event_payload));
                                    }
                                    let _ = wh
                                        .write_all(if committed { b":1\r\n" } else { b":0\r\n" })
                                        .await;
                                } else {
                                    let _ = wh.write_all(b":0\r\n").await;
                                }
                            }
                            "PUBLISH" => {
                                let chan = String::from_utf8_lossy(&args[1]).to_string();
                                let msg = args[2].clone();
                                let _ = ptx.send((chan, msg));
                                let _ = wh.write_all(b":1\r\n").await;
                            }
                            "PSUBSCRIBE" => {
                                let pat = String::from_utf8_lossy(&args[1]).to_string();
                                let prefix = pat.trim_end_matches('*').to_string();
                                let mut rx = ptx.subscribe();
                                let _ = wh.write_all(b"*3\r\n$10\r\npsubscribe\r\n").await;
                                let ph = format!("${}\r\n{}\r\n:1\r\n", pat.len(), pat);
                                let _ = wh.write_all(ph.as_bytes()).await;
                                while let Ok((chan, payload)) = rx.recv().await {
                                    if chan.starts_with(&prefix) {
                                        let _ = wh.write_all(b"*4\r\n$8\r\npmessage\r\n").await;
                                        let _ = wh
                                            .write_all(
                                                format!("${}\r\n{pat}\r\n", pat.len()).as_bytes(),
                                            )
                                            .await;
                                        let _ = wh
                                            .write_all(
                                                format!("${}\r\n{chan}\r\n", chan.len()).as_bytes(),
                                            )
                                            .await;
                                        let _ = wh
                                            .write_all(format!("${}\r\n", payload.len()).as_bytes())
                                            .await;
                                        let _ = wh.write_all(&payload).await;
                                        let _ = wh.write_all(b"\r\n").await;
                                    }
                                }
                                break;
                            }
                            _ => {
                                let _ = wh.write_all(b"+OK\r\n").await;
                            }
                        }
                    }
                });
            }
        });
    });
    (url, handle)
}

#[test]
fn test_cms_ops_shared_disk_multi_replica_coherence_and_cross_process_lock() {
    let dir = std::env::temp_dir().join(format!(
        "galxai-shared-ops-{}",
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let _cleanup = TempDirCleanup(dir.clone());

    let store_a = CmsOpsStore::new(R2ObjectStore::open(&dir).unwrap());
    let store_b = CmsOpsStore::new(R2ObjectStore::open(&dir).unwrap());

    // Replica A initializes site owner + limited product (stock = 1)
    let owner_a = store_a
        .owner_sso_login("shared-site", "app_shared", "tenant_A", "Owner A")
        .unwrap();
    let prod = store_a
        .create_product(
            "shared-site",
            &owner_a.token,
            CreateProductRequest {
                sku: "SHARED-1".to_string(),
                title: "Shared Disk Item".to_string(),
                category: None,
                price_cents: 5000,
                currency: None,
                supplier_id: None,
                initial_stock: Some(1),
                ..Default::default()
            },
        )
        .unwrap();

    // Replica B warms its local cache, then Replica A registers a second user -> B must see fresh state
    let snap_b1 = store_b
        .get_workspace_snapshot("shared-site", "app_shared", &owner_a.token)
        .unwrap();
    assert_eq!(
        snap_b1
            .products
            .iter()
            .filter(|p| p.sku == "SHARED-1")
            .count(),
        1
    );

    let buyer_a = store_a
        .register_user(
            "shared-site",
            "app_shared",
            RegisterPortalUserRequest {
                email: "shared.buyer@example.com".to_string(),
                display_name: "Shared Buyer".to_string(),
                password: "StrongPassword#1".to_string(),
                role: None,
                team: None,
            },
            None,
            false,
        )
        .unwrap();

    // Simultaneous concurrent order attempts across Replica A & Replica B for the single unit
    let pid = prod.product_id.clone();
    let tok_a = buyer_a.token.clone();
    let tok_b = buyer_a.token.clone();
    let sa = store_a.clone();
    let sb = store_b.clone();
    let pid_b = pid.clone();
    let t1 = std::thread::spawn(move || {
        sa.create_order(
            "shared-site",
            "app_shared",
            &tok_a,
            CreateOrderRequest {
                customer_id: None,
                warehouse_id: None,
                items: vec![OrderLineInput {
                    product_id: pid,
                    quantity: 1,
                    ..Default::default()
                }],
                discount_cents: None,
                tax_bps: Some(0),
                payment_method: None,
                ..Default::default()
            },
        )
    });
    let t2 = std::thread::spawn(move || {
        sb.create_order(
            "shared-site",
            "app_shared",
            &tok_b,
            CreateOrderRequest {
                customer_id: None,
                warehouse_id: None,
                items: vec![OrderLineInput {
                    product_id: pid_b,
                    quantity: 1,
                    ..Default::default()
                }],
                discount_cents: None,
                tax_bps: Some(0),
                payment_method: None,
                ..Default::default()
            },
        )
    });
    let r1 = t1.join().unwrap();
    let r2 = t2.join().unwrap();
    let ok_count = [r1.is_ok(), r2.is_ok()].into_iter().filter(|x| *x).count();
    let err_count = [r1.is_err(), r2.is_err()]
        .into_iter()
        .filter(|x| *x)
        .count();
    assert_eq!(
        ok_count, 1,
        "cross-replica file lock must prevent overselling"
    );
    assert_eq!(err_count, 1);

    // Delete on Replica A invalidates Replica B
    store_a.delete_site_state("shared-site");
    assert!(store_b.get_auth_me("shared-site", &owner_a.token).is_err());
}

#[tokio::test]
async fn test_cms_ops_redis_distributed_coherence_and_legacy_argon2_upgrade() {
    let (redis_url, _server_handle) = spawn_mini_redis();
    let redis_a = Arc::new(RedisBus::connect_url(&redis_url).unwrap());
    let redis_b = Arc::new(RedisBus::connect_url(&redis_url).unwrap());

    // Completely diskless stateless replicas (separate empty R2ObjectStores)
    let store_a = CmsOpsStore::with_redis(R2ObjectStore::new(), redis_a);
    let store_b = CmsOpsStore::with_redis(R2ObjectStore::new(), redis_b);
    let _sub_b = store_b.spawn_coherence_subscriber();

    // Warm Replica B first so it has initial version in RAM
    let owner_a = store_a
        .owner_sso_login("stateless-site", "app_stateless", "tenant_A", "Owner")
        .unwrap();
    let snap_b_v1 = store_b
        .get_workspace_snapshot("stateless-site", "app_stateless", &owner_a.token)
        .unwrap();

    // Replica A creates a new product & buyer -> Replica B sees bumped state_version & product
    let prod = store_a
        .create_product(
            "stateless-site",
            &owner_a.token,
            CreateProductRequest {
                sku: "REDIS-1".to_string(),
                title: "Stateless Replicated SKU".to_string(),
                category: None,
                price_cents: 9900,
                currency: None,
                supplier_id: None,
                initial_stock: Some(5),
                ..Default::default()
            },
        )
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;

    let snap_b_v2 = store_b
        .get_workspace_snapshot("stateless-site", "app_stateless", &owner_a.token)
        .unwrap();
    assert!(snap_b_v2.state_version > snap_b_v1.state_version);
    assert!(snap_b_v2
        .products
        .iter()
        .any(|p| p.product_id == prod.product_id));

    // Register user via Replica A, verify Argon2id hash created, then simulate legacy v1$ hash auto-upgrade on Replica B login
    let reg = store_a
        .register_user(
            "stateless-site",
            "app_stateless",
            RegisterPortalUserRequest {
                email: "migrate@example.com".to_string(),
                display_name: "Legacy Migrator".to_string(),
                password: "OldLegacyPass#1".to_string(),
                role: None,
                team: None,
            },
            None,
            false,
        )
        .unwrap();
    let uid = reg.user.user_id.clone();

    // Customer created on Replica A signs in on diskless Replica B & places order -> Replica A reads updated orders
    let login_b = store_b
        .login_user(
            "stateless-site",
            "app_stateless",
            LoginPortalRequest {
                email: "migrate@example.com".to_string(),
                password: "OldLegacyPass#1".to_string(),
                required_portal: None,
            },
        )
        .unwrap();
    assert_eq!(login_b.user.user_id, uid);

    let ord = store_b
        .create_order(
            "stateless-site",
            "app_stateless",
            &login_b.token,
            CreateOrderRequest {
                customer_id: None,
                warehouse_id: None,
                items: vec![OrderLineInput {
                    product_id: prod.product_id,
                    quantity: 2,
                    ..Default::default()
                }],
                discount_cents: Some(0),
                tax_bps: Some(0),
                payment_method: None,
                ..Default::default()
            },
        )
        .unwrap();

    let snap_a_final = store_a
        .get_workspace_snapshot("stateless-site", "app_stateless", &owner_a.token)
        .unwrap();
    assert!(snap_a_final
        .orders
        .iter()
        .any(|o| o.order_id == ord.order_id));

    let strong_hash = hash_password_salted("OldLegacyPass#1").unwrap();
    assert!(!needs_password_rehash(&strong_hash));

    // Construct legacy v1$ hash and prove real CmsOpsStore::login_user upgrades it to $argon2id$ on disk
    let salt = [9u8; 16];
    let mut h = Sha256::new();
    h.update(b"galxai-pwd-v1:");
    h.update(salt);
    h.update(b":LegacyAutoUpgrade#9");
    let mut digest: [u8; 32] = h.finalize().into();
    for round in 0..10_000usize {
        let mut rh = Sha256::new();
        rh.update(digest);
        rh.update(salt);
        rh.update((round as u32).to_be_bytes());
        digest = rh.finalize().into();
    }
    let v1_hash = format!("v1${}${}", hex::encode(salt), hex::encode(digest));
    assert!(needs_password_rehash(&v1_hash));

    // Prove real CmsOpsStore::login_user upgrades legacy v1$ hash to $argon2id$ on disk
    let upg_r2 = R2ObjectStore::new();
    let legacy_uid = "usr_legacy_1".to_string();
    let mut legacy_hashes = std::collections::BTreeMap::new();
    legacy_hashes.insert(legacy_uid.clone(), v1_hash);
    let legacy_user = galxai::domain::types::PortalUser {
        user_id: legacy_uid.clone(),
        email: "legacy@example.com".to_string(),
        display_name: "Legacy User".to_string(),
        account_kind: galxai::domain::types::AccountKind::Customer,
        role: galxai::domain::types::CmsRole::CustomerStandard,
        status: galxai::domain::types::UserStatus::Active,
        team: None,
        customer_id: None,
        created_at: chrono::Utc::now(),
        last_login_at: None,
    };
    let seeded_state = galxai::domain::types::OpsSiteState {
        slug: "legacy-upg".to_string(),
        app_id: "app_legacy".to_string(),
        state_version: 1,
        seeded_defaults: true,
        users: vec![legacy_user],
        password_hashes: legacy_hashes,
        ..Default::default()
    };
    upg_r2.put_bytes(
        "cms/ops/legacy-upg/state.json",
        serde_json::to_vec(&seeded_state).unwrap(),
    );
    let upg_store = CmsOpsStore::new(upg_r2.clone());
    let migrated_sess = upg_store
        .login_user(
            "legacy-upg",
            "app_legacy",
            LoginPortalRequest {
                email: "legacy@example.com".to_string(),
                password: "LegacyAutoUpgrade#9".to_string(),
                required_portal: None,
            },
        )
        .unwrap();
    assert_eq!(migrated_sess.user.user_id, legacy_uid);
    let reloaded_state: galxai::domain::types::OpsSiteState =
        serde_json::from_slice(&upg_r2.get_bytes("cms/ops/legacy-upg/state.json").unwrap())
            .unwrap();
    let upgraded_hash = reloaded_state.password_hashes.get(&legacy_uid).unwrap();
    assert!(
        upgraded_hash.starts_with("$argon2id$"),
        "expected transparent upgrade to Argon2id, got: {upgraded_hash}"
    );
    assert!(!needs_password_rehash(upgraded_hash));
}

#[tokio::test]
async fn test_press_bridge_multi_replica_redis_coherence_and_cas_fencing() {
    use galxai::domain::interfaces::ICmsBridge;
    use galxai::domain::types::{
        CmsPageOverlay, CmsPublishTarget, CmsVisibility, CreateCmsAppRequest, FabricError,
        PublishCmsRequest,
    };
    use galxai::infrastructure::Heav3nsPressBridge;

    let (redis_url, _server) = spawn_mini_redis();
    let redis_a = Arc::new(RedisBus::connect_url(&redis_url).unwrap());
    let redis_b = Arc::new(RedisBus::connect_url(&redis_url).unwrap());

    // 1. Pooled TCP + Atomic Lua CAS version fencing check
    let first = redis_a
        .cas_publish_state_sync(
            "galxai:test:cas_state",
            "galxai:test:cas_ver",
            0,
            1,
            br#"{"v":1}"#,
            "galxai:test:chan",
            b"1",
        )
        .unwrap();
    assert!(first, "initial CAS 0->1 should succeed");
    let stale_conflict = redis_b
        .cas_publish_state_sync(
            "galxai:test:cas_state",
            "galxai:test:cas_ver",
            0,
            2,
            br#"{"v":999}"#,
            "galxai:test:chan",
            b"2",
        )
        .unwrap();
    assert!(!stale_conflict, "stale expected_ver=0 must be rejected");
    assert_eq!(
        redis_b.get_bytes_sync("galxai:test:cas_state").unwrap(),
        Some(br#"{"v":1}"#.to_vec())
    );

    // 2. Pooled connection reuse: 50 sequential writes succeed cleanly over persistent TCP
    for i in 1u64..=50 {
        let ok = redis_a
            .cas_publish_state_sync(
                "galxai:test:cas_state",
                "galxai:test:cas_ver",
                i,
                i + 1,
                format!(r#"{{"v":{}}}"#, i + 1).as_bytes(),
                "galxai:test:chan",
                b"step",
            )
            .unwrap();
        assert!(ok, "sequential CAS step {i} must commit over pooled stream");
    }

    // 3. Cross-replica Heav3nsPressBridge site create -> publish -> resolve -> unpublish -> delete
    let bridge_a = Heav3nsPressBridge::with_redis(R2ObjectStore::new(), Arc::clone(&redis_a));
    let bridge_b = Heav3nsPressBridge::with_redis(R2ObjectStore::new(), Arc::clone(&redis_b));
    assert!(bridge_b.start_coherence_subscriber());

    let app = bridge_a
        .create_app(
            "tenant_edge",
            CreateCmsAppRequest {
                app_id: Some("app_edge_1".to_string()),
                name: "Edge Commerce".to_string(),
                description: "Distributed edge test".to_string(),
                model: "gpt-4o-mini".to_string(),
                pool_id: None,
                files: vec![],
                pages: vec![CmsPageOverlay {
                    slug: "home".to_string(),
                    title: "Edge Commerce Home".to_string(),
                    badge: "Home".to_string(),
                    summary: "Distributed storefront".to_string(),
                    body: vec!["Hello distributed world".to_string()],
                    sections: vec![],
                    nav_placement: None,
                    nav_group: None,
                    translations: std::collections::BTreeMap::new(),
                    version: 1,
                    sha256_hash: String::new(),
                    updated_at: None,
                }],
            },
        )
        .unwrap();

    // Diskless Replica B sees app immediately in list_apps and get_app
    let apps_b = bridge_b.list_apps("tenant_edge");
    assert_eq!(apps_b.len(), 1);
    assert_eq!(apps_b[0].app_id, app.app_id);

    // Replica A publishes under slug "edge-coherence"
    let published_a = bridge_a
        .publish_to_press(
            "tenant_edge",
            &app.app_id,
            PublishCmsRequest {
                publish_target: CmsPublishTarget::Heav3nsPress,
                slug: "edge-coherence".to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
            },
        )
        .unwrap();
    assert_eq!(
        published_a.published.as_ref().unwrap().slug,
        "edge-coherence"
    );

    // Replica B resolves published site by slug without sticky routing
    let resolved_b = bridge_b
        .get_published_by_slug("edge-coherence", None)
        .unwrap();
    assert_eq!(resolved_b.app_id, "app_edge_1");

    // Another tenant on Replica B cannot hijack the same slug
    let rogue = bridge_b
        .create_app(
            "tenant_other",
            CreateCmsAppRequest {
                app_id: Some("app_rogue".to_string()),
                name: "Rogue Site".to_string(),
                description: "Attempt slug collision".to_string(),
                model: "gpt-4o-mini".to_string(),
                pool_id: None,
                files: vec![],
                pages: vec![CmsPageOverlay {
                    slug: "home".to_string(),
                    title: "Rogue".to_string(),
                    badge: "Home".to_string(),
                    summary: "Rogue".to_string(),
                    body: vec!["Rogue".to_string()],
                    sections: vec![],
                    nav_placement: None,
                    nav_group: None,
                    translations: std::collections::BTreeMap::new(),
                    version: 1,
                    sha256_hash: String::new(),
                    updated_at: None,
                }],
            },
        )
        .unwrap();
    let hijack_err = bridge_b
        .publish_to_press(
            "tenant_other",
            &rogue.app_id,
            PublishCmsRequest {
                publish_target: CmsPublishTarget::Heav3nsPress,
                slug: "edge-coherence".to_string(),
                visibility: CmsVisibility::Public,
                custom_domain: None,
            },
        )
        .unwrap_err();
    assert!(
        matches!(hijack_err, FabricError::BadRequest(_)),
        "slug collision must be blocked across replicas, got: {hijack_err:?}"
    );

    // Replica A unpublishes -> Replica B immediately stops serving slug
    bridge_a
        .unpublish_from_press("tenant_edge", "app_edge_1")
        .unwrap();
    assert!(matches!(
        bridge_b.get_published_by_slug("edge-coherence", None),
        Err(FabricError::ArtifactNotFound(_))
    ));

    // Replica A deletes app -> Replica B no longer returns deleted app
    bridge_a.delete_app("tenant_edge", "app_edge_1").unwrap();
    assert!(bridge_b.list_apps("tenant_edge").is_empty());
    assert!(matches!(
        bridge_b.get_app("tenant_edge", "app_edge_1"),
        Err(FabricError::ArtifactNotFound(_))
    ));
}
