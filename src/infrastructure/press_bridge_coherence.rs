// [LAYER: INFRASTRUCTURE]
//! Multi-replica coherence, Redis CAS replication, PSUBSCRIBE cache invalidation,
//! and shared-volume freshness helpers for `Heav3nsPressBridge`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use heav3ns_press::core::ContentService;
use heav3ns_press::domain::content::{ContentItem, ContentRevision};
use heav3ns_press::domain::interfaces::{IContentStore, ItemFilter, StoreStats};
use heav3ns_press::domain::policy::PublishingPolicy;

use crate::domain::types::{CmsAppRecord, CmsPageOverlay, FabricError};
use crate::infrastructure::cms_coherence::{CoherenceCoordinator, DistributedLeaseGuard};
use crate::infrastructure::press_bridge::{AppKey, Heav3nsPressBridge, SlugOwner};

/// In-memory `heav3ns_press::domain::interfaces::IContentStore` adapter scoped to a single
/// tenant CMS publication pass so `ContentService` & `PublishingPolicy` validate and hash
/// every page without mutating external global state.
#[derive(Default)]
pub(crate) struct TenantPressContentStore {
    items: HashMap<String, ContentItem>,
    revisions: HashMap<String, Vec<ContentRevision>>,
}

impl IContentStore for TenantPressContentStore {
    fn get_item(&self, id: &str) -> Result<Option<ContentItem>, String> {
        Ok(self.items.get(id).cloned())
    }

    fn get_item_by_slug(&self, slug: &str) -> Result<Option<ContentItem>, String> {
        Ok(self.items.values().find(|i| i.slug == slug).cloned())
    }

    fn list_items(&self, _filter: Option<&ItemFilter>) -> Result<Vec<ContentItem>, String> {
        Ok(self.items.values().cloned().collect())
    }

    fn save_item(&mut self, item: &ContentItem) -> Result<(), String> {
        self.items.insert(item.id.clone(), item.clone());
        Ok(())
    }

    fn delete_item(&mut self, id: &str) -> Result<bool, String> {
        Ok(self.items.remove(id).is_some())
    }

    fn save_revision(&mut self, revision: &ContentRevision) -> Result<(), String> {
        self.revisions
            .entry(revision.content_id.clone())
            .or_default()
            .push(revision.clone());
        Ok(())
    }

    fn get_revisions(&self, item_id: &str) -> Result<Vec<ContentRevision>, String> {
        Ok(self.revisions.get(item_id).cloned().unwrap_or_default())
    }

    fn get_latest_valid_revision(&self, item_id: &str) -> Result<Option<ContentRevision>, String> {
        Ok(self.revisions.get(item_id).and_then(|v| v.last()).cloned())
    }

    fn storage_stats(&self) -> Result<StoreStats, String> {
        Ok(StoreStats {
            total_items: self.items.len(),
            published_items: self.items.len(),
            ..StoreStats::default()
        })
    }

    fn compact(&mut self) -> Result<u64, String> {
        Ok(0)
    }
}

pub(crate) const CMS_PRESS_INVALIDATE_CHANNEL: &str = "galxai:cms_press:invalidate";

