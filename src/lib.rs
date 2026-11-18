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
    let cms_ops = Arc::new(infrastructure::CmsOpsStore::new(r2.clone()));
    let cms_themes = Arc::new(infrastructure::CmsThemeStore::new(r2.clone()));
    let isolation = Arc::new(infrastructure::IsolationStore::new());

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
        cms_ops,
        cms_themes,
        isolation,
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
    let shard_registry = ShardRegistry::new(ledger.clone(), vault)
        .with_allow_loopback_endpoints(allow_loopback_http);
    let router = FederationRouter::new(ledger.clone());
    let (stream_hub, queue, cms_bridge, cms_ops, cms_themes) = if let Some(url) = redis_url {
        let redis = Arc::new(infrastructure::RedisBus::connect_url(url)?);
        (
            StreamHubDO::with_redis(Arc::clone(&redis)),
            DispatchQueue::with_redis(Arc::clone(&redis)),
            Arc::new(infrastructure::Heav3nsPressBridge::with_redis(
                r2.clone(),
                Arc::clone(&redis),
            )),
            Arc::new(infrastructure::CmsOpsStore::with_redis(
                r2.clone(),
                Arc::clone(&redis),
            )),
            Arc::new(infrastructure::CmsThemeStore::with_coordinator(
                r2.clone(),
                Some(infrastructure::CoherenceCoordinator::Redis(redis)),
            )),
        )
    } else {
        (
            StreamHubDO::new(),
            DispatchQueue::new(),
            Arc::new(infrastructure::Heav3nsPressBridge::new(r2.clone())),
            Arc::new(infrastructure::CmsOpsStore::new(r2.clone())),
            Arc::new(infrastructure::CmsThemeStore::new(r2.clone())),
        )
    };
    let providers = ProviderAdapterRegistry::with_heav3ns_runtime(allow_loopback_http);
    let joyride = Arc::new(JoyRideEngine::default());
    let efficiency_metrics = SharedState::new(InfrastructureEfficiencyMetrics::default());
    let single_flight = Arc::new(SingleFlightCoordinator::new());
    let isolation = Arc::new(match data_dir {
        Some(dir) => infrastructure::IsolationStore::open(dir.join("isolation"))?,
        None => infrastructure::IsolationStore::new(),
    });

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
        cms_ops,
        cms_themes,
        isolation,
    );
    let _ = fabric.recover_on_startup();
    Ok(fabric)
}

#[derive(Clone, Default)]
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
    /// Optional Cloudflare Worker URL hosting `CmsCoordinationDO` (`/internal/coordination/:ns/*`).
    /// When set alongside `internal_secret`, replaces Redis completely with Cloudflare Durable Object SQLite CAS & leases.
    pub coordination_url: Option<String>,
    pub internal_secret: Option<String>,
    /// Cloudflare Email Service (Beta): optional Worker `/internal/email/send` bridge URL (`[[send_email]]` binding).
    pub email_worker_url: Option<String>,
    /// Cloudflare Email Service REST API base override (defaults to `https://api.cloudflare.com/client/v4`).
    pub email_base_url: Option<String>,
    /// Verified sender address for Cloudflare Email Service (e.g. `orders@example.com`).
    pub email_from: Option<String>,
    /// Friendly display name for outbound Cloudflare Email Service receipts/alerts.
    pub email_from_name: Option<String>,
}

impl std::fmt::Debug for CloudflareBackendConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudflareBackendConfig")
            .field("account_id", &self.account_id)
            .field("api_token", &"[REDACTED]")
            .field("d1_database_id", &self.d1_database_id)
            .field("queue_id", &self.queue_id)
            .field("r2_bucket", &self.r2_bucket)
            .field(
                "r2_access_key_id",
                &self.r2_access_key_id.as_ref().map(|_| "[REDACTED]"),
            )
            .field(
                "r2_secret_access_key",
                &self.r2_secret_access_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("stream_hub_url", &self.stream_hub_url)
            .field("coordination_url", &self.coordination_url)
            .field(
                "internal_secret",
                &self.internal_secret.as_ref().map(|_| "[REDACTED]"),
            )
            .finish()
    }
}

