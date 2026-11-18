// [LAYER: UI]
//! Zenith Commission regression, concurrency stress, security hardening, and performance benchmarks.

use chrono::Utc;
use serde_json::json;
use std::collections::BTreeSet;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::BufReader;

use galxai::build_production_fabric;
use galxai::core::joyride::{
    JoyRideBudgetConfig, JoyRideCacheKind, JoyRideCacheScope, JoyRideDurability, JoyRideEngine,
    JoyRideSafetyClassification, JoyRideSetMetadata,
};
use galxai::domain::types::{
    sanitize_rich_text_html, validate_product_media_url, AccountTierQuota, ChatMessage,
    InferenceTierKind, ModelEvidence, ProviderKind, ResultManifest, RunStatus,
    RunSubmissionRequest, SelectionPolicy, UsageRecord, WorkloadPool,
};
use galxai::infrastructure::distributed::read_resp_value;
use galxai::ledger::D1Ledger;
use galxai::providers::validate_provider_endpoint;
use galxai::storage::R2ObjectStore;

use crate::zenith_harness;
use zenith_harness::TempDirGuard;

#[test]
fn test_ledger_wal_compaction_preserves_quotas_tiers_and_blocks_token_hijack() {
    let dir = TempDirGuard::new("zenith_ledger_wal");
    {
        let ledger = D1Ledger::open(&dir.0).unwrap();
        ledger.register_tenant_token("tenant_A", "shared_secret_tok");
        // Attempt cross-tenant token theft must NOT reassign token to tenant_B
        ledger.register_tenant_token("tenant_B", "shared_secret_tok");
        assert_eq!(
            ledger.authenticate_token("shared_secret_tok").as_deref(),
            Ok("tenant_A")
        );

        ledger.set_tenant_tier(AccountTierQuota {
            tenant_id: "tenant_A".to_string(),
            account_id: Some("acct_1".to_string()),
            tier: InferenceTierKind::Pro,
            custom_max_shards: Some(9),
            custom_daily_run_limit: Some(500),
            custom_daily_token_limit: Some(250_000),
        });

        let registry = galxai::federation::ShardRegistry::new(
            ledger.clone(),
            galxai::crypto::CredentialVault::new("zenith-vault-key"),
        );
        let shard = registry
            .register_shard(
                "tenant_A",
                "shard_wal_1",
                ProviderKind::OpenAI,
                "sk-zenith-1234",
                10,
                vec![ModelEvidence {
                    model_id: "gpt-4o".to_string(),
                    capabilities: BTreeSet::new(),
                    verified_at: Utc::now(),
                    expires_at: None,
                }],
                HashMap::new(),
            )
            .unwrap();
        ledger
            .set_shard_quota("tenant_A", &shard.shard_id, Some(42), Some(80_000))
            .unwrap();
        ledger.check_tenant_inference_quota("tenant_A").unwrap();
        ledger
            .check_shard_inference_quota("tenant_A", &shard.shard_id)
            .unwrap();

        // Trigger > WAL_COMPACTION_THRESHOLD (250) writes so snapshot compaction runs on disk
        for i in 0..275 {
            let _ = ledger.create_or_get_idempotent_run(
                "tenant_A",
                Some(format!("idem_{i}")),
                "gpt-4o".to_string(),
                Some(ProviderKind::OpenAI),
                Vec::new(),
            );
        }
    }

    // Reopen cleanly from compacted disk snapshot
    let reopened = D1Ledger::open(&dir.0).unwrap();
    let tier = reopened.get_tenant_tier("tenant_A");
    assert_eq!(tier.tier, InferenceTierKind::Pro);
    assert_eq!(tier.custom_daily_run_limit, Some(500));
    assert_eq!(reopened.list_shards_for_tenant("tenant_A").len(), 1);
    let shard_id = reopened.list_shards_for_tenant("tenant_A")[0]
        .shard_id
        .clone();
    let usage = reopened.check_shard_inference_quota("tenant_A", &shard_id);
    assert!(usage.is_ok(), "reopened shard quota must remain intact");
}

