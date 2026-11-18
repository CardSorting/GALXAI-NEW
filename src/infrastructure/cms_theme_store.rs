// [LAYER: INFRASTRUCTURE]
//! R2-persisted, multi-tenant isolated theme catalog, version registry, and
//! behavioral telemetry adapter implementing `ICmsThemeRegistry`.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::Utc;
use heav3ns_micro::parser::DeterministicSecretRedactor;
use serde::{Deserialize, Serialize};

use crate::domain::interfaces::{ICmsThemeRegistry, ThemeEventKind};
use crate::domain::types::{
    builtin_theme_catalog, filter_and_sort_marketplace_themes, migrate_theme_json,
    validate_theme_id, validate_theme_manifest, wcag_contrast_ratio_milli,
    CreateThemeReviewRequest, FabricError, ThemeBehaviorStats, ThemeCatalogQuery,
    ThemeCommunityDetail, ThemeCommunitySummary, ThemeManifest, ThemeReviewRecord, ThemeSemVer,
    ThemeVoteKind,
};
use crate::infrastructure::cms_coherence::CoherenceCoordinator;
use crate::infrastructure::cms_theme_community::ThemeCommunityState;
use crate::plumbing::sync::SharedState;
use crate::storage::R2ObjectStore;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct TenantThemeIndex {
    themes: Vec<ThemeVersionPointer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ThemeVersionPointer {
    theme_id: String,
    version: String,
}

#[derive(Clone)]
pub struct CmsThemeStore {
    r2: R2ObjectStore,
    coordinator: Option<CoherenceCoordinator>,
    builtin: Vec<ThemeManifest>,
    builtin_ids: HashSet<String>,
    tenant_themes: SharedState<HashMap<String, Vec<ThemeManifest>>>,
    builtin_telemetry: SharedState<BTreeMap<String, ThemeBehaviorStats>>,
    tenant_telemetry: SharedState<HashMap<String, BTreeMap<String, ThemeBehaviorStats>>>,
    community: ThemeCommunityState,
}

impl CmsThemeStore {
    pub fn new(r2: R2ObjectStore) -> Self {
        Self::build(r2, None)
    }

    pub fn with_coordinator(r2: R2ObjectStore, coordinator: Option<CoherenceCoordinator>) -> Self {
        Self::build(r2, coordinator)
    }

    fn build(r2: R2ObjectStore, coordinator: Option<CoherenceCoordinator>) -> Self {
        let builtin = builtin_theme_catalog();
        let builtin_ids = builtin.iter().map(|t| t.theme_id.clone()).collect();
        Self {
            r2,
            coordinator,
            builtin,
            builtin_ids,
            tenant_themes: SharedState::default(),
            builtin_telemetry: SharedState::default(),
            tenant_telemetry: SharedState::default(),
            community: ThemeCommunityState::default(),
        }
    }

    fn visible_theme_id_set(&self, viewer_tenant_id: Option<&str>) -> HashSet<String> {
        let mut set: HashSet<String> = self.builtin_ids.clone();
        if let Some(tid) = viewer_tenant_id.map(str::trim).filter(|s| !s.is_empty()) {
            for t in self.hydrate_tenant_themes(tid) {
                set.insert(t.theme_id);
            }
        }
        set
    }

    fn tenant_index_key(tenant_id: &str) -> String {
        format!("tenants/{tenant_id}/cms/themes/index.json")
    }

    fn tenant_theme_version_key(tenant_id: &str, theme_id: &str, version: &str) -> String {
        format!("tenants/{tenant_id}/cms/themes/{theme_id}/{version}.json")
    }

    fn builtin_telemetry_key() -> &'static str {
        "cms/themes/_telemetry/builtin.json"
    }

    fn tenant_telemetry_key(tenant_id: &str) -> String {
        format!("tenants/{tenant_id}/cms/theme_telemetry.json")
    }

    fn hydrate_tenant_themes(&self, tenant_id: &str) -> Vec<ThemeManifest> {
        if let Some(cached) = self.tenant_themes.read().get(tenant_id).cloned() {
            if self.coordinator.is_none() {
                return cached;
            }
        }
        let Ok(raw_idx) = self.r2.get_bytes(&Self::tenant_index_key(tenant_id)) else {
            return self
                .tenant_themes
                .read()
                .get(tenant_id)
                .cloned()
                .unwrap_or_default();
        };
        let Ok(index) = serde_json::from_slice::<TenantThemeIndex>(&raw_idx) else {
            // Fail closed on corrupt index JSON rather than silently wiping or leaking state.
            return vec![];
        };
        let mut loaded = Vec::new();
        for ptr in index.themes {
            let key = Self::tenant_theme_version_key(tenant_id, &ptr.theme_id, &ptr.version);
            if let Ok(raw_doc) = self.r2.get_bytes(&key) {
                if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&raw_doc) {
                    if let Ok((manifest, _)) = migrate_theme_json(val) {
                        if manifest.owner_tenant_id.as_deref() == Some(tenant_id) {
                            loaded.push(manifest);
                        }
                    }
                }
            }
        }
        self.tenant_themes
            .write()
            .insert(tenant_id.to_string(), loaded.clone());
        loaded
    }

    fn redact_manifest(mut manifest: ThemeManifest) -> ThemeManifest {
        manifest.name = DeterministicSecretRedactor::redact(&manifest.name);
        manifest.tagline = DeterministicSecretRedactor::redact(&manifest.tagline);
        manifest.description = DeterministicSecretRedactor::redact(&manifest.description);
        manifest.author = DeterministicSecretRedactor::redact(&manifest.author);
        manifest.marketplace.genre =
            DeterministicSecretRedactor::redact(&manifest.marketplace.genre);
        manifest.marketplace.professions = manifest
            .marketplace
            .professions
            .iter()
            .map(|p| DeterministicSecretRedactor::redact(p))
            .collect();
        manifest.marketplace.industry_verticals = manifest
            .marketplace
            .industry_verticals
            .iter()
            .map(|v| DeterministicSecretRedactor::redact(v))
            .collect();
        manifest.marketplace.use_cases = manifest
            .marketplace
            .use_cases
            .iter()
            .map(|u| DeterministicSecretRedactor::redact(u))
            .collect();
        for tpl in &mut manifest.templates {
            tpl.title = DeterministicSecretRedactor::redact(&tpl.title);
            tpl.badge = DeterministicSecretRedactor::redact(&tpl.badge);
            tpl.summary = DeterministicSecretRedactor::redact(&tpl.summary);
            tpl.body = tpl
                .body
                .iter()
                .map(|b| DeterministicSecretRedactor::redact(b))
                .collect();
        }
        manifest
    }

    fn latest_by_theme_id(list: Vec<ThemeManifest>) -> Vec<ThemeManifest> {
        let mut best: BTreeMap<String, (ThemeSemVer, ThemeManifest)> = BTreeMap::new();
        for item in list {
            let Ok(ver) = ThemeSemVer::parse(&item.version) else {
                continue;
            };
            match best.get(&item.theme_id) {
                Some((existing_ver, _)) if *existing_ver >= ver => {}
                _ => {
                    best.insert(item.theme_id.clone(), (ver, item));
                }
            }
        }
        best.into_values().map(|(_, m)| m).collect()
    }

    fn bump_stat(entry: &mut ThemeBehaviorStats, kind: ThemeEventKind) {
        match kind {
            ThemeEventKind::Preview => entry.previews = entry.previews.saturating_add(1),
            ThemeEventKind::Apply => entry.applies = entry.applies.saturating_add(1),
            ThemeEventKind::Rollback => entry.rollbacks = entry.rollbacks.saturating_add(1),
        }
    }
}

