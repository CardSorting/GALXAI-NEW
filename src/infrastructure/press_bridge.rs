// [LAYER: INFRASTRUCTURE]
//! Native Multi-Tenant Bridge & Adapter uniting:
//! - `HEAV3NS-PRESS` (ContentService, PublishingPolicy, cryptographic SHA-256 content hashes)
//! - `HEAV3NS-MICRO` (DeterministicSecretRedactor & non-destructive page/client overlay updates)
//! - `GALXAI` (`R2ObjectStore` tenant-partitioned CAS + persistent JSON state)

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use heav3ns_micro::parser::DeterministicSecretRedactor;
use heav3ns_press::core::ContentService;
use heav3ns_press::domain::content::{ContentItem, ContentRevision};
use heav3ns_press::domain::interfaces::{IContentStore, ItemFilter, StoreStats};
use heav3ns_press::domain::policy::PublishingPolicy;
use uuid::Uuid;

use crate::domain::interfaces::ICmsBridge;
use crate::domain::types::{
    allocate_unique_slug, build_app_domain, build_app_url, build_immutable_press_manifest_file,
    draft_owner_reply_from_site, extract_bio_links_from_pages, extract_subdomain_from_host,
    validate_cms_slug, validate_custom_domain, validate_micro_files, validate_tenant_ownership,
    ChatSenderRole, CmsAppFile, CmsAppRecord, CmsChatMessage, CmsChatThread, CmsFileLayer,
    CmsPageOverlay, CmsPublishRecord, CmsPublishTarget, CmsSiteAnalytics, CmsSyndicationFeed,
    CmsVisibility, CreateCmsAppRequest, FabricError, MicroUpdateRequest, PostChatMessageInput,
    PostChatOutcome, PressRuntimeManifest, PublishCmsRequest, PRESS_RUNTIME_PATH,
};
use crate::infrastructure::cms_analytics::CmsAnalyticsStore;
use crate::infrastructure::cms_chat::CmsChatStore;
use crate::plumbing::sync::SharedState;
use crate::storage::R2ObjectStore;

/// In-memory `heav3ns_press::domain::interfaces::IContentStore` adapter scoped to a single
/// tenant CMS publication pass so `ContentService` & `PublishingPolicy` validate and hash
/// every page without mutating any external global state.
#[derive(Default)]
struct TenantPressContentStore {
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

type AppKey = (String, String);
type SlugOwner = (String, String);

/// Multi-tenant bridge connecting GALXAI's `R2ObjectStore` with `HEAV3NS-PRESS`
/// publishing pipelines and `HEAV3NS-MICRO` overlay sanitization.
#[derive(Clone)]
pub struct Heav3nsPressBridge {
    r2: R2ObjectStore,
    analytics: CmsAnalyticsStore,
    chat: CmsChatStore,
    apps: SharedState<HashMap<AppKey, CmsAppRecord>>,
    slugs: SharedState<HashMap<String, SlugOwner>>,
    custom_domains: SharedState<HashMap<String, SlugOwner>>,
    publish_lock: Arc<Mutex<()>>,
}

impl Heav3nsPressBridge {
    pub fn new(r2: R2ObjectStore) -> Self {
        let analytics = CmsAnalyticsStore::new(r2.clone());
        let chat = CmsChatStore::new(r2.clone());
        Self {
            r2,
            analytics,
            chat,
            apps: SharedState::default(),
            slugs: SharedState::default(),
            custom_domains: SharedState::default(),
            publish_lock: Arc::new(Mutex::new(())),
        }
    }

    fn app_r2_key(tenant_id: &str, app_id: &str) -> String {
        format!("tenants/{tenant_id}/cms/apps/{app_id}.json")
    }

    fn tenant_index_r2_key(tenant_id: &str) -> String {
        format!("tenants/{tenant_id}/cms/index.json")
    }

    fn slug_r2_key(slug: &str) -> String {
        format!("cms/slugs/{slug}.json")
    }

    fn custom_domain_r2_key(domain: &str) -> String {
        format!("cms/domains/{domain}.json")
    }