#[test]
fn test_cross_pool_concurrent_shard_lease_enforcement() {
    let ledger = D1Ledger::new();
    let vault = galxai::crypto::CredentialVault::new("zenith-lease-secret");
    let registry = galxai::federation::ShardRegistry::new(ledger.clone(), vault);
    let router = galxai::federation::FederationRouter::new(ledger.clone());

    let shard = registry
        .register_shard(
            "tenant_C",
            "shard_shared_c",
            ProviderKind::OpenAI,
            "sk-lease-test-9999",
            2,
            vec![ModelEvidence {
                model_id: "gpt-4o".to_string(),
                capabilities: BTreeSet::new(),
                verified_at: Utc::now(),
                expires_at: None,
            }],
            HashMap::new(),
        )
        .unwrap();

    for pool_id in ["pool_alpha", "pool_beta"] {
        router
            .register_pool(WorkloadPool {
                pool_id: pool_id.to_string(),
                tenant_id: "tenant_C".to_string(),
                name: pool_id.to_string(),
                required_capabilities: BTreeSet::new(),
                supported_models: ["gpt-4o".to_string()].into_iter().collect(),
                shard_ids: vec![shard.shard_id.clone()],
                policy: SelectionPolicy::LeastLoaded,
                max_pool_concurrency: 10,
            })
            .unwrap();
    }

    let in_flight = Arc::new(AtomicUsize::new(0));
    let peak_in_flight = Arc::new(AtomicUsize::new(0));
    let acquired_total = Arc::new(AtomicUsize::new(0));

    std::thread::scope(|scope| {
        for worker_idx in 0..12 {
            let router = &router;
            let in_flight = Arc::clone(&in_flight);
            let peak_in_flight = Arc::clone(&peak_in_flight);
            let acquired_total = Arc::clone(&acquired_total);
            scope.spawn(move || {
                for step in 0..25 {
                    let pool_id = if (worker_idx + step) % 2 == 0 {
                        "pool_alpha"
                    } else {
                        "pool_beta"
                    };
                    let run_id = format!("run_w{worker_idx}_s{step}");
                    if let Ok((pool, lease, _shard)) = router.route_and_reserve(
                        "tenant_C",
                        &run_id,
                        Some(pool_id),
                        "gpt-4o",
                        Some(ProviderKind::OpenAI),
                        &[],
                    ) {
                        let cur = in_flight.fetch_add(1, Ordering::SeqCst) + 1;
                        peak_in_flight.fetch_max(cur, Ordering::SeqCst);
                        acquired_total.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(2));
                        in_flight.fetch_sub(1, Ordering::SeqCst);
                        let coord = router.get_or_create_coordinator("tenant_C", &pool.pool_id);
                        coord.release_lease("tenant_C", &lease.lease_id).unwrap();
                    } else {
                        // Back off briefly under full shard saturation so contenders don't exhaust all 25 attempts before 2ms holders release.
                        std::thread::sleep(Duration::from_millis(1));
                    }
                }
            });
        }
    });

    assert!(acquired_total.load(Ordering::SeqCst) > 10);
    assert!(
        peak_in_flight.load(Ordering::SeqCst) <= 2,
        "peak concurrent leases across shared pools exceeded shard max_concurrency=2: {}",
        peak_in_flight.load(Ordering::SeqCst)
    );
    // Both lease slots must now be free
    let coord = router.get_or_create_coordinator("tenant_C", "pool_alpha");
    let (l1, _) = coord
        .acquire_lease(
            "tenant_C",
            "final_1",
            "gpt-4o",
            Some(ProviderKind::OpenAI),
            &[],
        )
        .unwrap();
    let (l2, _) = coord
        .acquire_lease(
            "tenant_C",
            "final_2",
            "gpt-4o",
            Some(ProviderKind::OpenAI),
            &[],
        )
        .unwrap();
    coord.release_lease("tenant_C", &l1.lease_id).unwrap();
    coord.release_lease("tenant_C", &l2.lease_id).unwrap();
}

