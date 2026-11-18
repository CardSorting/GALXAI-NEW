// [LAYER: INFRASTRUCTURE]
//! Global `app_id -> tenant_id` ownership registry and per-app concurrency locks for `Heav3nsPressBridge`.

use std::sync::{Arc, Mutex};

use crate::domain::types::FabricError;
use crate::infrastructure::cms_coherence::{CoherenceCoordinator, DistributedLeaseGuard};
use crate::infrastructure::press_bridge::{AppKey, Heav3nsPressBridge};
use crate::infrastructure::press_bridge_coherence::CMS_PRESS_INVALIDATE_CHANNEL;

impl Heav3nsPressBridge {
    pub(crate) fn app_owner_r2_key(app_id: &str) -> String {
        format!("cms/app_owners/{app_id}.json")
    }

    pub(crate) fn redis_app_owner_key(app_id: &str) -> String {
        format!("galxai:cms_press:app_owner:{app_id}")
    }

    /// Returns a deterministic per-`(tenant_id, app_id)` in-process mutex so micro-updates
    /// on one tenant site never contend on other tenants' sites.
    pub(crate) fn app_mutex(&self, tenant_id: &str, app_id: &str) -> Arc<Mutex<()>> {
        let key: AppKey = (tenant_id.to_string(), app_id.to_string());
        let mut guard = self.app_locks.write();
        guard
            .entry(key)
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }

    pub(crate) fn lock_app_peers(
        &self,
        tenant_id: &str,
        app_id: &str,
    ) -> Result<DistributedLeaseGuard, FabricError> {
        CoherenceCoordinator::acquire_distributed_lock(
            self.coordinator.as_ref(),
            &self.r2,
            &format!("galxai:cms_press:app_lock:{tenant_id}:{app_id}"),
            &format!("cms/locks/{tenant_id}/{app_id}.lease.json"),
            &format!("cms/locks/{tenant_id}/{app_id}.lock"),
            10_000,
        )
    }

    /// Resolves the canonical owning `tenant_id` for a globally scoped `app_id`, if any.
    pub(crate) fn resolve_app_owner(&self, app_id: &str) -> Option<String> {
        if let Some(owner) = self.app_owners.read().get(app_id).cloned() {
            return Some(owner);
        }
        let coord_key = Self::redis_app_owner_key(app_id);
        let r2_key = Self::app_owner_r2_key(app_id);
        if let Some(ref coord) = self.coordinator {
            if let Ok(Some(bytes)) = coord.get_bytes_sync(&coord_key) {
                if let Ok(owner) = serde_json::from_slice::<String>(&bytes) {
                    if !owner.trim().is_empty() {
                        self.app_owners
                            .write()
                            .insert(app_id.to_string(), owner.clone());
                        return Some(owner);
                    }
                }
            }
        }
        if let Ok(bytes) = self.r2.get_bytes_fresh(&r2_key) {
            if let Ok(owner) = serde_json::from_slice::<String>(&bytes) {
                if !owner.trim().is_empty() {
                    self.app_owners
                        .write()
                        .insert(app_id.to_string(), owner.clone());
                    return Some(owner);
                }
            }
        }
        // Scan already-cached in-memory apps or existing `tenants/*/cms/apps/{app_id}.json` keys.
        if let Some(tid) = self
            .apps
            .read()
            .keys()
            .find(|(_, aid)| aid == app_id)
            .map(|(tid, _)| tid.clone())
        {
            self.app_owners
                .write()
                .insert(app_id.to_string(), tid.clone());
            return Some(tid);
        }
        let suffix = format!("/cms/apps/{app_id}.json");
        for key in self.r2.list_keys_with_prefix("tenants/") {
            if let Some(rest) = key.strip_prefix("tenants/") {
                if let Some(tid) = rest.strip_suffix(&suffix) {
                    if !tid.is_empty() && !tid.contains('/') {
                        self.app_owners
                            .write()
                            .insert(app_id.to_string(), tid.to_string());
                        return Some(tid.to_string());
                    }
                }
            }
        }
        None
    }

    pub(crate) fn persist_app_owner(
        &self,
        app_id: &str,
        tenant_id: &str,
    ) -> Result<(), FabricError> {
        let bytes = serde_json::to_vec(&tenant_id.to_string()).map_err(|e| {
            FabricError::Internal(format!("failed to serialize CMS app owner: {e}"))
        })?;
        if let Some(ref coord) = self.coordinator {
            coord.set_bytes_sync(
                &Self::redis_app_owner_key(app_id),
                &bytes,
                CMS_PRESS_INVALIDATE_CHANNEL,
                format!("app_owner:{app_id}:updated").as_bytes(),
            )?;
        }
        self.r2
            .put_bytes_coherent(&Self::app_owner_r2_key(app_id), bytes)?;
        self.app_owners
            .write()
            .insert(app_id.to_string(), tenant_id.to_string());
        Ok(())
    }

    pub(crate) fn release_app_owner(&self, app_id: &str) {
        self.app_owners.write().remove(app_id);
        let _ = self.r2.delete_bytes(&Self::app_owner_r2_key(app_id));
        if let Some(ref coord) = self.coordinator {
            let coord_key = Self::redis_app_owner_key(app_id);
            let _ = coord.del_and_publish_sync(
                &[coord_key.as_str()],
                CMS_PRESS_INVALIDATE_CHANNEL,
                format!("app_owner:{app_id}:deleted").as_bytes(),
            );
        }
    }

    /// Rejects creating an `app_id` that is owned by another tenant OR collides with another tenant's active slug.
    pub(crate) fn assert_app_id_available_for_tenant(
        &self,
        tenant_id: &str,
        app_id: &str,
    ) -> Result<(), FabricError> {
        if let Some(owner_tid) = self.resolve_app_owner(app_id) {
            if owner_tid != tenant_id {
                return Err(FabricError::CrossTenantAccess {
                    expected: owner_tid,
                    actual: tenant_id.to_string(),
                });
            }
        }
        if let Some((slug_tid, _)) = self.slug_owner(app_id) {
            if slug_tid != tenant_id {
                return Err(FabricError::CrossTenantAccess {
                    expected: slug_tid,
                    actual: tenant_id.to_string(),
                });
            }
        }
        Ok(())
    }

    /// Rejects claiming a `slug` that is owned by another deployment OR collides with another tenant's `app_id`.
    pub(crate) fn assert_slug_available_for_tenant(
        &self,
        tenant_id: &str,
        app_id: &str,
        slug: &str,
    ) -> Result<(), FabricError> {
        if let Some((owner_tenant, owner_app)) = self.slug_owner(slug) {
            if owner_tenant != tenant_id || owner_app != app_id {
                return Err(FabricError::BadRequest(format!(
                    "CMS slug '{slug}' is already claimed by another deployment"
                )));
            }
        }
        if let Some(owner_tid) = self.resolve_app_owner(slug) {
            if owner_tid != tenant_id {
                return Err(FabricError::CrossTenantAccess {
                    expected: owner_tid,
                    actual: tenant_id.to_string(),
                });
            }
        }
        Ok(())
    }
}
