// [LAYER: INFRASTRUCTURE]
//! Native Multi-Tenant Bridge & Adapter uniting:
//! - `HEAV3NS-PRESS` (ContentService, PublishingPolicy, cryptographic SHA-256 content hashes)
//! - `HEAV3NS-MICRO` (DeterministicSecretRedactor & non-destructive page/client overlay updates)
//! - `GALXAI` (`R2ObjectStore` tenant-partitioned CAS + persistent JSON state)

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use heav3ns_micro::parser::DeterministicSecretRedactor;

use crate::domain::interfaces::ICmsBridge;
use crate::domain::types::{
    allocate_unique_slug, build_app_domain, build_app_url, build_immutable_press_manifest_file,
    draft_owner_reply_from_site, extract_bio_links_from_pages, extract_subdomain_from_host,
    validate_cms_slug, validate_custom_domain, validate_micro_files, validate_tenant_ownership,
    ChatSenderRole, CmsAppFile, CmsAppRecord, CmsChatMessage, CmsChatThread, CmsFileLayer,
    CmsPageOverlay, CmsPublishRecord, CmsPublishTarget, CmsSiteAnalytics, CmsSyndicationFeed,
    CmsVisibility, CreateCmsAppRequest, FabricError, MicroUpdateRequest, PostChatMessageInput,
    PostChatOutcome, PressRuntimeManifest, PublishCmsRequest, SiteThemeBinding, PRESS_RUNTIME_PATH,
};
use crate::infrastructure::cf_coordination::CloudflareCoordinationClient;
use crate::infrastructure::cms_analytics::CmsAnalyticsStore;
use crate::infrastructure::cms_chat::CmsChatStore;
use crate::infrastructure::cms_coherence::CoherenceCoordinator;
use crate::infrastructure::distributed::RedisBus;
use crate::plumbing::sync::SharedState;
use crate::storage::R2ObjectStore;

pub(crate) type AppKey = (String, String);
pub(crate) type SlugOwner = (String, String);
pub(crate) type AppVersionMap = SharedState<HashMap<AppKey, (u64, Option<(u128, u64)>)>>;

/// Multi-tenant bridge connecting GALXAI's `R2ObjectStore` with `HEAV3NS-PRESS`
/// publishing pipelines and `HEAV3NS-MICRO` overlay sanitization.
#[derive(Clone)]
pub struct Heav3nsPressBridge {
    pub(crate) r2: R2ObjectStore,
    pub(crate) coordinator: Option<CoherenceCoordinator>,
    analytics: CmsAnalyticsStore,
    chat: CmsChatStore,
    pub(crate) apps: SharedState<HashMap<AppKey, CmsAppRecord>>,
    pub(crate) app_versions: AppVersionMap,
    pub(crate) app_owners: SharedState<HashMap<String, String>>,
    pub(crate) app_locks: SharedState<HashMap<AppKey, Arc<Mutex<()>>>>,
    pub(crate) slugs: SharedState<HashMap<String, SlugOwner>>,
    pub(crate) custom_domains: SharedState<HashMap<String, SlugOwner>>,
    publish_lock: Arc<Mutex<()>>,
}

impl Heav3nsPressBridge {
    pub fn new(r2: R2ObjectStore) -> Self {
        Self::build(r2, None)
    }

    /// Creates a `Heav3nsPressBridge` backed by Cloudflare Durable Object (`CmsCoordinationDO`
    /// SQLite) linearizable state replication, leases, and change-cursor invalidation.
    pub fn with_cloudflare_do(
        r2: R2ObjectStore,
        do_client: Arc<CloudflareCoordinationClient>,
    ) -> Self {
        Self::build(r2, Some(CoherenceCoordinator::CloudflareDo(do_client)))
    }

    /// Creates a distributed `Heav3nsPressBridge` backed by self-hosted Redis (`--redis-url`).
    pub fn with_redis(r2: R2ObjectStore, redis: Arc<RedisBus>) -> Self {
        Self::build(r2, Some(CoherenceCoordinator::Redis(redis)))
    }

