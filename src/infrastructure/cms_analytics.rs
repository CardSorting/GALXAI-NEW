// [LAYER: INFRASTRUCTURE]
//! Zero-maintenance R2-backed visit & Link-in-Bio click analytics store.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::Utc;

use crate::domain::types::{
    normalize_share_channel, CmsSiteAnalytics, DailyVisitBucket, FabricError,
};
use crate::infrastructure::cms_coherence::CoherenceCoordinator;
use crate::plumbing::crypto::sha256_hex;
use crate::plumbing::sync::SharedState;
use crate::storage::R2ObjectStore;

const MAX_TRACKED_VISITOR_HASHES: usize = 10_000;
const MAX_DAILY_BUCKETS: usize = 30;
const MAX_REFERRER_KEYS: usize = 100;
const MAX_PAGE_VIEW_KEYS: usize = 500;
const MAX_LINK_CLICK_KEYS: usize = 500;

#[derive(Clone)]
pub(crate) struct CmsAnalyticsStore {
    r2: R2ObjectStore,
    coordinator: Option<CoherenceCoordinator>,
    cache: SharedState<HashMap<String, CmsSiteAnalytics>>,
    site_locks: SharedState<HashMap<String, Arc<Mutex<()>>>>,
}

impl CmsAnalyticsStore {
    pub(crate) fn with_coordinator(
        r2: R2ObjectStore,
        coordinator: Option<CoherenceCoordinator>,
    ) -> Self {
        Self {
            r2,
            coordinator,
            cache: SharedState::default(),
            site_locks: SharedState::default(),
        }
    }

