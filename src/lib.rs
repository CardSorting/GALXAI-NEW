// [LAYER: CORE]
pub mod api;
pub mod core;
pub mod crypto;
pub mod domain;
pub mod execution;
pub mod federation;
pub mod infrastructure;
pub mod ledger;
pub mod plumbing;
pub mod providers;
pub mod storage;
pub mod ui;

pub use self::api::*;
pub use core::simulation::*;
pub use domain::causal_trace::*;
pub use domain::commission12::*;
pub use domain::composition::*;
pub use domain::mechanism_attribution::*;
pub use domain::predictive::*;
pub use domain::production_infrastructure::*;
pub use domain::simulation::*;

use std::sync::Arc;

use core::joyride::{JoyRideEngine, SingleFlightCoordinator};
use crypto::CredentialVault;
use domain::InfrastructureEfficiencyMetrics;
use execution::{DispatchQueue, HeavensFabric, StreamHubDO};
use federation::{FederationRouter, ShardRegistry};
use ledger::D1Ledger;
use plumbing::sync::SharedState;
use providers::ProviderAdapterRegistry;
use storage::R2ObjectStore;

pub fn build_default_fabric(master_secret: &str) -> HeavensFabric {
    let ledger = D1Ledger::new();
    let vault = CredentialVault::new(master_secret);
    let shard_registry = ShardRegistry::new(ledger.clone(), vault);
    let router = FederationRouter::new(ledger.clone());
    let r2 = R2ObjectStore::new();
    let stream_hub = StreamHubDO::new();
    let queue = DispatchQueue::new();
    let providers = ProviderAdapterRegistry::new();
    let joyride = Arc::new(JoyRideEngine::default());
    let efficiency_metrics = SharedState::new(InfrastructureEfficiencyMetrics::default());
    let single_flight = Arc::new(SingleFlightCoordinator::new());
    let cms_bridge = Arc::new(infrastructure::Heav3nsPressBridge::new(r2.clone()));

    HeavensFabric::new(
        ledger,
        shard_registry,
        router,
        r2,
        stream_hub,
        queue,
        providers,
        joyride,
        efficiency_metrics,
        single_flight,
        cms_bridge,
    )
}

/// Builds a production `HeavensFabric` backed by `HEAV3NS-MICRO` `HttpProvider`
/// and optional durable on-disk `D1Ledger` + `R2ObjectStore` persistence.
pub fn build_production_fabric(
    master_secret: &str,
    data_dir: Option<&std::path::Path>,
    allow_loopback_http: bool,
) -> Result<HeavensFabric, domain::FabricError> {
    build_production_fabric_with_redis(master_secret, data_dir, allow_loopback_http, None)
}

/// Builds a production `HeavensFabric` backed by `HEAV3NS-MICRO`, optional on-disk
/// `D1Ledger` + `R2ObjectStore`, and optional Redis RESP2 multi-replica queue/pub-sub.
pub fn build_production_fabric_with_redis(
    master_secret: &str,
    data_dir: Option<&std::path::Path>,
    allow_loopback_http: bool,
    redis_url: Option<&str>,
) -> Result<HeavensFabric, domain::FabricError> {
    let (ledger, r2) = if let Some(dir) = data_dir {
        (
            D1Ledger::open(dir.join("d1"))?,
            R2ObjectStore::open(dir.join("r2"))?,
        )
    } else {
        (D1Ledger::new(), R2ObjectStore::new())
    };
    let vault = CredentialVault::new(master_secret);
    let shard_registry = ShardRegistry::new(ledger.clone(), vault);
    let router = FederationRouter::new(ledger.clone());
    let (stream_hub, queue) = if let Some(url) = redis_url {
        let redis = Arc::new(infrastructure::RedisBus::connect_url(url)?);
        (
            StreamHubDO::with_redis(Arc::clone(&redis)),
            DispatchQueue::with_redis(redis),
        )
    } else {
        (StreamHubDO::new(), DispatchQueue::new())
    };
    let providers = ProviderAdapterRegistry::with_heav3ns_runtime(allow_loopback_http);
    let joyride = Arc::new(JoyRideEngine::default());
    let efficiency_metrics = SharedState::new(InfrastructureEfficiencyMetrics::default());
    let single_flight = Arc::new(SingleFlightCoordinator::new());
    let cms_bridge = Arc::new(infrastructure::Heav3nsPressBridge::new(r2.clone()));

    let fabric = HeavensFabric::new(
        ledger,
        shard_registry,
        router,
        r2,
        stream_hub,
        queue,
        providers,
        joyride,
        efficiency_metrics,
        single_flight,
        cms_bridge,
    );
    let _ = fabric.recover_on_startup();
    Ok(fabric)
}