impl Heav3nsPressBridge {
    pub(crate) fn normalize_pages_via_press(
        &self,
        tenant_id: &str,
        pages: &[CmsPageOverlay],
    ) -> Result<Vec<CmsPageOverlay>, FabricError> {
        if pages.is_empty() {
            return Err(FabricError::BadRequest(
                "CMS app must contain at least one page to publish to HEAV3NS-PRESS".to_string(),
            ));
        }

        let store = Arc::new(std::sync::Mutex::new(TenantPressContentStore::default()));
        let service = ContentService::new(store, PublishingPolicy::default());
        let mut out = Vec::with_capacity(pages.len());

        for page in pages {
            let body_md = if page.body.is_empty() {
                page.summary.clone()
            } else {
                page.body.join("\n\n")
            };
            let draft = service
                .create_draft(&page.slug, &page.title, &body_md, tenant_id)
                .map_err(|e| {
                    FabricError::BadRequest(format!(
                        "HEAV3NS-PRESS policy rejected page '{}': {e}",
                        page.slug
                    ))
                })?;
            let published = service.publish_now(&draft.id).map_err(|e| {
                FabricError::BadRequest(format!(
                    "HEAV3NS-PRESS publish failed for '{}': {e}",
                    page.slug
                ))
            })?;

            out.push(CmsPageOverlay {
                slug: published.slug,
                title: published.title,
                badge: page.badge.clone(),
                summary: page.summary.clone(),
                body: page.body.clone(),
                sections: page.sections.clone(),
                nav_placement: page.nav_placement.clone(),
                nav_group: page.nav_group.clone(),
                translations: page.translations.clone(),
                version: page.version.max(published.version),
                sha256_hash: published.sha256_hash,
                updated_at: Some(published.updated_at),
            });
        }
        Ok(out)
    }

    pub(crate) fn app_r2_key(tenant_id: &str, app_id: &str) -> String {
        format!("tenants/{tenant_id}/cms/apps/{app_id}.json")
    }

    pub(crate) fn tenant_index_r2_key(tenant_id: &str) -> String {
        format!("tenants/{tenant_id}/cms/index.json")
    }

    pub(crate) fn slug_r2_key(slug: &str) -> String {
        format!("cms/slugs/{slug}.json")
    }

    pub(crate) fn custom_domain_r2_key(domain: &str) -> String {
        format!("cms/domains/{domain}.json")
    }

    fn redis_app_key(tenant_id: &str, app_id: &str) -> String {
        format!("galxai:cms_press:app:{tenant_id}:{app_id}")
    }

    fn redis_app_ver_key(tenant_id: &str, app_id: &str) -> String {
        format!("galxai:cms_press:app_ver:{tenant_id}:{app_id}")
    }

    fn redis_index_key(tenant_id: &str) -> String {
        format!("galxai:cms_press:index:{tenant_id}")
    }

    fn redis_slug_key(slug: &str) -> String {
        format!("galxai:cms_press:slug:{slug}")
    }

    fn redis_domain_key(domain: &str) -> String {
        format!("galxai:cms_press:domain:{domain}")
    }

    pub(crate) fn lock_publish_peers(&self) -> Result<DistributedLeaseGuard, FabricError> {
        CoherenceCoordinator::acquire_distributed_lock(
            self.coordinator.as_ref(),
            &self.r2,
            "galxai:cms_press:publish_lock",
            "cms/locks/publish_lease.json",
            "cms/locks/publish.lock",
            10_000,
        )
    }

    fn read_remote_tenant_index(&self, tenant_id: &str) -> Vec<String> {
        if let Some(ref coord) = self.coordinator {
            if let Ok(Some(bytes)) = coord.get_bytes_sync(&Self::redis_index_key(tenant_id)) {
                if let Ok(ids) = serde_json::from_slice::<Vec<String>>(&bytes) {
                    return ids;
                }
            }
        }
        if let Ok(bytes) = self
            .r2
            .get_bytes_fresh(&Self::tenant_index_r2_key(tenant_id))
        {
            if let Ok(ids) = serde_json::from_slice::<Vec<String>>(&bytes) {
                return ids;
            }
        }
        Vec::new()
    }