    fn slug_owner(&self, slug: &str) -> Option<SlugOwner> {
        if let Some(pair) = self.slugs.read().get(slug).cloned() {
            return Some(pair);
        }
        let bytes = self.r2.get_bytes(&Self::slug_r2_key(slug)).ok()?;
        let pair: SlugOwner = serde_json::from_slice(&bytes).ok()?;
        self.slugs.write().insert(slug.to_string(), pair.clone());
        Some(pair)
    }

    fn custom_domain_owner(&self, domain: &str) -> Option<SlugOwner> {
        if let Some(pair) = self.custom_domains.read().get(domain).cloned() {
            return Some(pair);
        }
        let bytes = self
            .r2
            .get_bytes(&Self::custom_domain_r2_key(domain))
            .ok()?;
        let pair: SlugOwner = serde_json::from_slice(&bytes).ok()?;
        self.custom_domains
            .write()
            .insert(domain.to_string(), pair.clone());
        Some(pair)
    }

    fn release_slug(&self, slug: &str) {
        self.slugs.write().remove(slug);
        self.r2.put_bytes(&Self::slug_r2_key(slug), b"{}".to_vec());
    }

    fn release_custom_domain(&self, domain: &str) {
        self.custom_domains.write().remove(domain);
        self.r2
            .put_bytes(&Self::custom_domain_r2_key(domain), b"{}".to_vec());
    }

    fn persist_app(&self, app: &CmsAppRecord) {
        if let Ok(bytes) = serde_json::to_vec(app) {
            self.r2
                .put_bytes(&Self::app_r2_key(&app.tenant_id, &app.app_id), bytes);
        }
        let app_ids: Vec<String> = {
            let guard = self.apps.read();
            guard
                .keys()
                .filter(|(t, _)| t == &app.tenant_id)
                .map(|(_, id)| id.clone())
                .collect()
        };
        if let Ok(index_bytes) = serde_json::to_vec(&app_ids) {
            self.r2
                .put_bytes(&Self::tenant_index_r2_key(&app.tenant_id), index_bytes);
        }
    }

    fn load_app_from_r2(&self, tenant_id: &str, app_id: &str) -> Option<CmsAppRecord> {
        let bytes = self
            .r2
            .get_bytes(&Self::app_r2_key(tenant_id, app_id))
            .ok()?;
        let record: CmsAppRecord = serde_json::from_slice(&bytes).ok()?;
        if record.tenant_id == tenant_id {
            self.apps
                .write()
                .insert((tenant_id.to_string(), app_id.to_string()), record.clone());
            Some(record)
        } else {
            None
        }
    }

    fn hydrate_tenant_index(&self, tenant_id: &str) {
        if let Ok(bytes) = self.r2.get_bytes(&Self::tenant_index_r2_key(tenant_id)) {
            if let Ok(app_ids) = serde_json::from_slice::<Vec<String>>(&bytes) {
                for id in app_ids {
                    let key = (tenant_id.to_string(), id.clone());
                    if !self.apps.read().contains_key(&key) {
                        let _ = self.load_app_from_r2(tenant_id, &id);
                    }
                }
            }
        }
    }

    fn sanitize_files_with_micro(files: Vec<CmsAppFile>) -> Vec<CmsAppFile> {
        files
            .into_iter()
            .map(|mut f| {
                if f.layer != CmsFileLayer::PressCore && f.path != PRESS_RUNTIME_PATH {
                    f.content = DeterministicSecretRedactor::redact(&f.content);
                }
                f
            })
            .collect()
    }

    fn sanitize_pages_with_micro(pages: Vec<CmsPageOverlay>) -> Vec<CmsPageOverlay> {
        pages
            .into_iter()
            .map(|mut p| {
                p.title = DeterministicSecretRedactor::redact(&p.title);
                p.summary = DeterministicSecretRedactor::redact(&p.summary);
                p.body = p
                    .body
                    .into_iter()
                    .map(|b| DeterministicSecretRedactor::redact(&b))
                    .collect();
                p
            })
            .collect()
    }