#[test]
fn test_startup_recovery_releases_orphaned_shard_leases_and_failed_submit_frees_idempotency() {
    let dir = TempDirGuard::new("zenith_recovery");
    let shard_id: String;
    {
        let fabric = build_production_fabric("zenith-rec", Some(&dir.0), true).unwrap();
        fabric.ledger.register_tenant_token("tenant_R", "tok_R");
        let shard = fabric
            .shard_registry
            .register_shard(
                "tenant_R",
                "shard_rec_1",
                ProviderKind::OpenAI,
                "sk-rec-1234",
                1,
                vec![ModelEvidence {
                    model_id: "gpt-4o".to_string(),
                    capabilities: BTreeSet::new(),
                    verified_at: Utc::now(),
                    expires_at: None,
                }],
                HashMap::new(),
            )
            .unwrap();
        shard_id = shard.shard_id.clone();

        // Register pool with empty shard list first -> idempotent submit fails with NoAvailableCapacity
        fabric
            .router
            .register_pool(WorkloadPool {
                pool_id: "pool_R".to_string(),
                tenant_id: "tenant_R".to_string(),
                name: "pool_R".to_string(),
                required_capabilities: BTreeSet::new(),
                supported_models: ["gpt-4o".to_string()].into_iter().collect(),
                shard_ids: vec![],
                policy: SelectionPolicy::LeastLoaded,
                max_pool_concurrency: 4,
            })
            .unwrap();
        let err = fabric.submit_run(
            "tenant_R",
            Some("retry-key-1".to_string()),
            RunSubmissionRequest {
                model: "gpt-4o".to_string(),
                provider: Some(ProviderKind::OpenAI),
                pool_id: Some("pool_R".to_string()),
                required_capabilities: Vec::new(),
                input: vec![ChatMessage {
                    role: "user".to_string(),
                    content: "hello".to_string(),
                }],
                stream: false,
                application_id: None,
                tenant_application_id: None,
            },
        );
        assert!(err.is_err());

        // Add capacity and retry SAME idempotency_key -> must succeed because transient failure invalidated key
        fabric
            .router
            .register_pool(WorkloadPool {
                pool_id: "pool_R".to_string(),
                tenant_id: "tenant_R".to_string(),
                name: "pool_R".to_string(),
                required_capabilities: BTreeSet::new(),
                supported_models: ["gpt-4o".to_string()].into_iter().collect(),
                shard_ids: vec![shard_id.clone()],
                policy: SelectionPolicy::LeastLoaded,
                max_pool_concurrency: 4,
            })
            .unwrap();
        let sub = fabric
            .submit_run(
                "tenant_R",
                Some("retry-key-1".to_string()),
                RunSubmissionRequest {
                    model: "gpt-4o".to_string(),
                    provider: Some(ProviderKind::OpenAI),
                    pool_id: Some("pool_R".to_string()),
                    required_capabilities: Vec::new(),
                    input: vec![ChatMessage {
                        role: "user".to_string(),
                        content: "hello".to_string(),
                    }],
                    stream: false,
                    application_id: None,
                    tenant_application_id: None,
                },
            )
            .unwrap();
        // Claim execution (moves run to Streaming while holding max_concurrency=1 lease) then crash without finishing
        let _ = fabric
            .ledger
            .claim_execution("tenant_R", &sub.run_id)
            .unwrap();
    }

    // Reopen fabric: startup recovery runs automatically and must release the orphaned lease!
    let recovered = build_production_fabric("zenith-rec", Some(&dir.0), true).unwrap();
    let shard = recovered
        .ledger
        .get_shard_for_tenant("tenant_R", &shard_id)
        .unwrap();
    assert!(
        shard.active_leases.is_empty(),
        "orphaned shard leases must be cleared on startup recovery: {:?}",
        shard.active_leases
    );
    let sub2 = recovered.submit_run(
        "tenant_R",
        Some("after-recovery-1".to_string()),
        RunSubmissionRequest {
            model: "gpt-4o".to_string(),
            provider: Some(ProviderKind::OpenAI),
            pool_id: Some("pool_R".to_string()),
            required_capabilities: Vec::new(),
            input: vec![ChatMessage {
                role: "user".to_string(),
                content: "second run".to_string(),
            }],
            stream: false,
            application_id: None,
            tenant_application_id: None,
        },
    );
    assert!(
        sub2.is_ok(),
        "shard capacity should be available after recovery"
    );
}

#[test]
fn test_ssrf_ipv6_cgnat_mapped_and_xss_hardening() {
    for bad in [
        "http://[::ffff:127.0.0.1]/v1",
        "https://[fc00::1]/v1",
        "https://[fe80::1]/v1",
        "https://100.64.0.1/v1",
        "https://2130706433/v1",
        "https://0x7f000001/v1",
        "https://api.internal.local/v1",
    ] {
        assert!(
            validate_provider_endpoint(bad, false).is_err(),
            "provider SSRF filter must block {bad}"
        );
    }

    for bad_media in [
        "https://[::ffff:127.0.0.1]/img.png",
        "https://[fc00::1]/img.png",
        "https://100.64.0.10/img.png",
        "https://2130706433/img.png",
        "https://user:pass@cdn.example.com/img.png",
        "https://internal.local/img.png",
    ] {
        assert!(
            validate_product_media_url(bad_media).is_err(),
            "product media SSRF filter must block {bad_media}"
        );
    }

    for xss in [
        r#"<svg onload="alert(1)">"#,
        r#"<details open ontoggle="alert(1)">"#,
        r#"<math><mi>x</mi></math>"#,
        r#"<form action="https://evil.com"><button>go</button></form>"#,
        r#"<img src="x" onerror="alert(1)">"#,
        r#"<style>body{background:url(javascript:alert(1))}</style>"#,
        r#"<iframe srcdoc="<script>alert(1)</script>">"#,
    ] {
        assert!(
            sanitize_rich_text_html(xss).is_err(),
            "rich-text sanitizer must block XSS payload: {xss}"
        );
    }
    assert!(sanitize_rich_text_html("<p>Safe <b>description</b></p>").is_ok());
}