    fn write_tenant_index(
        &self,
        tenant_id: &str,
        include_id: Option<&str>,
        exclude_id: Option<&str>,
    ) -> Result<(), FabricError> {
        let mut set: HashSet<String> = self
            .read_remote_tenant_index(tenant_id)
            .into_iter()
            .collect();
        for ((t, id), _) in self.apps.read().iter() {
            if t == tenant_id {
                set.insert(id.clone());
            }
        }
        if let Some(add) = include_id {
            set.insert(add.to_string());
        }
        if let Some(rem) = exclude_id {
            set.remove(rem);
        }
        let mut app_ids: Vec<String> = set.into_iter().collect();
        app_ids.sort();
        let index_bytes = serde_json::to_vec(&app_ids).map_err(|e| {
            FabricError::Internal(format!("failed to serialize CMS tenant index: {e}"))
        })?;
        if let Some(ref coord) = self.coordinator {
            coord.set_bytes_sync(
                &Self::redis_index_key(tenant_id),
                &index_bytes,
                CMS_PRESS_INVALIDATE_CHANNEL,
                format!("index:{tenant_id}:updated").as_bytes(),
            )?;
        }
        self.r2
            .put_bytes_coherent(&Self::tenant_index_r2_key(tenant_id), index_bytes)
    }

    pub(crate) fn persist_app_coherent(&self, app: &CmsAppRecord) -> Result<(), FabricError> {
        let bytes = serde_json::to_vec(app)
            .map_err(|e| FabricError::Internal(format!("failed to serialize CMS app: {e}")))?;
        let key: AppKey = (app.tenant_id.clone(), app.app_id.clone());
        let r2_key = Self::app_r2_key(&app.tenant_id, &app.app_id);

        let next_ver = if let Some(ref coord) = self.coordinator {
            let state_key = Self::redis_app_key(&app.tenant_id, &app.app_id);
            let ver_key = Self::redis_app_ver_key(&app.tenant_id, &app.app_id);
            let cur_ver = coord.get_ver_sync(&state_key, &ver_key)?;
            let next_ver = cur_ver.saturating_add(1).max(1);
            let ok = coord.cas_publish_state_sync(
                &state_key,
                &ver_key,
                cur_ver,
                next_ver,
                &bytes,
                CMS_PRESS_INVALIDATE_CHANNEL,
                format!("app:{}:{}:{}", app.tenant_id, app.app_id, next_ver).as_bytes(),
            )?;
            if !ok {
                self.apps.write().remove(&key);
                self.app_versions.write().remove(&key);
                return Err(FabricError::Conflict(format!(
                    "concurrent write detected on CMS app '{}'",
                    app.app_id
                )));
            }
            next_ver
        } else {
            self.app_versions
                .read()
                .get(&key)
                .map(|(v, _)| v.saturating_add(1))
                .unwrap_or(1)
        };

        self.r2.put_bytes_coherent(&r2_key, bytes)?;
        let disk_stamp = self.r2.disk_version_token(&r2_key);
        self.apps.write().insert(key.clone(), app.clone());
        self.app_versions
            .write()
            .insert(key, (next_ver, disk_stamp));
        self.write_tenant_index(&app.tenant_id, Some(&app.app_id), None)
    }