    fn normalize_pages_via_press(
        &self,
        tenant_id: &str,
        pages: &[CmsPageOverlay],
    ) -> Result<Vec<CmsPageOverlay>, FabricError> {
        if pages.is_empty() {
            return Err(FabricError::BadRequest(
                "CMS app must contain at least one page to publish to HEAV3NS-PRESS".to_string(),
            ));
        }

        let store = Arc::new(Mutex::new(TenantPressContentStore::default()));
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

    fn check_visibility(
        app: &CmsAppRecord,
        publish: &CmsPublishRecord,
        viewer_tenant_id: Option<&str>,
    ) -> Result<(), FabricError> {
        match publish.visibility {
            CmsVisibility::Public => Ok(()),
            CmsVisibility::Workspace | CmsVisibility::Private => match viewer_tenant_id {
                Some(viewer) => validate_tenant_ownership(&app.tenant_id, viewer),
                None => Err(FabricError::Unauthorized),
            },
        }
    }
}

impl ICmsBridge for Heav3nsPressBridge {
    fn create_app(
        &self,
        tenant_id: &str,
        req: CreateCmsAppRequest,
    ) -> Result<CmsAppRecord, FabricError> {
        if tenant_id.trim().is_empty() {
            return Err(FabricError::Unauthorized);
        }
        let name = req.name.trim();
        if name.is_empty() || name.len() > 120 {
            return Err(FabricError::BadRequest(
                "CMS app name must be between 1 and 120 characters".to_string(),
            ));
        }

        let app_id = match req.app_id {
            Some(id) if !id.trim().is_empty() => id.trim().to_string(),
            _ => format!("cms_{}", Uuid::new_v4().simple()),
        };

        let key = (tenant_id.to_string(), app_id.clone());
        if self.apps.read().contains_key(&key) {
            return Err(FabricError::BadRequest(format!(
                "CMS app '{}' already exists for tenant '{}'",
                app_id, tenant_id
            )));
        }

        let manifest = PressRuntimeManifest::for_site(name);
        let core_file = build_immutable_press_manifest_file(&manifest);

        let sanitized_input = Self::sanitize_files_with_micro(req.files);
        validate_micro_files(&sanitized_input, None)?;

        let mut files = Vec::with_capacity(sanitized_input.len() + 1);
        files.push(core_file);
        for f in sanitized_input {
            if f.path != PRESS_RUNTIME_PATH && f.layer != CmsFileLayer::PressCore {
                files.push(f);
            }
        }

        let pages = Self::sanitize_pages_with_micro(req.pages);
        let now = Utc::now();
        let record = CmsAppRecord {
            app_id,
            tenant_id: tenant_id.to_string(),
            name: name.to_string(),
            description: req.description.trim().to_string(),
            model: req.model,
            pool_id: req.pool_id,
            runtime_manifest: manifest,
            files,
            pages,
            micro_revision: 1,
            published: None,
            created_at: now,
            updated_at: now,
        };

        self.apps.write().insert(key, record.clone());
        self.persist_app(&record);
        Ok(record)
    }

    fn get_app(&self, tenant_id: &str, app_id: &str) -> Result<CmsAppRecord, FabricError> {
        let key = (tenant_id.to_string(), app_id.to_string());
        if let Some(app) = self.apps.read().get(&key).cloned() {
            return Ok(app);
        }
        if let Some(app) = self.load_app_from_r2(tenant_id, app_id) {
            return Ok(app);
        }
        Err(FabricError::ArtifactNotFound(format!("cms app '{app_id}'")))
    }

    fn list_apps(&self, tenant_id: &str) -> Vec<CmsAppRecord> {
        self.hydrate_tenant_index(tenant_id);
        let mut list: Vec<CmsAppRecord> = self
            .apps
            .read()
            .iter()
            .filter(|((t, _), _)| t == tenant_id)
            .map(|(_, app)| app.clone())
            .collect();
        list.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        list
    }