impl ICmsThemeRegistry for CmsThemeStore {
    fn list_themes(
        &self,
        viewer_tenant_id: Option<&str>,
        query: &ThemeCatalogQuery,
    ) -> Vec<ThemeManifest> {
        let mut combined = self.builtin.clone();
        if let Some(tid) = viewer_tenant_id.map(str::trim).filter(|s| !s.is_empty()) {
            combined.extend(self.hydrate_tenant_themes(tid));
        }
        let latest = Self::latest_by_theme_id(combined);
        let stats = self.get_behavior_stats(viewer_tenant_id);
        filter_and_sort_marketplace_themes(latest, query, &stats)
    }

    fn get_theme(
        &self,
        viewer_tenant_id: Option<&str>,
        theme_id: &str,
        version: Option<&str>,
    ) -> Result<ThemeManifest, FabricError> {
        validate_theme_id(theme_id)?;
        let versions = self.list_theme_versions(viewer_tenant_id, theme_id);
        if versions.is_empty() {
            return Err(FabricError::ArtifactNotFound(format!("theme '{theme_id}'")));
        }
        if let Some(req_ver) = version.map(str::trim).filter(|s| !s.is_empty()) {
            let target = ThemeSemVer::parse(req_ver)?;
            return versions
                .into_iter()
                .find(|m| ThemeSemVer::parse(&m.version).ok() == Some(target))
                .ok_or_else(|| {
                    FabricError::ArtifactNotFound(format!("theme '{theme_id}@{req_ver}'"))
                });
        }
        versions
            .into_iter()
            .max_by_key(|m| {
                ThemeSemVer::parse(&m.version).unwrap_or(ThemeSemVer {
                    major: 0,
                    minor: 0,
                    patch: 0,
                })
            })
            .ok_or_else(|| FabricError::ArtifactNotFound(format!("theme '{theme_id}'")))
    }

