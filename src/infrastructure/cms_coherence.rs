// [LAYER: INFRASTRUCTURE]
//! Shared distributed coherence coordinator supporting Cloudflare Durable Objects
//! (`CmsCoordinationDO` SQLite), Cloudflare R2 conditional S3 leases/ETag CAS,
//! shared-disk lockfiles, and optional self-hosted Redis (`--redis-url`).

use std::sync::Arc;
use std::time::Duration;

use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::domain::types::FabricError;
use crate::infrastructure::cf_coordination::{CloudflareCoordinationClient, CoordChangeEvent};
use crate::infrastructure::distributed::RedisBus;
use crate::infrastructure::DiskFileLock;
use crate::storage::R2ObjectStore;

#[derive(Clone)]
pub enum CoherenceCoordinator {
    /// Cloudflare Durable Object (`CmsCoordinationDO` SQLite) for production `--cloudflare`.
    CloudflareDo(Arc<CloudflareCoordinationClient>),
    /// Self-hosted Redis RESP2 bus (only for non-Cloudflare `--redis-url` mode).
    Redis(Arc<RedisBus>),
}

enum RemoteLeaseHandle {
    CloudflareDo {
        client: Arc<CloudflareCoordinationClient>,
        key: String,
        owner: String,
    },
    CloudflareR2 {
        r2: R2ObjectStore,
        key: String,
        owner: String,
    },
    Redis {
        redis: Arc<RedisBus>,
        key: String,
        owner: String,
    },
}

/// RAII distributed coherence lock spanning Durable Objects / R2 Leases / Redis and shared disk.
pub(crate) struct DistributedLeaseGuard {
    _disk: Option<DiskFileLock>,
    remote: Option<RemoteLeaseHandle>,
}

impl Drop for DistributedLeaseGuard {
    fn drop(&mut self) {
        let Some(remote) = self.remote.take() else {
            return;
        };
        match remote {
            RemoteLeaseHandle::CloudflareDo { client, key, owner } => {
                let _ = client.release_lease_sync(&key, &owner);
            }
            RemoteLeaseHandle::CloudflareR2 { r2, key, owner } => {
                r2.release_cf_lease(&key, &owner);
            }
            RemoteLeaseHandle::Redis { redis, key, owner } => {
                let _ = redis.release_lock_sync(&key, &owner);
            }
        }
    }
}

impl CoherenceCoordinator {
    pub fn is_cloudflare(&self) -> bool {
        matches!(self, Self::CloudflareDo(_))
    }

    pub fn get_ver_sync(&self, state_key: &str, ver_key: &str) -> Result<u64, FabricError> {
        match self {
            Self::CloudflareDo(do_client) => do_client.get_ver_sync(state_key),
            Self::Redis(redis) => Ok(redis
                .get_bytes_sync(ver_key)?
                .and_then(|b| String::from_utf8(b).ok())
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(0)),
        }
    }

    pub fn get_bytes_sync(&self, state_key: &str) -> Result<Option<Vec<u8>>, FabricError> {
        match self {
            Self::CloudflareDo(do_client) => {
                Ok(do_client.get_state_sync(state_key)?.map(|(_, b)| b))
            }
            Self::Redis(redis) => redis.get_bytes_sync(state_key),
        }
    }

