// [LAYER: CORE]
pub mod api;
pub mod core;
pub mod crypto;
pub mod domain;
pub mod execution;
pub mod federation;
pub mod ledger;
pub mod plumbing;
pub mod providers;
pub mod storage;

pub use self::api::*;

use crypto::CredentialVault;
use execution::{DispatchQueue, HeavensFabric, StreamHubDO};
use federation::{FederationRouter, ShardRegistry};
use ledger::D1Ledger;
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

    HeavensFabric::new(
        ledger,
        shard_registry,
        router,
        r2,
        stream_hub,
        queue,
        providers,
    )
}