    fn apply_micro_update(
        &self,
        tenant_id: &str,
        app_id: &str,
        req: MicroUpdateRequest,
    ) -> Result<CmsAppRecord, FabricError> {
        let mut app = self.get_app(tenant_id, app_id)?;
        validate_tenant_ownership(tenant_id, &app.tenant_id)?;

        let existing_core = app
            .files
            .iter()
            .find(|f| f.path == PRESS_RUNTIME_PATH || f.layer == CmsFileLayer::PressCore)
            .cloned();

        if !req.files.is_empty() {
            let sanitized = Self::sanitize_files_with_micro(req.files);
            validate_micro_files(&sanitized, existing_core.as_ref())?;

            let mut next_files = Vec::with_capacity(sanitized.len() + 1);
            if let Some(core) = existing_core {
                next_files.push(core);
            }
            for f in sanitized {
                if f.path != PRESS_RUNTIME_PATH && f.layer != CmsFileLayer::PressCore {
                    next_files.push(f);
                }
            }
            app.files = next_files;
        }

        if !req.pages.is_empty() {
            app.pages = Self::sanitize_pages_with_micro(req.pages);
        }

        if let Some(summary) = req.summary {
            let trimmed = summary.trim();
            if !trimmed.is_empty() {
                app.description = trimmed.to_string();
            }
        }

        app.micro_revision += 1;
        app.updated_at = Utc::now();

        self.apps
            .write()
            .insert((tenant_id.to_string(), app_id.to_string()), app.clone());
        self.persist_app(&app);
        Ok(app)
    }

    fn publish_to_press(
        &self,
        tenant_id: &str,
        app_id: &str,
        req: PublishCmsRequest,
    ) -> Result<CmsAppRecord, FabricError> {
        if req.publish_target != CmsPublishTarget::Heav3nsPress {
            return Err(FabricError::BadRequest(
                "HEAV3NS-PRESS is the sole publishable CMS target".to_string(),
            ));
        }

        let _publish_guard = self
            .publish_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let mut app = self.get_app(tenant_id, app_id)?;
        validate_tenant_ownership(tenant_id, &app.tenant_id)?;

        let custom_domain = match req.custom_domain.as_deref().map(str::trim) {
            Some(raw) if !raw.is_empty() => {
                let valid = validate_custom_domain(raw)?;
                if let Some((owner_tenant, owner_app)) = self.custom_domain_owner(&valid) {
                    if owner_tenant != tenant_id || owner_app != app_id {
                        return Err(FabricError::BadRequest(format!(
                            "custom_domain '{valid}' is already claimed by another deployment"
                        )));
                    }
                }
                Some(valid)
            }
            _ => None,
        };

        let slug = if req.slug.trim().is_empty() {
            allocate_unique_slug(&app.name, app_id, |cand| {
                self.slug_owner(cand)
                    .is_some_and(|(ot, oa)| ot != tenant_id || oa != app_id)
            })
        } else {
            let explicit = validate_cms_slug(&req.slug)?;
            if let Some((owner_tenant, owner_app)) = self.slug_owner(&explicit) {
                if owner_tenant != tenant_id || owner_app != app_id {
                    return Err(FabricError::BadRequest(format!(
                        "CMS slug '{explicit}' is already claimed by another deployment"
                    )));
                }
            }
            explicit
        };

        // Validate & cryptographically hash all pages through HEAV3NS-PRESS ContentService
        let normalized_pages = self.normalize_pages_via_press(tenant_id, &app.pages)?;
        app.pages = normalized_pages;

        // Release previous slug / custom_domain if changed
        if let Some(prev) = app.published.as_ref() {
            if prev.slug != slug {
                self.release_slug(&prev.slug);
            }
            if let Some(prev_domain) = prev.custom_domain.as_deref() {
                if custom_domain.as_deref() != Some(prev_domain) {
                    self.release_custom_domain(prev_domain);
                }
            }
        }

        let bundle_payload = serde_json::to_vec(&serde_json::json!({
            "runtime": "HEAV3NS-PRESS",
            "micro_engine": "HEAV3NS-MICRO",
            "tenant_id": tenant_id,
            "app_id": app_id,
            "micro_revision": app.micro_revision,
            "files": app.files,
            "pages": app.pages,
        }))
        .map_err(|e| FabricError::BadRequest(format!("failed to serialize CMS bundle: {e}")))?;

        let (_, bundle_cas_hash) = self.r2.put_cas_blob(tenant_id, bundle_payload);
        let now = Utc::now();

        let domain = build_app_domain(&slug);
        let published_url = build_app_url(&slug, custom_domain.as_deref());

        app.published = Some(CmsPublishRecord {
            is_published: true,
            publish_target: CmsPublishTarget::Heav3nsPress,
            micro_engine: "HEAV3NS-MICRO".to_string(),
            micro_revision: app.micro_revision,
            slug: slug.clone(),
            domain,
            published_url,
            visibility: req.visibility,
            custom_domain: custom_domain.clone(),
            bundle_cas_hash,
            published_at: now,
        });
        app.updated_at = now;

        self.slugs
            .write()
            .insert(slug.clone(), (tenant_id.to_string(), app_id.to_string()));
        if let Ok(slug_bytes) = serde_json::to_vec(&(tenant_id, app_id)) {
            self.r2.put_bytes(&Self::slug_r2_key(&slug), slug_bytes);
        }

        if let Some(ref custom) = custom_domain {
            self.custom_domains
                .write()
                .insert(custom.clone(), (tenant_id.to_string(), app_id.to_string()));
            if let Ok(domain_bytes) = serde_json::to_vec(&(tenant_id, app_id)) {
                self.r2
                    .put_bytes(&Self::custom_domain_r2_key(custom), domain_bytes);
            }
        }

        self.apps
            .write()
            .insert((tenant_id.to_string(), app_id.to_string()), app.clone());
        self.persist_app(&app);
        Ok(app)
    }