    pub(crate) fn load_app_coherent(&self, tenant_id: &str, app_id: &str) -> Option<CmsAppRecord> {
        let key: AppKey = (tenant_id.to_string(), app_id.to_string());
        let r2_key = Self::app_r2_key(tenant_id, app_id);

        if let Some(ref coord) = self.coordinator {
            let state_key = Self::redis_app_key(tenant_id, app_id);
            let ver_key = Self::redis_app_ver_key(tenant_id, app_id);
            let remote_ver = coord.get_ver_sync(&state_key, &ver_key).unwrap_or(0);
            if let Some((local_ver, _)) = self.app_versions.read().get(&key).copied() {
                if remote_ver > 0 && local_ver == remote_ver {
                    if let Some(cached) = self.apps.read().get(&key).cloned() {
                        return Some(cached);
                    }
                }
            }
            if let Ok(Some(bytes)) = coord.get_bytes_sync(&state_key) {
                if let Ok(record) = serde_json::from_slice::<CmsAppRecord>(&bytes) {
                    if record.tenant_id == tenant_id {
                        self.apps.write().insert(key.clone(), record.clone());
                        let stamp = self.r2.disk_version_token(&r2_key);
                        self.app_versions
                            .write()
                            .insert(key, (remote_ver.max(1), stamp));
                        return Some(record);
                    }
                }
            }
            if let Ok(bytes) = self.r2.get_bytes_fresh(&r2_key) {
                if let Ok(record) = serde_json::from_slice::<CmsAppRecord>(&bytes) {
                    if record.tenant_id == tenant_id {
                        self.apps.write().insert(key.clone(), record.clone());
                        let stamp = self.r2.disk_version_token(&r2_key);
                        self.app_versions.write().insert(key, (remote_ver, stamp));
                        return Some(record);
                    }
                }
            }
            self.apps.write().remove(&key);
            self.app_versions.write().remove(&key);
            return None;
        }

        if !self.r2.has_cloudflare() {
            let current_stamp = self.r2.disk_version_token(&r2_key);
            if let Some((_, cached_stamp)) = self.app_versions.read().get(&key).copied() {
                if current_stamp == cached_stamp {
                    if let Some(cached) = self.apps.read().get(&key).cloned() {
                        return Some(cached);
                    }
                }
            }
        }

        match self.r2.get_bytes_fresh(&r2_key) {
            Ok(bytes) => {
                if let Ok(record) = serde_json::from_slice::<CmsAppRecord>(&bytes) {
                    if record.tenant_id == tenant_id {
                        let stamp = self.r2.disk_version_token(&r2_key);
                        self.apps.write().insert(key.clone(), record.clone());
                        self.app_versions.write().insert(key, (1, stamp));
                        return Some(record);
                    }
                }
                self.apps.write().remove(&key);
                self.app_versions.write().remove(&key);
                None
            }
            Err(_) => {
                self.apps.write().remove(&key);
                self.app_versions.write().remove(&key);
                None
            }
        }
    }

    pub(crate) fn hydrate_tenant_index(&self, tenant_id: &str) {
        let remote_ids = self.read_remote_tenant_index(tenant_id);
        let remote_set: HashSet<&str> = remote_ids.iter().map(String::as_str).collect();

        let local_stale: Vec<AppKey> = self
            .apps
            .read()
            .keys()
            .filter(|(t, id)| t == tenant_id && !remote_set.contains(id.as_str()))
            .cloned()
            .collect();
        for key in local_stale {
            let r2_key = Self::app_r2_key(&key.0, &key.1);
            if self.coordinator.is_some()
                || self.r2.has_cloudflare()
                || self.r2.disk_version_token(&r2_key).is_none()
            {
                self.apps.write().remove(&key);
                self.app_versions.write().remove(&key);
            }
        }

        for id in remote_ids {
            let _ = self.load_app_coherent(tenant_id, &id);
        }
    }

    pub(crate) fn delete_app_coherent(
        &self,
        tenant_id: &str,
        app_id: &str,
    ) -> Result<(), FabricError> {
        let key: AppKey = (tenant_id.to_string(), app_id.to_string());
        self.apps.write().remove(&key);
        self.app_versions.write().remove(&key);
        let _ = self.r2.delete_bytes(&Self::app_r2_key(tenant_id, app_id));
        if let Some(ref coord) = self.coordinator {
            let _ = coord.del_and_publish_sync(
                &[
                    &Self::redis_app_key(tenant_id, app_id),
                    &Self::redis_app_ver_key(tenant_id, app_id),
                ],
                CMS_PRESS_INVALIDATE_CHANNEL,
                format!("app:{tenant_id}:{app_id}:deleted").as_bytes(),
            );
        }
        self.write_tenant_index(tenant_id, None, Some(app_id))
    }