    fn list_theme_versions(
        &self,
        viewer_tenant_id: Option<&str>,
        theme_id: &str,
    ) -> Vec<ThemeManifest> {
        let mut versions: Vec<ThemeManifest> = self
            .builtin
            .iter()
            .filter(|t| t.theme_id == theme_id)
            .cloned()
            .collect();
        if let Some(tid) = viewer_tenant_id.map(str::trim).filter(|s| !s.is_empty()) {
            for t in self.hydrate_tenant_themes(tid) {
                if t.theme_id == theme_id {
                    versions.push(t);
                }
            }
        }
        versions.sort_by_key(|m| {
            ThemeSemVer::parse(&m.version).unwrap_or(ThemeSemVer {
                major: 0,
                minor: 0,
                patch: 0,
            })
        });
        versions
    }

    fn register_tenant_theme(
        &self,
        tenant_id: &str,
        mut manifest: ThemeManifest,
    ) -> Result<ThemeManifest, FabricError> {
        let tid = tenant_id.trim();
        if tid.is_empty() {
            return Err(FabricError::Unauthorized);
        }
        validate_theme_id(&manifest.theme_id)?;
        if self.builtin_ids.contains(&manifest.theme_id) {
            return Err(FabricError::BadRequest(format!(
                "cannot overwrite platform builtin theme '{}'",
                manifest.theme_id
            )));
        }
        let now = Utc::now();
        manifest.is_builtin = false;
        manifest.owner_tenant_id = Some(tid.to_string());
        manifest.updated_at = now;
        manifest = Self::redact_manifest(manifest);
        validate_theme_manifest(&manifest)?;
        if manifest.marketplace.contrast_ratio_milli == 0 {
            manifest.marketplace.contrast_ratio_milli =
                wcag_contrast_ratio_milli(&manifest.palette.text, &manifest.palette.bg)
                    .unwrap_or(4500);
        }

        let new_ver = ThemeSemVer::parse(&manifest.version)?;
        let mut existing = self.hydrate_tenant_themes(tid);
        if existing.iter().any(|t| {
            t.theme_id == manifest.theme_id && ThemeSemVer::parse(&t.version).ok() == Some(new_ver)
        }) {
            return Err(FabricError::BadRequest(format!(
                "theme '{}@{}' already exists for tenant '{tid}'",
                manifest.theme_id, manifest.version
            )));
        }

        let doc_bytes = serde_json::to_vec(&manifest).map_err(|e| {
            FabricError::Internal(format!("failed to serialize theme manifest: {e}"))
        })?;
        let key = Self::tenant_theme_version_key(tid, &manifest.theme_id, &manifest.version);
        self.r2.put_bytes(&key, doc_bytes);

        existing.push(manifest.clone());
        let index = TenantThemeIndex {
            themes: existing
                .iter()
                .map(|m| ThemeVersionPointer {
                    theme_id: m.theme_id.clone(),
                    version: m.version.clone(),
                })
                .collect(),
        };
        if let Ok(idx_bytes) = serde_json::to_vec(&index) {
            self.r2.put_bytes(&Self::tenant_index_key(tid), idx_bytes);
        }
        self.tenant_themes.write().insert(tid.to_string(), existing);
        Ok(manifest)
    }