    fn unpublish_from_press(
        &self,
        tenant_id: &str,
        app_id: &str,
    ) -> Result<CmsAppRecord, FabricError> {
        let _publish_guard = self
            .publish_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let mut app = self.get_app(tenant_id, app_id)?;
        validate_tenant_ownership(tenant_id, &app.tenant_id)?;

        if let Some(prev) = app.published.take() {
            self.release_slug(&prev.slug);
            if let Some(prev_domain) = prev.custom_domain.as_deref() {
                self.release_custom_domain(prev_domain);
            }
        }
        app.updated_at = Utc::now();

        self.apps
            .write()
            .insert((tenant_id.to_string(), app_id.to_string()), app.clone());
        self.persist_app(&app);
        Ok(app)
    }

    fn delete_app(&self, tenant_id: &str, app_id: &str) -> Result<(), FabricError> {
        let _publish_guard = self
            .publish_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let app = self.get_app(tenant_id, app_id)?;
        validate_tenant_ownership(tenant_id, &app.tenant_id)?;

        if let Some(prev) = app.published.as_ref() {
            self.release_slug(&prev.slug);
            if let Some(prev_domain) = prev.custom_domain.as_deref() {
                self.release_custom_domain(prev_domain);
            }
        }
        self.apps
            .write()
            .remove(&(tenant_id.to_string(), app_id.to_string()));

        // Persist deletion tombstone & updated tenant index to R2 so cold restarts never resurrect deleted apps
        self.r2
            .put_bytes(&Self::app_r2_key(tenant_id, app_id), b"{}".to_vec());
        let remaining_ids: Vec<String> = {
            let guard = self.apps.read();
            guard
                .keys()
                .filter(|(t, _)| t == tenant_id)
                .map(|(_, id)| id.clone())
                .collect()
        };
        if let Ok(index_bytes) = serde_json::to_vec(&remaining_ids) {
            self.r2
                .put_bytes(&Self::tenant_index_r2_key(tenant_id), index_bytes);
        }
        Ok(())
    }