    fn resolve_routing_owner(
        &self,
        cache: &crate::plumbing::sync::SharedState<HashMap<String, SlugOwner>>,
        coord_key: &str,
        r2_key: &str,
        map_key: &str,
    ) -> Option<SlugOwner> {
        if let Some(ref coord) = self.coordinator {
            match coord.get_bytes_sync(coord_key) {
                Ok(Some(bytes)) => {
                    if let Ok(pair) = serde_json::from_slice::<SlugOwner>(&bytes) {
                        cache.write().insert(map_key.to_string(), pair.clone());
                        return Some(pair);
                    }
                    cache.write().remove(map_key);
                    return None;
                }
                Ok(None) => {
                    if let Ok(bytes) = self.r2.get_bytes_fresh(r2_key) {
                        if let Ok(pair) = serde_json::from_slice::<SlugOwner>(&bytes) {
                            cache.write().insert(map_key.to_string(), pair.clone());
                            return Some(pair);
                        }
                    }
                    cache.write().remove(map_key);
                    return None;
                }
                Err(_) => {}
            }
        }

        match self.r2.get_bytes_fresh(r2_key) {
            Ok(bytes) => {
                if let Ok(pair) = serde_json::from_slice::<SlugOwner>(&bytes) {
                    cache.write().insert(map_key.to_string(), pair.clone());
                    Some(pair)
                } else {
                    cache.write().remove(map_key);
                    None
                }
            }
            Err(_) => {
                cache.write().remove(map_key);
                None
            }
        }
    }

    fn persist_routing_owner(
        &self,
        cache: &crate::plumbing::sync::SharedState<HashMap<String, SlugOwner>>,
        coord_key: &str,
        r2_key: &str,
        map_key: &str,
        event_prefix: &str,
        owner: &SlugOwner,
    ) -> Result<(), FabricError> {
        let bytes = serde_json::to_vec(owner)
            .map_err(|e| FabricError::Internal(format!("failed to serialize route owner: {e}")))?;
        if let Some(ref coord) = self.coordinator {
            coord.set_bytes_sync(
                coord_key,
                &bytes,
                CMS_PRESS_INVALIDATE_CHANNEL,
                format!("{event_prefix}:{map_key}:updated").as_bytes(),
            )?;
        }
        self.r2.put_bytes_coherent(r2_key, bytes)?;
        cache.write().insert(map_key.to_string(), owner.clone());
        Ok(())
    }

    fn release_routing_owner(
        &self,
        cache: &crate::plumbing::sync::SharedState<HashMap<String, SlugOwner>>,
        coord_key: &str,
        r2_key: &str,
        map_key: &str,
        event_prefix: &str,
    ) {
        cache.write().remove(map_key);
        let _ = self.r2.delete_bytes(r2_key);
        if let Some(ref coord) = self.coordinator {
            let _ = coord.del_and_publish_sync(
                &[coord_key],
                CMS_PRESS_INVALIDATE_CHANNEL,
                format!("{event_prefix}:{map_key}:deleted").as_bytes(),
            );
        }
    }

    pub(crate) fn slug_owner(&self, slug: &str) -> Option<SlugOwner> {
        self.resolve_routing_owner(
            &self.slugs,
            &Self::redis_slug_key(slug),
            &Self::slug_r2_key(slug),
            slug,
        )
    }

    pub(crate) fn custom_domain_owner(&self, domain: &str) -> Option<SlugOwner> {
        self.resolve_routing_owner(
            &self.custom_domains,
            &Self::redis_domain_key(domain),
            &Self::custom_domain_r2_key(domain),
            domain,
        )
    }

    pub(crate) fn persist_slug_owner(
        &self,
        slug: &str,
        owner: &SlugOwner,
    ) -> Result<(), FabricError> {
        self.persist_routing_owner(
            &self.slugs,
            &Self::redis_slug_key(slug),
            &Self::slug_r2_key(slug),
            slug,
            "slug",
            owner,
        )
    }

    pub(crate) fn release_slug(&self, slug: &str) {
        self.release_routing_owner(
            &self.slugs,
            &Self::redis_slug_key(slug),
            &Self::slug_r2_key(slug),
            slug,
            "slug",
        );
    }