#[tokio::test]
async fn test_resp_bounded_frame_rejects_oversize_allocation() {
    let mut big_bulk = BufReader::new(&b"$16777217\r\n"[..]);
    let res_bulk = read_resp_value(&mut big_bulk).await;
    assert!(res_bulk.is_err());

    let mut big_arr = BufReader::new(&b"*65537\r\n"[..]);
    let res_arr = read_resp_value(&mut big_arr).await;
    assert!(res_arr.is_err());
}

#[test]
fn test_zenith_performance_benchmarks() {
    // Benchmark 1: O(N) single-pass CAS garbage collection across 1,500 manifests + 500 orphans
    let store = R2ObjectStore::new();
    let tenant = "bench_tenant";
    let mut kept_hashes = Vec::new();
    for i in 0..1500 {
        let (_, in_hash) = store.put_cas_blob(tenant, format!("input-payload-{i}").into_bytes());
        let (_, res_hash) = store.put_cas_blob(tenant, format!("result-payload-{i}").into_bytes());
        if i == 0 {
            kept_hashes.push(in_hash.clone());
        }
        let manifest = ResultManifest {
            run_id: format!("run_{i}"),
            tenant_id: tenant.to_string(),
            provider: ProviderKind::OpenAI,
            model: "gpt-4o".to_string(),
            input_key: format!("tenants/{tenant}/runs/run_{i}/input.json"),
            input_checksum_sha256: in_hash,
            event_segment_keys: Vec::new(),
            result_key: format!("tenants/{tenant}/runs/run_{i}/result.json"),
            result_checksum_sha256: res_hash,
            usage: UsageRecord::default(),
            terminal_status: RunStatus::Succeeded,
            created_at: Utc::now(),
            application_id: None,
            tenant_application_id: None,
        };
        store.put_bytes(
            &R2ObjectStore::manifest_key(tenant, &format!("run_{i}")),
            serde_json::to_vec(&manifest).unwrap(),
        );
    }
    for j in 0..500 {
        let _ = store.put_cas_blob(tenant, format!("orphan-blob-{j}").into_bytes());
    }
    let t0 = Instant::now();
    let purged = store.garbage_collect_cas_blobs(tenant).unwrap();
    let gc_elapsed = t0.elapsed();
    assert_eq!(purged.len(), 500);
    assert!(store.cas_blob_exists(tenant, &kept_hashes[0]));

    // Benchmark 2: JoyRide single-pass ranked pressure eviction across 2,000 entries
    let budget = JoyRideBudgetConfig {
        max_total_bytes: 32 * 1024,
        max_per_task_bytes: 32 * 1024,
        ..JoyRideBudgetConfig::default()
    };
    let engine = JoyRideEngine::new(budget);
    let t1 = Instant::now();
    for i in 0..2000 {
        let meta = JoyRideSetMetadata {
            cache_kind: JoyRideCacheKind::HotExecution,
            scope: JoyRideCacheScope::task("bench_t"),
            owner_task_id: "bench_t".to_string(),
            ttl_ms: 60_000,
            estimated_bytes: Some(256),
            fingerprint: format!("fp_{i}"),
            workspace_fingerprint: String::new(),
            approval_boundary_id: String::new(),
            durability: JoyRideDurability::MemoryOnly,
            invalidation_reasons: Vec::new(),
            cleanup_handler: None,
            admission_reason: "bench".to_string(),
            safety_classification: JoyRideSafetyClassification::Workspace,
            generation: 1,
            dependency_fingerprint: None,
            lockfile_fingerprint: None,
            git_head: None,
            environment_fingerprint: None,
            runtime_version: None,
            tool_version: None,
            relevant_file_hashes: None,
        };
        let _ = engine.set(&format!("k_{i}"), json!({"v": i}), meta);
    }
    let trim = engine.trim_pressure(true);
    let jr_elapsed = t1.elapsed();
    assert!(trim.trimmed_entries > 0);
    println!(
        "ZENITH_BENCH: cas_gc_1500m_500o={:.2}ms joyride_2000_set_and_trim={:.2}ms",
        gc_elapsed.as_secs_f64() * 1000.0,
        jr_elapsed.as_secs_f64() * 1000.0
    );
}