    fn get_published_by_slug(
        &self,
        slug: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<CmsAppRecord, FabricError> {
        let clean_slug = validate_cms_slug(slug)?;
        let owner = {
            let guard = self.slugs.read();
            guard.get(&clean_slug).cloned()
        }
        .or_else(|| {
            let bytes = self.r2.get_bytes(&Self::slug_r2_key(&clean_slug)).ok()?;
            let pair: (String, String) = serde_json::from_slice(&bytes).ok()?;
            self.slugs.write().insert(clean_slug.clone(), pair.clone());
            Some(pair)
        })
        .ok_or_else(|| {
            FabricError::ArtifactNotFound(format!("published CMS site '{clean_slug}'"))
        })?;

        let app = self.get_app(&owner.0, &owner.1)?;
        let publish = app
            .published
            .as_ref()
            .filter(|p| p.is_published)
            .ok_or_else(|| {
                FabricError::ArtifactNotFound(format!("published CMS site '{clean_slug}'"))
            })?;

        Self::check_visibility(&app, publish, viewer_tenant_id)?;
        Ok(app)
    }

    fn resolve_site_by_host(
        &self,
        host: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<CmsAppRecord, FabricError> {
        if let Some(sub) = extract_subdomain_from_host(host) {
            return self.get_published_by_slug(&sub, viewer_tenant_id);
        }
        let host_only = host
            .trim()
            .split(':')
            .next()
            .unwrap_or("")
            .trim_end_matches('.')
            .to_ascii_lowercase();
        let owner = self.custom_domain_owner(&host_only).ok_or_else(|| {
            FabricError::ArtifactNotFound(format!("published CMS host '{host_only}'"))
        })?;
        let app = self.get_app(&owner.0, &owner.1)?;
        let publish = app
            .published
            .as_ref()
            .filter(|p| {
                p.is_published
                    && p.custom_domain
                        .as_deref()
                        .is_some_and(|d| d.eq_ignore_ascii_case(&host_only))
            })
            .ok_or_else(|| {
                FabricError::ArtifactNotFound(format!("published CMS host '{host_only}'"))
            })?;
        Self::check_visibility(&app, publish, viewer_tenant_id)?;
        Ok(app)
    }

    fn get_syndication_feed(
        &self,
        slug: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<CmsSyndicationFeed, FabricError> {
        let app = self.get_published_by_slug(slug, viewer_tenant_id)?;
        let publish = app
            .published
            .as_ref()
            .ok_or_else(|| FabricError::ArtifactNotFound(format!("published CMS site '{slug}'")))?;

        Ok(CmsSyndicationFeed {
            runtime: app.runtime_manifest.runtime.clone(),
            micro_engine: publish.micro_engine.clone(),
            tenant_id: app.tenant_id.clone(),
            slug: publish.slug.clone(),
            site_title: app.name.clone(),
            bundle_cas_hash: publish.bundle_cas_hash.clone(),
            items: app.pages.clone(),
            generated_at: Utc::now(),
        })
    }

    fn record_site_visit(
        &self,
        slug: &str,
        page_slug: &str,
        visitor_fingerprint: &str,
        referrer: Option<&str>,
        channel: Option<&str>,
    ) -> Result<(), FabricError> {
        let app = self.get_published_by_slug(slug, None)?;
        self.analytics.record_visit(
            &app.app_id,
            slug,
            page_slug,
            visitor_fingerprint,
            referrer,
            channel,
        )
    }

    fn record_bio_link_click(
        &self,
        slug: &str,
        link_id: &str,
        visitor_fingerprint: &str,
        channel: Option<&str>,
    ) -> Result<String, FabricError> {
        let app = self.get_published_by_slug(slug, None)?;
        let links = extract_bio_links_from_pages(&app.pages);
        let target = links
            .into_iter()
            .find(|l| l.id == link_id)
            .ok_or_else(|| FabricError::ArtifactNotFound(format!("bio link '{link_id}'")))?;
        self.analytics
            .record_click(&app.app_id, slug, link_id, visitor_fingerprint, channel)?;
        Ok(target.url)
    }

    fn get_site_analytics(
        &self,
        tenant_id: &str,
        app_id: &str,
    ) -> Result<CmsSiteAnalytics, FabricError> {
        let app = self.get_app(tenant_id, app_id)?;
        let slug = app
            .published
            .as_ref()
            .map_or_else(|| app.app_id.clone(), |p| p.slug.clone());
        Ok(self.analytics.load(&app.app_id, &slug))
    }

    fn get_site_analytics_by_slug(
        &self,
        slug: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<CmsSiteAnalytics, FabricError> {
        let app = self.get_published_by_slug(slug, viewer_tenant_id)?;
        Ok(self.analytics.load(&app.app_id, slug))
    }

    fn post_chat_message(
        &self,
        input: PostChatMessageInput<'_>,
    ) -> Result<PostChatOutcome, FabricError> {
        let app = self.get_published_by_slug(input.slug, input.owner_tenant_id)?;
        self.chat.post_message(&app, input)
    }

    fn get_chat_thread(
        &self,
        slug: &str,
        thread_id: &str,
        visitor_secret: Option<&str>,
        owner_tenant_id: Option<&str>,
    ) -> Result<(CmsChatThread, Vec<CmsChatMessage>), FabricError> {
        let app = self.get_published_by_slug(slug, owner_tenant_id)?;
        self.chat
            .get_thread(&app, slug, thread_id, visitor_secret, owner_tenant_id)
    }

    fn list_owner_chat_threads(
        &self,
        tenant_id: &str,
        app_id: &str,
    ) -> Result<Vec<CmsChatThread>, FabricError> {
        let app = self.get_app(tenant_id, app_id)?;
        let slug = app
            .published
            .as_ref()
            .map_or_else(|| app.app_id.clone(), |p| p.slug.clone());
        Ok(self.chat.list_owner_threads(&app, &slug))
    }

    fn set_chat_thread_status(
        &self,
        tenant_id: &str,
        app_id: &str,
        thread_id: &str,
        status: &str,
    ) -> Result<CmsChatThread, FabricError> {
        let app = self.get_app(tenant_id, app_id)?;
        let slug = app
            .published
            .as_ref()
            .map_or_else(|| app.app_id.clone(), |p| p.slug.clone());
        self.chat.set_thread_status(&app, &slug, thread_id, status)
    }

    fn set_chat_thread_tags(
        &self,
        tenant_id: &str,
        app_id: &str,
        thread_id: &str,
        tags: &[String],
    ) -> Result<CmsChatThread, FabricError> {
        let app = self.get_app(tenant_id, app_id)?;
        let slug = app
            .published
            .as_ref()
            .map_or_else(|| app.app_id.clone(), |p| p.slug.clone());
        self.chat.set_thread_tags(&app, &slug, thread_id, tags)
    }

    fn suggest_owner_chat_reply(
        &self,
        tenant_id: &str,
        app_id: &str,
        thread_id: &str,
    ) -> Result<(String, Vec<String>), FabricError> {
        let app = self.get_app(tenant_id, app_id)?;
        let slug = app
            .published
            .as_ref()
            .map_or_else(|| app.app_id.clone(), |p| p.slug.clone());
        let (thread, messages) =
            self.chat
                .get_thread(&app, &slug, thread_id, None, Some(tenant_id))?;
        Ok(draft_owner_reply_from_site(&app, &thread, &messages))
    }

    fn mark_chat_thread_seen(
        &self,
        slug: &str,
        thread_id: &str,
        viewer_role: ChatSenderRole,
        visitor_secret: Option<&str>,
        owner_tenant_id: Option<&str>,
    ) -> Result<CmsChatThread, FabricError> {
        let app = self.get_published_by_slug(slug, owner_tenant_id)?;
        self.chat.mark_seen(
            &app,
            slug,
            thread_id,
            viewer_role,
            visitor_secret,
            owner_tenant_id,
        )
    }

    fn set_owner_chat_presence(
        &self,
        tenant_id: &str,
        app_id: &str,
        online: bool,
    ) -> Result<(), FabricError> {
        let app = self.get_app(tenant_id, app_id)?;
        self.chat.set_presence(&app.app_id, online);
        Ok(())
    }

    fn get_owner_chat_presence(&self, slug: &str) -> Result<bool, FabricError> {
        let app = self.get_published_by_slug(slug, None)?;
        Ok(self.chat.is_online(&app.app_id))
    }

    fn rate_chat_thread(
        &self,
        slug: &str,
        thread_id: &str,
        visitor_secret: Option<&str>,
        rating: u8,
        comment: Option<&str>,
    ) -> Result<CmsChatThread, FabricError> {
        let app = self.get_published_by_slug(slug, None)?;
        self.chat
            .set_csat_rating(&app, slug, thread_id, visitor_secret, rating, comment)
    }
}