    pub fn set_bytes_sync(
        &self,
        key: &str,
        value: &[u8],
        channel: &str,
        event_payload: &[u8],
    ) -> Result<(), FabricError> {
        match self {
            Self::CloudflareDo(do_client) => {
                let _ = do_client.cas_state_sync(key, None, None, value)?;
                Ok(())
            }
            Self::Redis(redis) => {
                redis.set_bytes_sync(key, value)?;
                let _ = redis.publish_sync(channel, event_payload);
                Ok(())
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn cas_publish_state_sync(
        &self,
        state_key: &str,
        ver_key: &str,
        expected_ver: u64,
        next_ver: u64,
        state_bytes: &[u8],
        channel: &str,
        event_payload: &[u8],
    ) -> Result<bool, FabricError> {
        match self {
            Self::CloudflareDo(do_client) => {
                let committed = do_client.cas_state_sync(
                    state_key,
                    Some(expected_ver),
                    Some(next_ver),
                    state_bytes,
                )?;
                Ok(committed.is_some())
            }
            Self::Redis(redis) => redis.cas_publish_state_sync(
                state_key,
                ver_key,
                expected_ver,
                next_ver,
                state_bytes,
                channel,
                event_payload,
            ),
        }
    }

    pub fn del_and_publish_sync(
        &self,
        keys: &[&str],
        channel: &str,
        event_payload: &[u8],
    ) -> Result<(), FabricError> {
        match self {
            Self::CloudflareDo(do_client) => do_client.del_keys_sync(keys),
            Self::Redis(redis) => redis.del_and_publish_sync(keys, channel, event_payload),
        }
    }

    /// Acquires a distributed lock via `CmsCoordinationDO`, `RedisBus`, or native
    /// Cloudflare R2 `If-None-Match` leases, plus optional shared-volume disk lockfile.
    pub(crate) fn acquire_distributed_lock(
        coordinator: Option<&Self>,
        r2: &R2ObjectStore,
        remote_lock_key: &str,
        r2_lease_key: &str,
        disk_lock_key: &str,
        ttl_ms: u64,
    ) -> Result<DistributedLeaseGuard, FabricError> {
        let owner = format!("rep_{}", Uuid::new_v4().simple());
        let remote = match coordinator {
            Some(Self::CloudflareDo(client)) => {
                let mut ok = false;
                for attempt in 0..200 {
                    if client.acquire_lease_sync(remote_lock_key, &owner, ttl_ms)? {
                        ok = true;
                        break;
                    }
                    if attempt < 199 {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
                if !ok {
                    return Err(FabricError::Internal(format!(
                        "timed out acquiring Cloudflare DO lease '{remote_lock_key}'"
                    )));
                }
                Some(RemoteLeaseHandle::CloudflareDo {
                    client: Arc::clone(client),
                    key: remote_lock_key.to_string(),
                    owner,
                })
            }
            Some(Self::Redis(redis)) => {
                let mut ok = false;
                for attempt in 0..200 {
                    if redis.acquire_lock_sync(remote_lock_key, &owner, ttl_ms)? {
                        ok = true;
                        break;
                    }
                    if attempt < 199 {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
                if !ok {
                    return Err(FabricError::Internal(format!(
                        "timed out acquiring Redis lock '{remote_lock_key}'"
                    )));
                }
                Some(RemoteLeaseHandle::Redis {
                    redis: Arc::clone(redis),
                    key: remote_lock_key.to_string(),
                    owner,
                })
            }
            None if r2.has_cloudflare() => {
                let mut ok = false;
                for attempt in 0..200 {
                    if r2.acquire_cf_lease(r2_lease_key, &owner, ttl_ms)? {
                        ok = true;
                        break;
                    }
                    if attempt < 199 {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
                if !ok {
                    return Err(FabricError::Internal(format!(
                        "timed out acquiring Cloudflare R2 conditional lease '{r2_lease_key}'"
                    )));
                }
                Some(RemoteLeaseHandle::CloudflareR2 {
                    r2: r2.clone(),
                    key: r2_lease_key.to_string(),
                    owner,
                })
            }
            None => None,
        };
        let _disk = r2.acquire_file_lock(disk_lock_key)?;
        Ok(DistributedLeaseGuard { _disk, remote })
    }

    pub fn spawn_invalidation_listener<F1, F2>(
        &self,
        redis_pattern: &'static str,
        on_redis_msg: F1,
        on_do_change: F2,
    ) -> JoinHandle<()>
    where
        F1: Fn(&[u8]) + Send + Sync + 'static,
        F2: Fn(&CoordChangeEvent) + Send + Sync + 'static,
    {
        match self {
            Self::CloudflareDo(client) => {
                let do_client = Arc::clone(client);
                tokio::spawn(async move {
                    let mut since_seq = 0i64;
                    loop {
                        if let Ok(events) = do_client.poll_changes(since_seq).await {
                            for ev in events {
                                if ev.seq > since_seq {
                                    since_seq = ev.seq;
                                }
                                on_do_change(&ev);
                            }
                        }
                        tokio::time::sleep(Duration::from_millis(250)).await;
                    }
                })
            }
            Self::Redis(redis) => {
                let r = Arc::clone(redis);
                tokio::spawn(async move {
                    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(String, Vec<u8>)>();
                    let reader = Arc::clone(&r);
                    tokio::spawn(async move {
                        loop {
                            let _ = reader.psubscribe_loop(redis_pattern, tx.clone()).await;
                            tokio::time::sleep(Duration::from_millis(250)).await;
                        }
                    });
                    while let Some((_chan, payload)) = rx.recv().await {
                        on_redis_msg(&payload);
                    }
                })
            }
        }
    }
}