/// Builds a 100% Cloudflare-native production `HeavensFabric` wired to Cloudflare D1,
/// Cloudflare Queues, Cloudflare R2 (conditional S3 ETag CAS + leases), optional `StreamHubDO`,
/// optional `CmsCoordinationDO` SQLite coordinator, and `GALXAI_CF_AI_GATEWAY` — with zero Redis.
pub fn build_production_fabric_with_cloudflare(
    master_secret: &str,
    data_dir: Option<&std::path::Path>,
    allow_loopback_http: bool,
    cf: &CloudflareBackendConfig,
) -> Result<HeavensFabric, domain::FabricError> {
    let (ledger, d1_mirror) = if let Some(db_id) = cf.d1_database_id.as_deref() {
        let client = Arc::new(match cf.d1_base_url.as_deref() {
            Some(base) => infrastructure::CloudflareD1Client::with_base_url(
                base,
                &cf.account_id,
                db_id,
                &cf.api_token,
            ),
            None => infrastructure::CloudflareD1Client::new(&cf.account_id, db_id, &cf.api_token),
        });
        (
            D1Ledger::with_cloudflare(data_dir.map(|d| d.join("d1")), Arc::clone(&client))?,
            Some(client),
        )
    } else if let Some(dir) = data_dir {
        (D1Ledger::open(dir.join("d1"))?, None)
    } else {
        (D1Ledger::new(), None)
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
    let shard_registry = ShardRegistry::new(ledger.clone(), vault)
        .with_allow_loopback_endpoints(allow_loopback_http);
    let router = FederationRouter::new(ledger.clone());
    let stream_hub = match cf.stream_hub_url.as_deref() {
        Some(url) => {
            StreamHubDO::with_cloudflare_publish_url_and_secret(url, cf.internal_secret.clone())
        }
        None => StreamHubDO::new(),
    };
    let providers = ProviderAdapterRegistry::with_heav3ns_runtime(allow_loopback_http);
    let joyride = Arc::new(JoyRideEngine::default());
    let efficiency_metrics = SharedState::new(InfrastructureEfficiencyMetrics::default());
    let single_flight = Arc::new(SingleFlightCoordinator::new());
    let from_email = cf
        .email_from
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("orders@galx.ai");
    let from_name = cf
        .email_from_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("GALXAI Storefront");
    let email_client = if let Some(worker_url) = cf
        .email_worker_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let secret = cf.internal_secret.as_deref().unwrap_or("");
        Some(Arc::new(
            infrastructure::CloudflareEmailClient::new_worker_bridge(
                worker_url, secret, from_email, from_name,
            ),
        ))
    } else if !cf.account_id.trim().is_empty()
        && !cf.api_token.trim().is_empty()
        && (cf.email_base_url.is_some() || cf.email_from.is_some())
    {
        let client = match cf.email_base_url.as_deref() {
            Some(base) => infrastructure::CloudflareEmailClient::with_rest_base_url(
                base,
                &cf.account_id,
                &cf.api_token,
                from_email,
                from_name,
            ),
            None => infrastructure::CloudflareEmailClient::new_rest(
                &cf.account_id,
                &cf.api_token,
                from_email,
                from_name,
            ),
        };
        Some(Arc::new(client))
    } else {
        None
    };

    let (cms_bridge, mut ops_store, cms_themes) =
        if let Some(coord_url) = cf.coordination_url.as_deref() {
            let secret = cf.internal_secret.as_deref().unwrap_or("");
            let ops_do = Arc::new(infrastructure::CloudflareCoordinationClient::new(
                coord_url, "cms_ops", secret,
            ));
            let press_do = Arc::new(ops_do.with_namespace("cms_press"));
            let theme_do = Arc::new(ops_do.with_namespace("cms_themes"));
            (
                Arc::new(infrastructure::Heav3nsPressBridge::with_cloudflare_do(
                    r2.clone(),
                    press_do,
                )),
                infrastructure::CmsOpsStore::with_cloudflare_do(r2.clone(), ops_do),
                Arc::new(infrastructure::CmsThemeStore::with_coordinator(
                    r2.clone(),
                    Some(infrastructure::CoherenceCoordinator::CloudflareDo(theme_do)),
                )),
            )
        } else {
            (
                Arc::new(infrastructure::Heav3nsPressBridge::new(r2.clone())),
                infrastructure::CmsOpsStore::new(r2.clone()),
                Arc::new(infrastructure::CmsThemeStore::new(r2.clone())),
            )
        };
    if let Some(d1) = d1_mirror {
        ops_store = ops_store.with_d1_mirror(d1);
    }
    if let Some(eml) = email_client {
        ops_store = ops_store.with_email_client(eml);
    }
    let cms_ops = Arc::new(ops_store);
    let isolation = Arc::new(match data_dir {
        Some(dir) => infrastructure::IsolationStore::open(dir.join("isolation"))?,
        None => infrastructure::IsolationStore::new(),
    });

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
        cms_ops,
        cms_themes,
        isolation,
    );
    let _ = fabric.recover_on_startup();
    Ok(fabric)
}