    fn record_theme_event(
        &self,
        tenant_id: Option<&str>,
        theme_id: &str,
        kind: ThemeEventKind,
    ) -> Result<(), FabricError> {
        validate_theme_id(theme_id)?;
        if self.builtin_ids.contains(theme_id) {
            let mut guard = self.builtin_telemetry.write();
            if guard.is_empty() {
                if let Ok(bytes) = self.r2.get_bytes(Self::builtin_telemetry_key()) {
                    if let Ok(loaded) =
                        serde_json::from_slice::<BTreeMap<String, ThemeBehaviorStats>>(&bytes)
                    {
                        *guard = loaded;
                    }
                }
            }
            let entry = guard.entry(theme_id.to_string()).or_default();
            Self::bump_stat(entry, kind);
            if let Ok(bytes) = serde_json::to_vec(&*guard) {
                self.r2.put_bytes(Self::builtin_telemetry_key(), bytes);
            }
            return Ok(());
        }

        let Some(tid) = tenant_id.map(str::trim).filter(|s| !s.is_empty()) else {
            return Ok(());
        };
        let mut all_ten = self.tenant_telemetry.write();
        let ten_map = all_ten.entry(tid.to_string()).or_insert_with(|| {
            self.r2
                .get_bytes(&Self::tenant_telemetry_key(tid))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default()
        });
        let entry = ten_map.entry(theme_id.to_string()).or_default();
        Self::bump_stat(entry, kind);
        if let Ok(bytes) = serde_json::to_vec(ten_map) {
            self.r2.put_bytes(&Self::tenant_telemetry_key(tid), bytes);
        }
        Ok(())
    }