    fn build(r2: R2ObjectStore, coordinator: Option<CoherenceCoordinator>) -> Self {
        let analytics = CmsAnalyticsStore::with_coordinator(r2.clone(), coordinator.clone());
        let chat = CmsChatStore::with_coordinator(r2.clone(), coordinator.clone());
        Self {
            r2,
            coordinator,
            analytics,
            chat,
            apps: SharedState::default(),
            app_versions: SharedState::default(),
            app_owners: SharedState::default(),
            app_locks: SharedState::default(),
            slugs: SharedState::default(),
            custom_domains: SharedState::default(),
            publish_lock: Arc::new(Mutex::new(())),
        }
    }

    pub(crate) fn sanitize_files_with_micro(files: Vec<CmsAppFile>) -> Vec<CmsAppFile> {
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

    fn redact_json_strings(val: &mut serde_json::Value) {
        match val {
            serde_json::Value::String(s) => *s = DeterministicSecretRedactor::redact(s),
            serde_json::Value::Array(arr) => arr.iter_mut().for_each(Self::redact_json_strings),
            serde_json::Value::Object(map) => {
                map.values_mut().for_each(Self::redact_json_strings);
            }
            _ => {}
        }
    }

    pub(crate) fn sanitize_pages_with_micro(pages: Vec<CmsPageOverlay>) -> Vec<CmsPageOverlay> {
        pages
            .into_iter()
            .map(|mut p| {
                p.title = DeterministicSecretRedactor::redact(&p.title);
                p.badge = DeterministicSecretRedactor::redact(&p.badge);
                p.summary = DeterministicSecretRedactor::redact(&p.summary);
                p.body = p
                    .body
                    .into_iter()
                    .map(|b| DeterministicSecretRedactor::redact(&b))
                    .collect();
                p.sections.iter_mut().for_each(Self::redact_json_strings);
                for tr in p.translations.values_mut() {
                    tr.title = DeterministicSecretRedactor::redact(&tr.title);
                    tr.badge = DeterministicSecretRedactor::redact(&tr.badge);
                    tr.summary = DeterministicSecretRedactor::redact(&tr.summary);
                    tr.body = tr
                        .body
                        .iter()
                        .map(|b| DeterministicSecretRedactor::redact(b))
                        .collect();
                }
                p
            })
            .collect()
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

        let app_id =
            crate::infrastructure::press_bridge_coherence::validate_or_generate_app_id(req.app_id)?;

        let _publish_guard = self
            .publish_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let _peer_guard = self.lock_publish_peers()?;

        self.assert_app_id_available_for_tenant(tenant_id, &app_id)?;
        if self.load_app_coherent(tenant_id, &app_id).is_some() {
            return Err(FabricError::BadRequest(format!(
                "CMS app '{app_id}' already exists for tenant '{tenant_id}'"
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
            theme_binding: None,
            published: None,
            created_at: now,
            updated_at: now,
        };

        self.persist_app_coherent(&record)?;
        self.persist_app_owner(&record.app_id, tenant_id)?;
        Ok(record)
    }

    fn get_app(&self, tenant_id: &str, app_id: &str) -> Result<CmsAppRecord, FabricError> {
        self.load_app_coherent(tenant_id, app_id)
            .ok_or_else(|| FabricError::ArtifactNotFound(format!("cms app '{app_id}'")))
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
        let app_mtx = self.app_mutex(tenant_id, app_id);
        let _app_guard = app_mtx
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let _peer_guard = self.lock_app_peers(tenant_id, app_id)?;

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
            self.sync_binding_from_micro_files(&mut app);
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

        if app.published.is_some() {
            app.pages = self.normalize_pages_via_press(tenant_id, &app.pages)?;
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
            if let Some(ref mut pub_rec) = app.published {
                pub_rec.micro_revision = app.micro_revision;
                pub_rec.bundle_cas_hash = bundle_cas_hash;
            }
        }

        self.persist_app_coherent(&app)?;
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
        let _peer_guard = self.lock_publish_peers()?;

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
                    || self
                        .resolve_app_owner(cand)
                        .is_some_and(|ot| ot != tenant_id)
            })
        } else {
            let explicit = validate_cms_slug(&req.slug)?;
            self.assert_slug_available_for_tenant(tenant_id, app_id, &explicit)?;
            explicit
        };

        // Validate & cryptographically hash all pages through HEAV3NS-PRESS ContentService
        let normalized_pages = self.normalize_pages_via_press(tenant_id, &app.pages)?;
        app.pages = normalized_pages;

        // Release previous slug / custom_domain if changed (and purge stale public chat/analytics for old slug)
        if let Some(prev) = app.published.as_ref() {
            if prev.slug != slug {
                self.release_slug(&prev.slug);
                self.chat
                    .delete_site_verified(tenant_id, &app.app_id, Some(&prev.slug));
                self.analytics
                    .delete_site_verified(tenant_id, &app.app_id, Some(&prev.slug));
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

        let owner = (tenant_id.to_string(), app_id.to_string());
        self.persist_slug_owner(&slug, &owner)?;

        if let Some(ref custom) = custom_domain {
            self.persist_custom_domain_owner(custom, &owner)?;
        }

        self.persist_app_coherent(&app)?;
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
        let _peer_guard = self.lock_publish_peers()?;

        let mut app = self.get_app(tenant_id, app_id)?;
        validate_tenant_ownership(tenant_id, &app.tenant_id)?;

        if let Some(prev) = app.published.take() {
            self.release_slug(&prev.slug);
            if let Some(prev_domain) = prev.custom_domain.as_deref() {
                self.release_custom_domain(prev_domain);
            }
        }
        app.updated_at = Utc::now();

        self.persist_app_coherent(&app)?;
        Ok(app)
    }

    fn delete_app(&self, tenant_id: &str, app_id: &str) -> Result<(), FabricError> {
        let _publish_guard = self
            .publish_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let _peer_guard = self.lock_publish_peers()?;

        if let Some(owner_tid) = self.resolve_app_owner(app_id) {
            validate_tenant_ownership(&owner_tid, tenant_id)?;
        }
        let app = self.get_app(tenant_id, app_id)?;
        validate_tenant_ownership(tenant_id, &app.tenant_id)?;

        let published_slug = app
            .published
            .as_ref()
            .map(|p| p.slug.clone())
            .filter(|s| !s.trim().is_empty());
        if let Some(prev) = app.published.as_ref() {
            self.release_slug(&prev.slug);
            if let Some(prev_domain) = prev.custom_domain.as_deref() {
                self.release_custom_domain(prev_domain);
            }
        }
        self.chat
            .delete_site_verified(tenant_id, &app.app_id, published_slug.as_deref());
        self.analytics
            .delete_site_verified(tenant_id, &app.app_id, published_slug.as_deref());
        self.release_app_owner(app_id);
        self.delete_app_coherent(tenant_id, app_id)
    }

    fn commit_theme_mutation(
        &self,
        tenant_id: &str,
        app_id: &str,
        binding: SiteThemeBinding,
        updated_files: Vec<CmsAppFile>,
        appended_pages: Vec<CmsPageOverlay>,
    ) -> Result<CmsAppRecord, FabricError> {
        self.commit_theme_mutation_inner(tenant_id, app_id, binding, updated_files, appended_pages)
    }

    fn get_published_by_slug(
        &self,
        slug: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<CmsAppRecord, FabricError> {
        let clean_slug = validate_cms_slug(slug)?;
        let owner = self.slug_owner(&clean_slug).ok_or_else(|| {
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

        let visible_items = app
            .pages
            .iter()
            .filter(|p| p.nav_placement.as_deref() != Some("hidden"))
            .cloned()
            .collect();

        Ok(CmsSyndicationFeed {
            runtime: app.runtime_manifest.runtime.clone(),
            micro_engine: publish.micro_engine.clone(),
            tenant_id: app.tenant_id.clone(),
            slug: publish.slug.clone(),
            site_title: app.name.clone(),
            bundle_cas_hash: publish.bundle_cas_hash.clone(),
            items: visible_items,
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
        viewer_tenant_id: Option<&str>,
    ) -> Result<(), FabricError> {
        let app = self.get_published_by_slug(slug, viewer_tenant_id)?;
        self.analytics.record_visit(
            &app.tenant_id,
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
        viewer_tenant_id: Option<&str>,
    ) -> Result<String, FabricError> {
        let app = self.get_published_by_slug(slug, viewer_tenant_id)?;
        let links = extract_bio_links_from_pages(&app.pages);
        let target = links
            .into_iter()
            .find(|l| l.id == link_id)
            .ok_or_else(|| FabricError::ArtifactNotFound(format!("bio link '{link_id}'")))?;
        self.analytics.record_click(
            &app.tenant_id,
            &app.app_id,
            slug,
            link_id,
            visitor_fingerprint,
            channel,
        )?;
        Ok(target.url)
    }

    fn get_site_analytics(
        &self,
        tenant_id: &str,
        app_id: &str,
    ) -> Result<CmsSiteAnalytics, FabricError> {
        let app = self.get_app(tenant_id, app_id)?;
        let Some(ref pub_rec) = app.published else {
            return Ok(CmsSiteAnalytics::empty(&app.app_id, &app.app_id));
        };
        self.analytics
            .load_for_tenant(Some(tenant_id), &app.app_id, &pub_rec.slug)
    }

    fn get_site_analytics_by_slug(
        &self,
        slug: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<CmsSiteAnalytics, FabricError> {
        let app = self.get_published_by_slug(slug, viewer_tenant_id)?;
        self.analytics
            .load_for_tenant(Some(&app.tenant_id), &app.app_id, slug)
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
        let Some(ref pub_rec) = app.published else {
            return Ok(Vec::new());
        };
        self.chat.list_owner_threads(&app, &pub_rec.slug)
    }

    fn set_chat_thread_status(
        &self,
        tenant_id: &str,
        app_id: &str,
        thread_id: &str,
        status: &str,
    ) -> Result<CmsChatThread, FabricError> {
        let app = self.get_app(tenant_id, app_id)?;
        let pub_rec = app
            .published
            .as_ref()
            .ok_or_else(|| FabricError::ArtifactNotFound(format!("chat thread '{thread_id}'")))?;
        self.chat
            .set_thread_status(&app, &pub_rec.slug, thread_id, status)
    }

    fn set_chat_thread_tags(
        &self,
        tenant_id: &str,
        app_id: &str,
        thread_id: &str,
        tags: &[String],
    ) -> Result<CmsChatThread, FabricError> {
        let app = self.get_app(tenant_id, app_id)?;
        let pub_rec = app
            .published
            .as_ref()
            .ok_or_else(|| FabricError::ArtifactNotFound(format!("chat thread '{thread_id}'")))?;
        self.chat
            .set_thread_tags(&app, &pub_rec.slug, thread_id, tags)
    }

    fn suggest_owner_chat_reply(
        &self,
        tenant_id: &str,
        app_id: &str,
        thread_id: &str,
    ) -> Result<(String, Vec<String>), FabricError> {
        let app = self.get_app(tenant_id, app_id)?;
        let pub_rec = app
            .published
            .as_ref()
            .ok_or_else(|| FabricError::ArtifactNotFound(format!("chat thread '{thread_id}'")))?;
        let (thread, messages) =
            self.chat
                .get_thread(&app, &pub_rec.slug, thread_id, None, Some(tenant_id))?;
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
        self.chat.set_presence(&app.tenant_id, &app.app_id, online);
        Ok(())
    }

    fn get_owner_chat_presence(
        &self,
        slug: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<bool, FabricError> {
        let app = self.get_published_by_slug(slug, viewer_tenant_id)?;
        Ok(self.chat.is_online(&app.tenant_id, &app.app_id))
    }

    fn rate_chat_thread(
        &self,
        slug: &str,
        thread_id: &str,
        visitor_secret: Option<&str>,
        rating: u8,
        comment: Option<&str>,
        viewer_tenant_id: Option<&str>,
    ) -> Result<CmsChatThread, FabricError> {
        let app = self.get_published_by_slug(slug, viewer_tenant_id)?;
        self.chat
            .set_csat_rating(&app, slug, thread_id, visitor_secret, rating, comment)
    }

    fn start_coherence_subscriber(&self) -> bool {
        Heav3nsPressBridge::spawn_coherence_subscriber(self).is_some()
    }
}
