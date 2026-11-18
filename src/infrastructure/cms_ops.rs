// [LAYER: INFRASTRUCTURE]
//! R2-backed multi-tenant Auth, RBAC, and Commission 16 Operations store with
//! Cloudflare Durable Object / R2 conditional ETag distributed coherence,
//! shared-disk freshness checks, and copy-on-write `Arc<OpsSiteState>` read caching.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    authorize_staff, normalize_reason, ActivityEvent, AuditOutcome, AuditRecord, CmsPermission,
    CmsProduct, CmsPromotion, CmsSupplier, CmsWarehouse, FabricError, InventoryLevel,
    InventoryMovement, MovementKind, OpsSiteState, PortalSession, PortalUser,
    ProductLifecycleStatus, PromotionKind, UserStatus,
};
use crate::infrastructure::cf_coordination::CloudflareCoordinationClient;
use crate::infrastructure::cloudflare::CloudflareD1Client;
use crate::infrastructure::cloudflare_email::CloudflareEmailClient;
use crate::infrastructure::cms_coherence::{CoherenceCoordinator, DistributedLeaseGuard};
use crate::infrastructure::distributed::RedisBus;
use crate::plumbing::crypto::{constant_time_eq, sha256_hex};
use crate::plumbing::sync::SharedState;
use crate::storage::R2ObjectStore;

pub(crate) const MAX_AUDIT_RECORDS: usize = 500;
pub(crate) const MAX_ACTIVITIES: usize = 300;
pub(crate) const MAX_MOVEMENTS: usize = 500;
pub(crate) const MAX_CLOSED_RESERVATIONS: usize = 500;
const CMS_OPS_INVALIDATE_CHANNEL: &str = "galxai:cms_ops:invalidate";

#[derive(Clone)]
pub(crate) struct CachedSiteEntry {
    pub(crate) state: Arc<OpsSiteState>,
    pub(crate) disk_stamp: Option<(u128, u64)>,
}

#[derive(Clone)]
pub struct CmsOpsStore {
    pub(crate) r2: R2ObjectStore,
    pub(crate) coordinator: Option<CoherenceCoordinator>,
    pub(crate) email_client: Option<Arc<CloudflareEmailClient>>,
    pub(crate) d1_client: Option<Arc<CloudflareD1Client>>,
    pub(crate) states: SharedState<HashMap<String, CachedSiteEntry>>,
    pub(crate) site_locks: SharedState<HashMap<String, Arc<Mutex<()>>>>,
}

impl CmsOpsStore {
    pub fn new(r2: R2ObjectStore) -> Self {
        Self {
            r2,
            coordinator: None,
            email_client: None,
            d1_client: None,
            states: SharedState::default(),
            site_locks: SharedState::default(),
        }
    }

    /// Creates a `CmsOpsStore` backed by Cloudflare Durable Object (`CmsCoordinationDO` SQLite)
    /// leases, versioned CAS, and change-cursor invalidation (zero Redis).
    pub fn with_cloudflare_do(
        r2: R2ObjectStore,
        do_client: Arc<CloudflareCoordinationClient>,
    ) -> Self {
        Self {
            r2,
            coordinator: Some(CoherenceCoordinator::CloudflareDo(do_client)),
            email_client: None,
            d1_client: None,
            states: SharedState::default(),
            site_locks: SharedState::default(),
        }
    }

    /// Creates a `CmsOpsStore` backed by self-hosted Redis (`--redis-url` non-Cloudflare mode).
    pub fn with_redis(r2: R2ObjectStore, redis: Arc<RedisBus>) -> Self {
        Self {
            r2,
            coordinator: Some(CoherenceCoordinator::Redis(redis)),
            email_client: None,
            d1_client: None,
            states: SharedState::default(),
            site_locks: SharedState::default(),
        }
    }

    pub fn with_email_client(mut self, client: Arc<CloudflareEmailClient>) -> Self {
        self.email_client = Some(client);
        self
    }

    pub fn with_d1_mirror(mut self, client: Arc<CloudflareD1Client>) -> Self {
        self.d1_client = Some(client);
        self
    }

    pub(crate) fn state_key(slug: &str) -> String {
        format!("cms/ops/{slug}/state.json")
    }

    fn disk_lock_key(slug: &str) -> String {
        format!("cms/ops/{slug}/state.lock")
    }