    fn site_lock(&self, slug: &str) -> Arc<Mutex<()>> {
        self.site_locks
            .write()
            .entry(slug.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }

    fn r2_key(slug: &str) -> String {
        format!("cms/analytics/{slug}.json")
    }

    fn coord_key(slug: &str) -> String {
        format!("galxai:cms_analytics:{slug}")
    }

    fn validate_loaded(
        expected_tenant_id: Option<&str>,
        app_id: &str,
        slug: &str,
        parsed: CmsSiteAnalytics,
    ) -> Result<CmsSiteAnalytics, FabricError> {
        if let (Some(exp), Some(actual)) = (expected_tenant_id, parsed.tenant_id.as_deref()) {
            if exp != actual {
                return Err(FabricError::CrossTenantAccess {
                    expected: exp.to_string(),
                    actual: actual.to_string(),
                });
            }
        }
        if parsed.app_id == app_id {
            return Ok(parsed);
        }
        Ok(CmsSiteAnalytics::empty(app_id, slug))
    }

    pub(crate) fn load_for_tenant(
        &self,
        expected_tenant_id: Option<&str>,
        app_id: &str,
        slug: &str,
    ) -> Result<CmsSiteAnalytics, FabricError> {
        if let Some(ref coord) = self.coordinator {
            if let Some(bytes) = coord.get_bytes_sync(&Self::coord_key(slug))? {
                let parsed = serde_json::from_slice::<CmsSiteAnalytics>(&bytes).map_err(|e| {
                    FabricError::Internal(format!(
                        "corrupt CMS analytics coordinator state for '{slug}': {e}"
                    ))
                })?;
                let validated = Self::validate_loaded(expected_tenant_id, app_id, slug, parsed)?;
                if validated.total_visits > 0 || validated.app_id == app_id {
                    self.cache
                        .write()
                        .insert(slug.to_string(), validated.clone());
                }
                return Ok(validated);
            }
        }
        let key = Self::r2_key(slug);
        if self.r2.has_cloudflare()
            || self
                .cache
                .read()
                .get(slug)
                .is_none_or(|cached| cached.app_id != app_id)
        {
            match self.r2.get_bytes_fresh(&key) {
                Ok(bytes) => {
                    let parsed =
                        serde_json::from_slice::<CmsSiteAnalytics>(&bytes).map_err(|e| {
                            FabricError::Internal(format!(
                                "corrupt CMS analytics R2 state for '{slug}': {e}"
                            ))
                        })?;
                    let validated =
                        Self::validate_loaded(expected_tenant_id, app_id, slug, parsed)?;
                    self.cache
                        .write()
                        .insert(slug.to_string(), validated.clone());
                    return Ok(validated);
                }
                Err(FabricError::ArtifactNotFound(_)) => {}
                Err(e) => return Err(e),
            }
        }
        if let Some(existing) = self.cache.read().get(slug).filter(|c| c.app_id == app_id) {
            return Self::validate_loaded(expected_tenant_id, app_id, slug, existing.clone());
        }
        let mut empty = CmsSiteAnalytics::empty(app_id, slug);
        empty.tenant_id = expected_tenant_id.map(ToString::to_string);
        Ok(empty)
    }

    fn persist(&self, record: &CmsSiteAnalytics) -> Result<(), FabricError> {
        let json_bytes = serde_json::to_vec(record)
            .map_err(|e| FabricError::BadRequest(format!("analytics serialization failed: {e}")))?;
        if let Some(ref coord) = self.coordinator {
            coord.set_bytes_sync(
                &Self::coord_key(&record.slug),
                &json_bytes,
                "galxai:cms_analytics:invalidate",
                record.slug.as_bytes(),
            )?;
        }
        self.r2
            .put_bytes_coherent(&Self::r2_key(&record.slug), json_bytes)?;
        self.cache
            .write()
            .insert(record.slug.clone(), record.clone());
        Ok(())
    }

    fn touch_daily_bucket(record: &mut CmsSiteAnalytics, date: &str, visits: u64, clicks: u64) {
        if let Some(bucket) = record.daily_visits.iter_mut().find(|b| b.date == date) {
            bucket.visits += visits;
            bucket.clicks += clicks;
        } else {
            record.daily_visits.push(DailyVisitBucket {
                date: date.to_string(),
                visits,
                clicks,
            });
            if record.daily_visits.len() > MAX_DAILY_BUCKETS {
                let excess = record.daily_visits.len() - MAX_DAILY_BUCKETS;
                record.daily_visits.drain(0..excess);
            }
        }
    }

    fn track_unique_visitor(record: &mut CmsSiteAnalytics, slug: &str, fingerprint: &str) {
        let clean = fingerprint.trim();
        let seed = if clean.is_empty() { "anonymous" } else { clean };
        let hash = sha256_hex(format!("{slug}:{seed}").as_bytes());
        if !record.visitor_hashes.iter().any(|h| h == &hash) {
            record.unique_visitors += 1;
            record.visitor_hashes.push(hash);
            if record.visitor_hashes.len() > MAX_TRACKED_VISITOR_HASHES {
                let excess = record.visitor_hashes.len() - MAX_TRACKED_VISITOR_HASHES;
                record.visitor_hashes.drain(0..excess);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_visit(
        &self,
        tenant_id: &str,
        app_id: &str,
        slug: &str,
        page_slug: &str,
        visitor_fingerprint: &str,
        referrer: Option<&str>,
        channel: Option<&str>,
    ) -> Result<(), FabricError> {
        let mtx = self.site_lock(slug);
        let _guard = mtx
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _peer = CoherenceCoordinator::acquire_distributed_lock(
            self.coordinator.as_ref(),
            &self.r2,
            &format!("galxai:cms_analytics:lock:{slug}"),
            &format!("cms/analytics/{slug}.lease.json"),
            &format!("cms/analytics/{slug}.lock"),
            5_000,
        )?;
        let mut record = self.load_for_tenant(Some(tenant_id), app_id, slug)?;
        record.tenant_id = Some(tenant_id.to_string());
        record.app_id = app_id.to_string();
        record.total_visits += 1;
        let page_key: String = page_slug
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(128)
            .collect();
        let page_key = if page_key.is_empty() {
            "home".to_string()
        } else {
            page_key
        };
        if page_key == "bio" {
            record.bio_visits += 1;
        }
        if record.page_views.contains_key(&page_key) || record.page_views.len() < MAX_PAGE_VIEW_KEYS
        {
            *record.page_views.entry(page_key).or_insert(0) += 1;
        } else {
            *record.page_views.entry("other".to_string()).or_insert(0) += 1;
        }

        let ref_key = normalize_referrer_host(referrer);
        if record.referrer_counts.contains_key(&ref_key)
            || record.referrer_counts.len() < MAX_REFERRER_KEYS
        {
            *record.referrer_counts.entry(ref_key).or_insert(0) += 1;
        } else {
            *record
                .referrer_counts
                .entry("other".to_string())
                .or_insert(0) += 1;
        }
        let chan_key = normalize_share_channel(channel).to_string();
        *record.channel_counts.entry(chan_key).or_insert(0) += 1;

        Self::track_unique_visitor(&mut record, slug, visitor_fingerprint);
        let today = Utc::now().format("%Y-%m-%d").to_string();
        Self::touch_daily_bucket(&mut record, &today, 1, 0);
        record.updated_at = Utc::now();
        self.persist(&record)
    }

    pub(crate) fn record_click(
        &self,
        tenant_id: &str,
        app_id: &str,
        slug: &str,
        link_id: &str,
        visitor_fingerprint: &str,
        channel: Option<&str>,
    ) -> Result<(), FabricError> {
        let mtx = self.site_lock(slug);
        let _guard = mtx
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _peer = CoherenceCoordinator::acquire_distributed_lock(
            self.coordinator.as_ref(),
            &self.r2,
            &format!("galxai:cms_analytics:lock:{slug}"),
            &format!("cms/analytics/{slug}.lease.json"),
            &format!("cms/analytics/{slug}.lock"),
            5_000,
        )?;
        let mut record = self.load_for_tenant(Some(tenant_id), app_id, slug)?;
        record.tenant_id = Some(tenant_id.to_string());
        record.app_id = app_id.to_string();
        record.total_link_clicks += 1;
        if record.link_clicks.contains_key(link_id)
            || record.link_clicks.len() < MAX_LINK_CLICK_KEYS
        {
            *record.link_clicks.entry(link_id.to_string()).or_insert(0) += 1;
        } else {
            *record.link_clicks.entry("other".to_string()).or_insert(0) += 1;
        }
        let chan_key = normalize_share_channel(channel).to_string();
        *record.channel_counts.entry(chan_key).or_insert(0) += 1;

        Self::track_unique_visitor(&mut record, slug, visitor_fingerprint);
        let today = Utc::now().format("%Y-%m-%d").to_string();
        Self::touch_daily_bucket(&mut record, &today, 0, 1);
        record.updated_at = Utc::now();
        self.persist(&record)
    }

    pub(crate) fn delete_site_verified(
        &self,
        tenant_id: &str,
        app_id: &str,
        published_slug: Option<&str>,
    ) {
        let Some(slug) = published_slug.filter(|s| !s.trim().is_empty()) else {
            return;
        };
        let mtx = self.site_lock(slug);
        let _guard = mtx
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Ok(existing) = self.load_for_tenant(Some(tenant_id), app_id, slug) {
            if existing.app_id != app_id {
                return;
            }
        } else {
            return;
        }
        self.cache.write().remove(slug);
        let _ = self.r2.delete_bytes(&Self::r2_key(slug));
        if let Some(ref coord) = self.coordinator {
            let coord_slug = Self::coord_key(slug);
            let _ = coord.del_and_publish_sync(
                &[coord_slug.as_str()],
                "galxai:cms_analytics:invalidate",
                slug.as_bytes(),
            );
        }
    }
}

fn normalize_referrer_host(raw: Option<&str>) -> String {
    let Some(r) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return "direct".to_string();
    };
    let without_scheme = r
        .strip_prefix("https://")
        .or_else(|| r.strip_prefix("http://"))
        .unwrap_or(r);
    let host = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if host.is_empty() {
        "direct".to_string()
    } else {
        host
    }
}
