// [LAYER: INFRASTRUCTURE]
//! Tenant ownership binding, verified deletion, and fault-contained cron sweeps for `CmsOpsStore`.

use chrono::Utc;

use crate::domain::types::FabricError;
use crate::infrastructure::cms_ops::CmsOpsStore;

const CMS_OPS_INVALIDATE_CHANNEL: &str = "galxai:cms_ops:invalidate";

impl CmsOpsStore {
    pub(crate) fn assert_or_bind_state_tenant(
        state: &mut crate::domain::types::OpsSiteState,
        tenant_id: &str,
    ) -> Result<bool, FabricError> {
        let clean_tid = tenant_id.trim();
        if let Some(ref owner) = state.tenant_id {
            if owner != clean_tid {
                return Err(FabricError::CrossTenantAccess {
                    expected: owner.clone(),
                    actual: clean_tid.to_string(),
                });
            }
            return Ok(false);
        }
        state.tenant_id = Some(clean_tid.to_string());
        Ok(true)
    }

    pub(crate) fn bind_site_tenant_impl(
        &self,
        site_key: &str,
        app_id: &str,
        tenant_id: &str,
    ) -> Result<(), FabricError> {
        let clean_tid = tenant_id.trim();
        if clean_tid.is_empty() {
            return Err(FabricError::BadRequest(
                "tenant_id is required to bind CMS ops site".to_string(),
            ));
        }
        if let Some(entry) = self.states.read().get(site_key) {
            if let Some(ref owner) = entry.state.tenant_id {
                if owner != clean_tid {
                    return Err(FabricError::CrossTenantAccess {
                        expected: owner.clone(),
                        actual: clean_tid.to_string(),
                    });
                }
                return Ok(());
            }
        }
        self.with_distributed_site_lock(site_key, || {
            let mut state = self.load_for_write(site_key, app_id)?;
            if !Self::assert_or_bind_state_tenant(&mut state, clean_tid)? {
                return Ok(());
            }
            self.save_state(site_key, state)
        })
    }

    pub(crate) fn delete_site_state_for_tenant_impl(
        &self,
        site_key: &str,
        tenant_id: &str,
    ) -> Result<(), FabricError> {
        let clean_tid = tenant_id.trim();
        self.with_distributed_site_lock(site_key, || {
            match self.load_for_write(site_key, site_key) {
                Ok(state) => {
                    if let Some(ref owner) = state.tenant_id {
                        if owner != clean_tid {
                            return Err(FabricError::CrossTenantAccess {
                                expected: owner.clone(),
                                actual: clean_tid.to_string(),
                            });
                        }
                    }
                }
                Err(FabricError::ArtifactNotFound(_)) => return Ok(()),
                Err(e) => return Err(e),
            }
            self.states.write().remove(site_key);
            let _ = self.r2.delete_bytes(&Self::state_key(site_key));
            if let Some(ref coord) = self.coordinator {
                let sk = Self::redis_state_key(site_key);
                let vk = Self::redis_ver_key(site_key);
                let _ = coord.del_and_publish_sync(
                    &[sk.as_str(), vk.as_str()],
                    CMS_OPS_INVALIDATE_CHANNEL,
                    format!("{site_key}:deleted").as_bytes(),
                );
            }
            Ok(())
        })
    }

    /// Sweeps expired stock reservations across all cached/active and persisted sites.
    /// Per-site errors are isolated and logged so one corrupt or locked site cannot abort
    /// reservation expiry for other tenants.
    pub(crate) fn expire_all_reservations_impl(&self) -> Result<(usize, usize), FabricError> {
        let mut slug_set: std::collections::BTreeSet<String> = {
            let guard = self.states.read();
            guard.keys().cloned().collect()
        };
        for key in self.r2.list_keys_with_prefix("cms/ops/") {
            if let Some(rest) = key
                .strip_prefix("cms/ops/")
                .and_then(|s| s.strip_suffix("/state.json"))
            {
                if !rest.is_empty() && !rest.contains('/') {
                    slug_set.insert(rest.to_string());
                }
            }
        }
        let mut sites_swept = 0usize;
        let mut total_released = 0usize;
        let now = Utc::now();
        for slug in slug_set {
            let sweep_res = (|| -> Result<usize, FabricError> {
                let site_lock = self.site_lock(&slug);
                let _guard = site_lock
                    .lock()
                    .map_err(|p| FabricError::Internal(p.to_string()))?;
                let _dist = self.lock_distributed_peers(&slug)?;
                let mut state = self.load_for_write(&slug, "")?;
                let released = Self::sweep_expired_reservations_inner(&mut state, now);
                if released > 0 {
                    self.save_state(&slug, state)?;
                }
                Ok(released)
            })();
            match sweep_res {
                Ok(released) => {
                    sites_swept += 1;
                    total_released += released;
                }
                Err(err) => {
                    eprintln!(
                        "WARN: skipping reservation sweep for corrupted/locked site '{slug}': {err}"
                    );
                }
            }
        }
        Ok((sites_swept, total_released))
    }
}