    fn r2_lease_key(slug: &str) -> String {
        format!("cms/ops/{slug}/lease.json")
    }

    pub(crate) fn redis_state_key(slug: &str) -> String {
        format!("galxai:cms_ops:state:{slug}")
    }

    pub(crate) fn redis_ver_key(slug: &str) -> String {
        format!("galxai:cms_ops:ver:{slug}")
    }

    fn redis_lock_key(slug: &str) -> String {
        format!("galxai:cms_ops:lock:{slug}")
    }

    pub(crate) fn site_lock(&self, site_key: &str) -> Arc<Mutex<()>> {
        let mut guard = self.site_locks.write();
        guard
            .entry(site_key.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }

    /// Acquires cross-replica Cloudflare DO / R2 / Redis + shared-disk locks (held inside `site_lock`).
    pub(crate) fn lock_distributed_peers(
        &self,
        slug: &str,
    ) -> Result<DistributedLeaseGuard, FabricError> {
        CoherenceCoordinator::acquire_distributed_lock(
            self.coordinator.as_ref(),
            &self.r2,
            &Self::redis_lock_key(slug),
            &Self::r2_lease_key(slug),
            &Self::disk_lock_key(slug),
            10_000,
        )
    }

    /// Serializes site mutations across both in-process tasks and remote worker replicas.
    pub(crate) fn with_distributed_site_lock<F, T>(
        &self,
        slug: &str,
        f: F,
    ) -> Result<T, FabricError>
    where
        F: FnOnce() -> Result<T, FabricError>,
    {
        let local_lock = self.site_lock(slug);
        let _local_guard = local_lock
            .lock()
            .map_err(|p| FabricError::Internal(format!("ops lock poisoned: {p}")))?;
        let _peer_guard = self.lock_distributed_peers(slug)?;
        f()
    }

    fn normalize_loaded_state(
        &self,
        slug: &str,
        app_id: &str,
        mut parsed: OpsSiteState,
    ) -> OpsSiteState {
        if parsed.slug.is_empty() {
            parsed.slug = slug.to_string();
        }
        if parsed.app_id.is_empty() && !app_id.is_empty() {
            parsed.app_id = app_id.to_string();
        }
        if !parsed.seeded_defaults {
            Self::seed_site_defaults(&mut parsed);
        }
        parsed
    }

    fn try_load_from_backing_or_default(
        &self,
        slug: &str,
        app_id: &str,
    ) -> Result<(OpsSiteState, Option<(u128, u64)>), FabricError> {
        if let Some(ref coord) = self.coordinator {
            if let Some(bytes) = coord.get_bytes_sync(&Self::redis_state_key(slug))? {
                let parsed = serde_json::from_slice::<OpsSiteState>(&bytes).map_err(|e| {
                    FabricError::Internal(format!(
                        "corrupt CMS ops coordinator state for '{slug}': {e}"
                    ))
                })?;
                let norm = self.normalize_loaded_state(slug, app_id, parsed);
                return Ok((norm, self.r2.disk_version_token(&Self::state_key(slug))));
            }
        }
        let key = Self::state_key(slug);
        match self.r2.get_bytes_fresh(&key) {
            Ok(bytes) => {
                let parsed = serde_json::from_slice::<OpsSiteState>(&bytes).map_err(|e| {
                    FabricError::Internal(format!("corrupt CMS ops R2 state for '{slug}': {e}"))
                })?;
                let mut norm = self.normalize_loaded_state(slug, app_id, parsed);
                if let Some(ref coord) = self.coordinator {
                    norm.state_version = coord
                        .get_ver_sync(&Self::redis_state_key(slug), &Self::redis_ver_key(slug))
                        .unwrap_or(0);
                }
                return Ok((norm, self.r2.disk_version_token(&key)));
            }
            Err(FabricError::ArtifactNotFound(_)) => {}
            Err(e) => return Err(e),
        }
        let mut fresh = OpsSiteState {
            slug: slug.to_string(),
            app_id: app_id.to_string(),
            state_version: 0,
            ..OpsSiteState::default()
        };
        Self::seed_site_defaults(&mut fresh);
        Ok((fresh, self.r2.disk_version_token(&key)))
    }

    /// Lock-free O(1) warm read path via CoW `Arc<OpsSiteState>` when backing version matches,
    /// with automatic reload whenever Cloudflare DO / R2 ETag / Redis / shared disk advances.
    pub(crate) fn load_for_read(
        &self,
        slug: &str,
        app_id: &str,
    ) -> Result<Arc<OpsSiteState>, FabricError> {
        let key = Self::state_key(slug);
        let cached = self.states.read().get(slug).cloned();
        if let Some(ref coord) = self.coordinator {
            let rv = coord
                .get_ver_sync(&Self::redis_state_key(slug), &Self::redis_ver_key(slug))
                .ok();
            if let (Some(entry), Some(ver)) = (cached.as_ref(), rv) {
                if ver > 0 && entry.state.state_version == ver {
                    return Ok(Arc::clone(&entry.state));
                }
            }
        } else if !self.r2.has_cloudflare() {
            if let Some(entry) = cached {
                let current_stamp = self.r2.disk_version_token(&key);
                if current_stamp == entry.disk_stamp {
                    return Ok(Arc::clone(&entry.state));
                }
            }
        }

        let lock = self.site_lock(slug);
        let _guard = lock
            .lock()
            .map_err(|p| FabricError::Internal(format!("ops lock poisoned: {p}")))?;
        let (loaded, disk_stamp) = self.try_load_from_backing_or_default(slug, app_id)?;
        let arc = Arc::new(loaded);
        self.states.write().insert(
            slug.to_string(),
            CachedSiteEntry {
                state: Arc::clone(&arc),
                disk_stamp,
            },
        );
        Ok(arc)
    }

    /// Loads the latest committed state from Cloudflare DO / R2 / Redis / shared disk.
    /// Must be invoked inside `with_distributed_site_lock(slug, ...)`. Fails closed on corrupt JSON.
    pub(crate) fn load_for_write(
        &self,
        slug: &str,
        app_id: &str,
    ) -> Result<OpsSiteState, FabricError> {
        let key = Self::state_key(slug);
        if let Some(ref coord) = self.coordinator {
            if let Some(bytes) = coord.get_bytes_sync(&Self::redis_state_key(slug))? {
                let parsed = serde_json::from_slice::<OpsSiteState>(&bytes).map_err(|e| {
                    FabricError::Internal(format!(
                        "corrupt CMS ops coordinator state for '{slug}': {e}"
                    ))
                })?;
                return Ok(self.normalize_loaded_state(slug, app_id, parsed));
            }
        }
        if self.coordinator.is_none() && !self.r2.has_cloudflare() {
            let cached = self.states.read().get(slug).cloned();
            let disk_stamp = self.r2.disk_version_token(&key);
            if let Some(entry) = cached {
                if disk_stamp == entry.disk_stamp {
                    return Ok((*entry.state).clone());
                }
            }
        }
        let (loaded, _) = self.try_load_from_backing_or_default(slug, app_id)?;
        Ok(loaded)
    }

    pub(crate) fn save_state(
        &self,
        slug: &str,
        mut state: OpsSiteState,
    ) -> Result<(), FabricError> {
        let expected_ver = state.state_version;
        state.state_version = expected_ver.saturating_add(1).max(1);
        let bytes = serde_json::to_vec(&state).map_err(|e| {
            FabricError::Internal(format!("failed to serialize cms ops state: {e}"))
        })?;
        let key = Self::state_key(slug);
        if let Some(ref coord) = self.coordinator {
            let committed = coord.cas_publish_state_sync(
                &Self::redis_state_key(slug),
                &Self::redis_ver_key(slug),
                expected_ver,
                state.state_version,
                &bytes,
                CMS_OPS_INVALIDATE_CHANNEL,
                format!("{slug}:{}", state.state_version).as_bytes(),
            )?;
            if !committed {
                self.states.write().remove(slug);
                return Err(FabricError::Conflict(format!(
                    "stale ops state_version {expected_ver} for site '{slug}' during CAS commit"
                )));
            }
            self.r2.put_bytes_coherent(&key, bytes)?;
        } else if self.r2.has_cloudflare() {
            let expected_etag = (expected_ver > 0)
                .then(|| self.r2.cached_cf_etag(&key))
                .flatten();
            if expected_ver > 0 && expected_etag.is_none() {
                self.states.write().remove(slug);
                return Err(FabricError::Conflict(format!(
                    "missing Cloudflare R2 ETag precondition for site '{slug}' at version {expected_ver}"
                )));
            }
            match self.r2.put_bytes_cas(&key, bytes, expected_etag.as_deref()) {
                Ok(_) => {}
                Err(err @ FabricError::Conflict(_)) => {
                    self.states.write().remove(slug);
                    return Err(err);
                }
                Err(err) => return Err(err),
            }
        } else {
            self.r2.put_bytes_coherent(&key, bytes)?;
        }
        let disk_stamp = self.r2.disk_version_token(&key);
        self.states.write().insert(
            slug.to_string(),
            CachedSiteEntry {
                state: Arc::new(state),
                disk_stamp,
            },
        );
        Ok(())
    }

    pub(crate) fn delete_site_state_impl(&self, site_key: &str) {
        let _ = self.with_distributed_site_lock(site_key, || {
            self.states.write().remove(site_key);
            self.r2.delete_bytes(&Self::state_key(site_key));
            if let Some(ref coord) = self.coordinator {
                let _ = coord.del_and_publish_sync(
                    &[
                        &Self::redis_state_key(site_key),
                        &Self::redis_ver_key(site_key),
                    ],
                    CMS_OPS_INVALIDATE_CHANNEL,
                    format!("{site_key}:deleted").as_bytes(),
                );
            }
            Ok(())
        });
        let mut locks = self.site_locks.write();
        if locks
            .get(site_key)
            .is_some_and(|arc| Arc::strong_count(arc) <= 2)
        {
            locks.remove(site_key);
        }
    }

    /// Starts the cross-replica cache invalidation subscriber (`CmsCoordinationDO` change-cursor
    /// poll in Cloudflare production or Redis `PSUBSCRIBE` in self-hosted mode).
    pub fn spawn_coherence_subscriber(&self) -> Option<tokio::task::JoinHandle<()>> {
        let coord = self.coordinator.as_ref()?;
        let store_redis = self.clone();
        let store_do = self.clone();
        Some(coord.spawn_invalidation_listener(
            "galxai:cms_ops:invalidate*",
            move |payload| {
                if let Ok(msg) = std::str::from_utf8(payload) {
                    if let Some((site_key, ver_str)) = msg.rsplit_once(':') {
                        let mut guard = store_redis.states.write();
                        if ver_str == "deleted" {
                            guard.remove(site_key);
                        } else if let Ok(remote_ver) = ver_str.parse::<u64>() {
                            if guard
                                .get(site_key)
                                .is_some_and(|entry| entry.state.state_version < remote_ver)
                            {
                                guard.remove(site_key);
                            }
                        }
                    }
                }
            },
            move |ev| {
                if let Some(site_key) = ev.state_key.strip_prefix("galxai:cms_ops:state:") {
                    let mut guard = store_do.states.write();
                    if ev.deleted != 0
                        || guard
                            .get(site_key)
                            .is_some_and(|entry| entry.state.state_version < ev.version)
                    {
                        guard.remove(site_key);
                    }
                }
            },
        ))
    }

    fn seed_site_defaults(state: &mut OpsSiteState) {
        let now = Utc::now();
        if state.policy_version.is_empty() {
            state.policy_version = "c17.v1".to_string();
        }
        if state.warehouses.is_empty() {
            state.warehouses.push(CmsWarehouse {
                warehouse_id: "wh_primary".to_string(),
                code: "WH-01".to_string(),
                name: "Primary Fulfillment Center".to_string(),
                location: "US-West Edge Hub".to_string(),
                created_at: now,
            });
            state.warehouses.push(CmsWarehouse {
                warehouse_id: "wh_east".to_string(),
                code: "WH-02".to_string(),
                name: "East Edge Fulfillment".to_string(),
                location: "US-East Edge Hub".to_string(),
                created_at: now,
            });
        }
        if state.promotions.is_empty() {
            state.promotions.push(CmsPromotion {
                promo_id: "promo_welcome10".to_string(),
                code: "WELCOME10".to_string(),
                kind: PromotionKind::PercentBps,
                value: 1000,
                min_order_cents: 1000,
                max_discount_cents: Some(50_000),
                active: true,
                expires_at: None,
                usage_limit: None,
                used_count: 0,
                created_at: now,
            });
        }
        if state.suppliers.is_empty() {
            state.suppliers.push(CmsSupplier {
                supplier_id: "sup_zenith".to_string(),
                name: "Zenith Supply Partners".to_string(),
                contact_email: "supply@zenith.example".to_string(),
                lead_time_days: 3,
                created_at: now,
            });
        }
        if state.products.is_empty() {
            let p1 = CmsProduct {
                product_id: "prod_core_pro".to_string(),
                sku: "ZN-PRO-01".to_string(),
                title: "Pro Workspace License".to_string(),
                category: "Subscriptions".to_string(),
                price_cents: 4900,
                currency: "USD".to_string(),
                active: true,
                status: ProductLifecycleStatus::Active,
                variants: Vec::new(),
                supplier_id: Some("sup_zenith".to_string()),
                created_at: now,
                slug: "pro-workspace-license".to_string(),
                published_at: Some(now),
                ..Default::default()
            };
            let p2 = CmsProduct {
                product_id: "prod_hardware_key".to_string(),
                sku: "ZN-KEY-02".to_string(),
                title: "NFC Titanium Pass".to_string(),
                category: "Hardware".to_string(),
                price_cents: 7900,
                currency: "USD".to_string(),
                active: true,
                status: ProductLifecycleStatus::Active,
                variants: Vec::new(),
                supplier_id: Some("sup_zenith".to_string()),
                created_at: now,
                slug: "nfc-titanium-pass".to_string(),
                published_at: Some(now),
                ..Default::default()
            };
            for (prod, qty) in [(p1, 50), (p2, 25)] {
                let prod_id = prod.product_id.clone();
                state
                    .slug_registry
                    .push(crate::domain::types::SlugHistoryEntry {
                        slug: prod.slug.clone(),
                        storefront_id: "default".to_string(),
                        product_id: prod_id.clone(),
                        is_canonical: true,
                        created_at: now,
                        retired_at: None,
                    });
                state.product_projections.search_index.push(
                    crate::domain::types::SearchProjectionDoc {
                        product_id: prod_id.clone(),
                        slug: prod.slug.clone(),
                        title: prod.title.clone(),
                        category: prod.category.clone(),
                        price_cents: prod.price_cents,
                        currency: prod.currency.clone(),
                        publish_state: prod.publish_state,
                        storefront_visibility: prod.storefront_visibility.clone(),
                        available_qty: qty,
                        source_version: prod.version,
                        updated_at: now,
                    },
                );
                state.products.push(prod);
                state.inventory.push(InventoryLevel {
                    product_id: prod_id.clone(),
                    warehouse_id: "wh_primary".to_string(),
                    on_hand: qty,
                    reserved: 0,
                    committed: 0,
                    damaged: 0,
                    quarantined: 0,
                    in_transit: 0,
                    updated_at: now,
                });
                Self::push_movement(
                    state,
                    &prod_id,
                    "wh_primary",
                    MovementKind::Restock,
                    qty,
                    None,
                    "Initial catalog stock".to_string(),
                    "system",
                );
            }
        }
        state.seeded_defaults = true;
    }

    pub(crate) fn prepend_capped<T>(list: &mut Vec<T>, item: T, cap: usize) {
        list.insert(0, item);
        if list.len() > cap {
            list.truncate(cap);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn push_movement(
        state: &mut OpsSiteState,
        product_id: &str,
        warehouse_id: &str,
        kind: MovementKind,
        delta: i64,
        reference_id: Option<String>,
        reason: String,
        actor_user_id: &str,
    ) {
        Self::prepend_capped(
            &mut state.movements,
            InventoryMovement {
                movement_id: format!("mov_{}", Uuid::new_v4().simple()),
                product_id: product_id.to_string(),
                warehouse_id: warehouse_id.to_string(),
                kind,
                delta,
                reference_id,
                reason,
                actor_user_id: actor_user_id.to_string(),
                created_at: Utc::now(),
            },
            MAX_MOVEMENTS,
        );
    }

    pub(crate) fn push_activity(
        state: &mut OpsSiteState,
        entity_type: &str,
        entity_id: &str,
        summary: String,
        actor_user_id: Option<&str>,
    ) {
        Self::prepend_capped(
            &mut state.activities,
            ActivityEvent {
                event_id: format!("act_{}", Uuid::new_v4().simple()),
                entity_type: entity_type.to_string(),
                entity_id: entity_id.to_string(),
                summary,
                actor_user_id: actor_user_id.map(ToString::to_string),
                created_at: Utc::now(),
            },
            MAX_ACTIVITIES,
        );
    }

    pub(crate) fn push_audit(
        state: &mut OpsSiteState,
        actor: Option<&PortalUser>,
        action: &str,
        target_type: &str,
        target_id: Option<&str>,
        outcome: AuditOutcome,
        reason: Option<String>,
    ) {
        Self::prepend_capped(
            &mut state.audit_logs,
            AuditRecord {
                event_id: format!("aud_{}", Uuid::new_v4().simple()),
                actor_user_id: actor.map(|u| u.user_id.clone()),
                actor_email: actor.map(|u| u.email.clone()),
                actor_role: actor.map(|u| u.role),
                action: action.to_string(),
                target_type: target_type.to_string(),
                target_id: target_id.map(ToString::to_string),
                outcome,
                reason,
                created_at: Utc::now(),
            },
            MAX_AUDIT_RECORDS,
        );
    }

    pub(crate) fn resolve_session<'a>(
        state: &'a OpsSiteState,
        token: &str,
    ) -> Result<(&'a PortalSession, PortalUser), FabricError> {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return Err(FabricError::Unauthorized);
        }
        let token_hash = sha256_hex(trimmed.as_bytes());
        let now = Utc::now();
        let sess = state
            .sessions
            .iter()
            .find(|s| {
                !s.revoked
                    && s.expires_at > now
                    && constant_time_eq(s.token_hash.as_bytes(), token_hash.as_bytes())
            })
            .ok_or(FabricError::Unauthorized)?;
        let user = state
            .users
            .iter()
            .find(|u| u.user_id == sess.user_id)
            .cloned()
            .ok_or(FabricError::Unauthorized)?;
        if user.status != UserStatus::Active {
            return Err(FabricError::Forbidden("account is suspended".to_string()));
        }
        if sess.account_kind != user.account_kind || sess.role != user.role {
            return Err(FabricError::Unauthorized);
        }
        Ok((sess, user))
    }

    pub(crate) fn resolve_session_user(
        state: &OpsSiteState,
        token: &str,
    ) -> Result<PortalUser, FabricError> {
        Self::resolve_session(state, token).map(|(_, user)| user)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn authorize_and_audit(
        &self,
        slug: &str,
        state: &mut OpsSiteState,
        token: &str,
        action: &str,
        target_type: &str,
        target_id: Option<&str>,
        perm: CmsPermission,
    ) -> Result<PortalUser, FabricError> {
        let user = Self::resolve_session_user(state, token)?;
        if let Err(err) = authorize_staff(&user, perm) {
            Self::push_audit(
                state,
                Some(&user),
                action,
                target_type,
                target_id,
                AuditOutcome::Denied,
                Some(err.to_string()),
            );
            let _ = self.save_state(slug, state.clone());
            return Err(err);
        }
        Ok(user)
    }

    pub(crate) fn bounded_text(
        raw: &str,
        field: &str,
        max_len: usize,
    ) -> Result<String, FabricError> {
        normalize_reason(raw, field, max_len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::types::CmsRole;

    fn mk_user(id: &str, role: CmsRole) -> PortalUser {
        PortalUser {
            user_id: id.into(),
            email: format!("{id}@example.com"),
            display_name: id.into(),
            account_kind: role.account_kind(),
            role,
            status: UserStatus::Active,
            team: None,
            customer_id: (!role.is_staff()).then(|| id.into()),
            created_at: Utc::now(),
            last_login_at: None,
        }
    }

    #[test]
    fn lockout_and_staff_session_survival_under_saturation() {
        let mut s = OpsSiteState::default();
        for _ in 0..5 {
            CmsOpsStore::record_login_failure(&mut s, "victim@example.com");
        }
        assert!(s.login_failures["victim@example.com"]
            .locked_until
            .is_some());
        for i in 0..1050 {
            CmsOpsStore::record_login_failure(&mut s, &format!("spray_{i}@example.com"));
        }
        assert!(s
            .login_failures
            .get("victim@example.com")
            .and_then(|v| v.locked_until)
            .is_some());

        let staff = mk_user("usr_staff", CmsRole::SiteOwner);
        CmsOpsStore::issue_session(&mut s, &staff);
        for i in 0..1050 {
            let cust = mk_user(&format!("cust_{i}"), CmsRole::CustomerStandard);
            CmsOpsStore::issue_session(&mut s, &cust);
        }
        assert!(s
            .sessions
            .iter()
            .any(|sess| sess.user_id == "usr_staff" && !sess.revoked));
    }
}