#[derive(Debug, Clone)]
pub struct CloudflareBackendConfig {
    pub account_id: String,
    pub api_token: String,
    pub d1_database_id: Option<String>,
    pub d1_base_url: Option<String>,
    pub queue_id: Option<String>,
    pub queue_base_url: Option<String>,
    pub r2_bucket: Option<String>,
    pub r2_endpoint: Option<String>,
    pub r2_access_key_id: Option<String>,
    pub r2_secret_access_key: Option<String>,
    pub stream_hub_url: Option<String>,
}

/// Builds a production `HeavensFabric` wired directly to Cloudflare D1, Cloudflare Queues,
/// Cloudflare R2, and optional `StreamHubDO` publish URL + `GALXAI_CF_AI_GATEWAY`.
pub fn build_production_fabric_with_cloudflare(
    master_secret: &str,
    data_dir: Option<&std::path::Path>,
    allow_loopback_http: bool,
    cf: &CloudflareBackendConfig,
) -> Result<HeavensFabric, domain::FabricError> {
    let ledger = if let Some(db_id) = cf.d1_database_id.as_deref() {
        let client = match cf.d1_base_url.as_deref() {
            Some(base) => infrastructure::CloudflareD1Client::with_base_url(
                base,
                &cf.account_id,
                db_id,
                &cf.api_token,
            ),
            None => infrastructure::CloudflareD1Client::new(&cf.account_id, db_id, &cf.api_token),
        };
        D1Ledger::with_cloudflare(data_dir.map(|d| d.join("d1")), Arc::new(client))?
    } else if let Some(dir) = data_dir {
        D1Ledger::open(dir.join("d1"))?
    } else {
        D1Ledger::new()
    };

    let r2 = if let (Some(bucket), Some(ak), Some(sk)) = (
        cf.r2_bucket.as_deref(),
        cf.r2_access_key_id.as_deref(),
        cf.r2_secret_access_key.as_deref(),
    ) {
        let client = match cf.r2_endpoint.as_deref() {
            Some(ep) => infrastructure::CloudflareR2Client::with_endpoint(ep, bucket, ak, sk),
            None => infrastructure::CloudflareR2Client::new(&cf.account_id, bucket, ak, sk),
        };
        R2ObjectStore::with_cloudflare(data_dir.map(|d| d.join("r2")), Arc::new(client))?
    } else if let Some(dir) = data_dir {
        R2ObjectStore::open(dir.join("r2"))?
    } else {
        R2ObjectStore::new()
    };

    let queue = if let Some(queue_id) = cf.queue_id.as_deref() {
        let client = match cf.queue_base_url.as_deref() {
            Some(base) => infrastructure::CloudflareQueueClient::with_base_url(
                base,
                &cf.account_id,
                queue_id,
                &cf.api_token,
            ),
            None => {
                infrastructure::CloudflareQueueClient::new(&cf.account_id, queue_id, &cf.api_token)
            }
        };
        DispatchQueue::with_cloudflare(Arc::new(client))
    } else {
        DispatchQueue::new()
    };

    let vault = CredentialVault::new(master_secret);
    let shard_registry = ShardRegistry::new(ledger.clone(), vault);
    let router = FederationRouter::new(ledger.clone());
    let stream_hub = match cf.stream_hub_url.as_deref() {
        Some(url) => StreamHubDO::with_cloudflare_publish_url(url),
        None => StreamHubDO::new(),
    };
    let providers = ProviderAdapterRegistry::with_heav3ns_runtime(allow_loopback_http);
    let joyride = Arc::new(JoyRideEngine::default());
    let efficiency_metrics = SharedState::new(InfrastructureEfficiencyMetrics::default());
    let single_flight = Arc::new(SingleFlightCoordinator::new());
    let cms_bridge = Arc::new(infrastructure::Heav3nsPressBridge::new(r2.clone()));

    let fabric = HeavensFabric::new(
        ledger,
        shard_registry,
        router,
        r2,
        stream_hub,
        queue,
        providers,
        joyride,
        efficiency_metrics,
        single_flight,
        cms_bridge,
    );
    let _ = fabric.recover_on_startup();
    Ok(fabric)
}