    pub(crate) fn persist_custom_domain_owner(
        &self,
        domain: &str,
        owner: &SlugOwner,
    ) -> Result<(), FabricError> {
        self.persist_routing_owner(
            &self.custom_domains,
            &Self::redis_domain_key(domain),
            &Self::custom_domain_r2_key(domain),
            domain,
            "domain",
            owner,
        )
    }

    pub(crate) fn release_custom_domain(&self, domain: &str) {
        self.release_routing_owner(
            &self.custom_domains,
            &Self::redis_domain_key(domain),
            &Self::custom_domain_r2_key(domain),
            domain,
            "domain",
        );
    }

    /// Starts the cross-replica invalidation subscriber (`CmsCoordinationDO` change-cursor
    /// poll in Cloudflare production or Redis `PSUBSCRIBE` in self-hosted mode).
    pub fn spawn_coherence_subscriber(&self) -> Option<tokio::task::JoinHandle<()>> {
        let coord = self.coordinator.as_ref()?;
        let br_redis = self.clone();
        let br_do = self.clone();
        Some(coord.spawn_invalidation_listener(
            "galxai:cms_press:invalidate*",
            move |payload| {
                if let Ok(msg) = std::str::from_utf8(payload) {
                    if let Some(rest) = msg.strip_prefix("app:") {
                        let mut parts = rest.splitn(3, ':');
                        if let (Some(t), Some(a), Some(_tag)) =
                            (parts.next(), parts.next(), parts.next())
                        {
                            let key = (t.to_string(), a.to_string());
                            br_redis.apps.write().remove(&key);
                            br_redis.app_versions.write().remove(&key);
                        }
                    } else if let Some(rest) = msg.strip_prefix("app_owner:") {
                        if let Some((aid, _)) = rest.rsplit_once(':') {
                            br_redis.app_owners.write().remove(aid);
                        }
                    } else if let Some(rest) = msg.strip_prefix("slug:") {
                        if let Some((slug, _)) = rest.rsplit_once(':') {
                            br_redis.slugs.write().remove(slug);
                        }
                    } else if let Some(rest) = msg.strip_prefix("domain:") {
                        if let Some((domain, _)) = rest.rsplit_once(':') {
                            br_redis.custom_domains.write().remove(domain);
                        }
                    }
                }
            },
            move |ev| {
                if let Some(rest) = ev.state_key.strip_prefix("galxai:cms_press:app:") {
                    if let Some((t, a)) = rest.split_once(':') {
                        let key = (t.to_string(), a.to_string());
                        br_do.apps.write().remove(&key);
                        br_do.app_versions.write().remove(&key);
                    }
                } else if let Some(aid) = ev.state_key.strip_prefix("galxai:cms_press:app_owner:") {
                    br_do.app_owners.write().remove(aid);
                } else if let Some(slug) = ev.state_key.strip_prefix("galxai:cms_press:slug:") {
                    br_do.slugs.write().remove(slug);
                } else if let Some(domain) = ev.state_key.strip_prefix("galxai:cms_press:domain:") {
                    br_do.custom_domains.write().remove(domain);
                }
            },
        ))
    }
}

pub(crate) fn validate_or_generate_app_id(
    requested: Option<String>,
) -> Result<String, crate::domain::FabricError> {
    match requested {
        Some(id) if !id.trim().is_empty() => {
            let trimmed = id.trim();
            if trimmed.len() > 120
                || trimmed.contains("..")
                || !trimmed
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
            {
                return Err(crate::domain::FabricError::BadRequest(
                    "CMS app_id must use ASCII letters, digits, '.', '_', or '-'".to_string(),
                ));
            }
            Ok(trimmed.to_string())
        }
        _ => Ok(format!("cms_{}", uuid::Uuid::new_v4().simple())),
    }
}