    fn get_behavior_stats(
        &self,
        viewer_tenant_id: Option<&str>,
    ) -> BTreeMap<String, ThemeBehaviorStats> {
        let mut out = {
            let mut guard = self.builtin_telemetry.write();
            if guard.is_empty() {
                if let Ok(bytes) = self.r2.get_bytes(Self::builtin_telemetry_key()) {
                    if let Ok(loaded) =
                        serde_json::from_slice::<BTreeMap<String, ThemeBehaviorStats>>(&bytes)
                    {
                        *guard = loaded;
                    }
                }
            }
            guard.clone()
        };
        if let Some(tid) = viewer_tenant_id.map(str::trim).filter(|s| !s.is_empty()) {
            let mut all_ten = self.tenant_telemetry.write();
            let ten_map = all_ten.entry(tid.to_string()).or_insert_with(|| {
                self.r2
                    .get_bytes(&Self::tenant_telemetry_key(tid))
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok())
                    .unwrap_or_default()
            });
            for (k, v) in ten_map.iter() {
                out.insert(k.clone(), *v);
            }
        }
        out
    }

    fn set_theme_vote(
        &self,
        tenant_id: &str,
        theme_id: &str,
        vote: ThemeVoteKind,
    ) -> Result<ThemeCommunitySummary, FabricError> {
        let tid = tenant_id.trim();
        if tid.is_empty() {
            return Err(FabricError::Unauthorized);
        }
        let _ = self.get_theme(Some(tid), theme_id, None)?;
        Ok(self
            .community
            .set_vote(&self.r2, self.coordinator.is_some(), tid, theme_id, vote))
    }

    fn set_theme_favorite(
        &self,
        tenant_id: &str,
        theme_id: &str,
        favorited: bool,
    ) -> Result<ThemeCommunitySummary, FabricError> {
        let tid = tenant_id.trim();
        if tid.is_empty() {
            return Err(FabricError::Unauthorized);
        }
        let _ = self.get_theme(Some(tid), theme_id, None)?;
        Ok(self.community.set_favorite(
            &self.r2,
            self.coordinator.is_some(),
            tid,
            theme_id,
            favorited,
        ))
    }

    fn list_favorite_theme_ids(&self, tenant_id: &str) -> Result<Vec<String>, FabricError> {
        let tid = tenant_id.trim();
        if tid.is_empty() {
            return Err(FabricError::Unauthorized);
        }
        let visible = self.visible_theme_id_set(Some(tid));
        Ok(self.community.list_favorite_theme_ids(
            &self.r2,
            self.coordinator.is_some(),
            tid,
            &visible,
        ))
    }

    fn add_theme_review(
        &self,
        tenant_id: &str,
        theme_id: &str,
        author_role: &str,
        req: CreateThemeReviewRequest,
    ) -> Result<ThemeReviewRecord, FabricError> {
        let tid = tenant_id.trim();
        if tid.is_empty() {
            return Err(FabricError::Unauthorized);
        }
        let _ = self.get_theme(Some(tid), theme_id, None)?;
        self.community.add_review(
            &self.r2,
            self.coordinator.is_some(),
            tid,
            theme_id,
            author_role,
            req,
        )
    }

    fn mark_comment_helpful(
        &self,
        tenant_id: &str,
        theme_id: &str,
        comment_id: &str,
    ) -> Result<ThemeReviewRecord, FabricError> {
        let tid = tenant_id.trim();
        if tid.is_empty() {
            return Err(FabricError::Unauthorized);
        }
        let _ = self.get_theme(Some(tid), theme_id, None)?;
        self.community.toggle_helpful(
            &self.r2,
            self.coordinator.is_some(),
            tid,
            theme_id,
            comment_id,
        )
    }

    fn delete_theme_comment(
        &self,
        tenant_id: &str,
        theme_id: &str,
        comment_id: &str,
    ) -> Result<(), FabricError> {
        let tid = tenant_id.trim();
        if tid.is_empty() {
            return Err(FabricError::Unauthorized);
        }
        let _ = self.get_theme(Some(tid), theme_id, None)?;
        self.community.delete_comment(
            &self.r2,
            self.coordinator.is_some(),
            tid,
            theme_id,
            comment_id,
        )
    }

    fn get_theme_community(
        &self,
        viewer_tenant_id: Option<&str>,
        theme_id: &str,
    ) -> Result<ThemeCommunityDetail, FabricError> {
        let _ = self.get_theme(viewer_tenant_id, theme_id, None)?;
        Ok(self.community.get_detail(
            &self.r2,
            self.coordinator.is_some(),
            viewer_tenant_id,
            theme_id,
        ))
    }

    fn get_community_summaries(
        &self,
        viewer_tenant_id: Option<&str>,
    ) -> BTreeMap<String, ThemeCommunitySummary> {
        let visible = self.visible_theme_id_set(viewer_tenant_id);
        self.community.get_summaries(
            &self.r2,
            self.coordinator.is_some(),
            viewer_tenant_id,
            &visible,
        )
    }
}
